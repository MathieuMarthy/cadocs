//! Passkeys (docs/API.md#passkeys, ADR 0032): an account registers them with its password, or a
//! fresh session when it has none, lists, renames and removes them, and logs in with one.

use std::net::SocketAddr;

use axum::extract::{ConnectInfo, DefaultBodyLimit, State};
use axum::http::header::{CACHE_CONTROL, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Extension, Json, Router};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use cadocs_collab::Authorizer;
use cadocs_store::{
    AccountStore, NewPasskey, Passkey, PasskeyStore, StoreError, UpdateBasis, UsedChallenge, now_ms,
};
use serde::{Deserialize, Serialize};

use super::auth::{
    MAX_BODY_BYTES, clean_name, new_session, require_password_or_fresh_session, session_body,
};
use super::{ApiError, ErrorCode, JsonBody, PathParam, rate_limit};
use crate::AppState;
use crate::session::{self, CurrentSession};
use crate::webauthn::{self, Purpose, Refusal};

pub fn routes<S, A>(state: &AppState<S, A>) -> Router<AppState<S, A>>
where
    S: AccountStore + PasskeyStore,
    A: Authorizer,
{
    let limit = from_fn_with_state(
        (state.password_guesses.clone(), state.http.clone()),
        rate_limit,
    );
    // Handing out a challenge writes nothing, so it needs no limit (ADR 0032).
    let public = Router::new()
        .route("/auth/passkey/challenge", get(login_challenge))
        .route("/auth/passkey", post(login).route_layer(limit));
    let authenticated = Router::new()
        .route("/me/passkeys/challenge", get(registration_challenge))
        .route("/me/passkeys", get(list).post(add))
        .route("/me/passkeys/{id}", patch(rename).delete(remove))
        .route_layer(from_fn_with_state(state.clone(), session::require::<S, A>));
    public
        .merge(authenticated)
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
}

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn decoded(text: &str, field: &'static str) -> Result<Vec<u8>, ApiError> {
    URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| ApiError::new(ErrorCode::ValidationFailed).with_field(field, "invalid"))
}

fn invalid(refusal: Refusal) -> ApiError {
    ApiError::new(ErrorCode::ValidationFailed)
        .with_message("The passkey was refused")
        .with_field(refusal.field(), refusal.problem())
}

/// A login refused: no session, and the field that failed.
fn refused(refusal: Refusal) -> ApiError {
    ApiError::new(ErrorCode::Unauthenticated)
        .with_message("The passkey was refused")
        .with_field(refusal.field(), refusal.problem())
}

fn unknown_passkey() -> ApiError {
    ApiError::new(ErrorCode::Unauthenticated).with_message("Unknown passkey")
}

#[derive(Serialize)]
struct UserEntity {
    /// The user handle, which a discoverable credential gives back at login.
    id: String,
    name: String,
    display_name: String,
}

#[derive(Serialize)]
struct ChallengeBody {
    challenge: String,
    rp_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<UserEntity>,
    /// The credentials the account has, which the browser must not register again.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    exclude: Vec<String>,
}

fn challenge_body<S, A>(
    state: &AppState<S, A>,
    purpose: Purpose<'_>,
    user: Option<UserEntity>,
    exclude: Vec<String>,
) -> Result<Response, ApiError> {
    let challenge =
        webauthn::new_challenge(&state.code_key, purpose, now_ms()).map_err(ApiError::internal)?;
    let body = ChallengeBody {
        challenge: b64(&challenge),
        rp_id: state.http.public_url.hostname().to_owned(),
        user,
        exclude,
    };
    let no_store = [(CACHE_CONTROL, HeaderValue::from_static("no-store"))];
    Ok((no_store, Json(body)).into_response())
}

async fn login_challenge<S, A>(State(state): State<AppState<S, A>>) -> Result<Response, ApiError> {
    challenge_body(&state, Purpose::Login, None, Vec::new())
}

async fn registration_challenge<S: PasskeyStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
) -> Result<Response, ApiError> {
    let user = &current.user;
    let exclude = state.store.passkeys(&user.id).await?;
    let entity = UserEntity {
        id: b64(user.id.as_bytes()),
        name: user.email.clone(),
        display_name: user.name.clone(),
    };
    let exclude = exclude.iter().map(|passkey| b64(&passkey.id)).collect();
    challenge_body(&state, Purpose::Register(&user.id), Some(entity), exclude)
}

#[derive(Serialize)]
struct PasskeyBody {
    id: String,
    name: String,
    created_at: i64,
    last_used_at: Option<i64>,
}

impl From<Passkey> for PasskeyBody {
    fn from(passkey: Passkey) -> Self {
        Self {
            id: b64(&passkey.id),
            name: passkey.name,
            created_at: passkey.created_at,
            last_used_at: passkey.last_used_at,
        }
    }
}

#[derive(Serialize)]
struct PasskeyList {
    passkeys: Vec<PasskeyBody>,
}

async fn list<S: PasskeyStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
) -> Result<Json<PasskeyList>, ApiError> {
    let passkeys = state.store.passkeys(&current.user.id).await?;
    Ok(Json(PasskeyList {
        passkeys: passkeys.into_iter().map(Into::into).collect(),
    }))
}

/// What `navigator.credentials.create()` answers, as plain bytes (ADR 0032).
#[derive(Deserialize)]
struct Attestation {
    current_password: Option<String>,
    name: String,
    client_data_json: String,
    authenticator_data: String,
    /// `getPublicKey()`: DER `SubjectPublicKeyInfo`.
    public_key: String,
    /// `getPublicKeyAlgorithm()`.
    algorithm: i64,
}

async fn add<S: AccountStore + PasskeyStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    JsonBody(body): JsonBody<Attestation>,
) -> Result<Response, ApiError> {
    let name = clean_name(&body.name).map_err(|problem| {
        ApiError::new(ErrorCode::ValidationFailed).with_field("name", problem)
    })?;
    let client_data = decoded(&body.client_data_json, "client_data_json")?;
    let auth_data = decoded(&body.authenticator_data, "authenticator_data")?;
    let public_key = decoded(&body.public_key, "public_key")?;
    let url = &state.http.public_url;
    let challenge = webauthn::check_client_data(&client_data, "webauthn.create", url.origin())
        .map_err(invalid)?;
    let user_id = &current.user.id;
    let now = now_ms();
    let purpose = Purpose::Register(user_id);
    let expires_at =
        webauthn::check_challenge(&state.code_key, purpose, &challenge, now).map_err(invalid)?;
    let data = webauthn::check_auth_data(&auth_data, url.hostname(), true).map_err(invalid)?;
    webauthn::check_key(&public_key, body.algorithm).map_err(invalid)?;

    let client = (peer, &headers);
    let checked_hash =
        require_password_or_fresh_session(&state, &current, client, body.current_password).await?;
    let passkey = NewPasskey {
        id: data.credential_id.to_vec(),
        user_id: user_id.clone(),
        name,
        public_key,
        algorithm: body.algorithm,
        sign_count: i64::from(data.sign_count),
        now,
    };
    let keep = current.token_hash();
    let basis = UpdateBasis {
        session: &keep,
        checked_hash: checked_hash.as_deref(),
    };
    let used = UsedChallenge {
        challenge: &challenge,
        expires_at,
    };
    match state.store.add_passkey(&passkey, &basis, &used).await {
        Err(StoreError::WrongCode) => return Err(invalid(Refusal::Challenge)),
        added => added?,
    }
    let body = PasskeyBody {
        id: b64(&passkey.id),
        name: passkey.name,
        created_at: now,
        last_used_at: None,
    };
    Ok((StatusCode::CREATED, Json(body)).into_response())
}

#[derive(Deserialize)]
struct RenameRequest {
    name: String,
}

/// A path id that is not base64 names no passkey.
fn passkey_id(id: &str) -> Result<Vec<u8>, ApiError> {
    URL_SAFE_NO_PAD
        .decode(id)
        .map_err(|_| ApiError::new(ErrorCode::NotFound))
}

async fn rename<S: PasskeyStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
    PathParam(id): PathParam,
    JsonBody(body): JsonBody<RenameRequest>,
) -> Result<StatusCode, ApiError> {
    let name = clean_name(&body.name).map_err(|problem| {
        ApiError::new(ErrorCode::ValidationFailed).with_field("name", problem)
    })?;
    let id = passkey_id(&id)?;
    state
        .store
        .rename_passkey(&current.user.id, &id, &name)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Needs no password: removing a passkey adds no way in (ADR 0032).
async fn remove<S: PasskeyStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
    PathParam(id): PathParam,
) -> Result<StatusCode, ApiError> {
    let id = passkey_id(&id)?;
    state.store.delete_passkey(&current.user.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What `navigator.credentials.get()` answers.
#[derive(Deserialize)]
struct Assertion {
    id: String,
    client_data_json: String,
    authenticator_data: String,
    signature: String,
    #[serde(default)]
    user_handle: Option<String>,
}

/// A login with no address: the credential names the account. It asks for no second factor,
/// since the passkey verified the user (ADR 0032).
async fn login<S: AccountStore + PasskeyStore, A>(
    State(state): State<AppState<S, A>>,
    JsonBody(body): JsonBody<Assertion>,
) -> Result<Response, ApiError> {
    let id = decoded(&body.id, "id")?;
    let client_data = decoded(&body.client_data_json, "client_data_json")?;
    let auth_data = decoded(&body.authenticator_data, "authenticator_data")?;
    let signature = decoded(&body.signature, "signature")?;
    let url = &state.http.public_url;
    let challenge =
        webauthn::check_client_data(&client_data, "webauthn.get", url.origin()).map_err(refused)?;
    let expires_at =
        webauthn::check_challenge(&state.code_key, Purpose::Login, &challenge, now_ms())
            .map_err(refused)?;
    let data = webauthn::check_auth_data(&auth_data, url.hostname(), false).map_err(refused)?;

    let Some(key) = state.store.passkey_key(&id).await? else {
        return Err(unknown_passkey());
    };
    if let Some(handle) = &body.user_handle
        && decoded(handle, "user_handle")? != key.user_id.as_bytes()
    {
        return Err(unknown_passkey());
    }
    webauthn::verify(
        &key.public_key,
        key.algorithm,
        &auth_data,
        &client_data,
        &signature,
    )
    .map_err(refused)?;
    if !webauthn::counter_follows(key.sign_count, data.sign_count) {
        return Err(refused(Refusal::AuthenticatorData));
    }

    let (token, session) = new_session(&state, &key.user_id)?;
    let used = UsedChallenge {
        challenge: &challenge,
        expires_at,
    };
    let count = i64::from(data.sign_count);
    let store = &state.store;
    match store
        .create_session_with_passkey(&session, &id, count, &used)
        .await
    {
        Err(StoreError::WrongCode) => return Err(refused(Refusal::Challenge)),
        Ok(false) => return Err(unknown_passkey()),
        created => created?,
    };
    // The session gives the account as it stands now.
    let Some(active) = store.session(&session.token_hash, session.now).await? else {
        return Err(unknown_passkey());
    };
    let workspaces = store.memberships(&key.user_id).await?;
    let mut response = session_body(&state, active.user, workspaces, &token);
    response
        .headers_mut()
        .insert(SET_COOKIE, session::cookie(&token, &state.http));
    Ok(response)
}
