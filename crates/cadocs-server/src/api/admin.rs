//! Instance administration: accounts, and the reset links an admin hands over (ADR 0013).

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Request, State};
use axum::http::header::CACHE_CONTROL;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post};
use axum::{Extension, Json, Router};
use cadocs_collab::Authorizer;
use cadocs_store::{AccountStore, AdminChanges, DocStore, UserRecord, now_ms};
use percent_encoding::percent_decode;
use serde::{Deserialize, Serialize};

use super::auth::{MAX_BODY_BYTES, PasswordRequest, UserBody, require_password_or_fresh_session};
use super::{ApiError, ErrorCode, JsonBody, Page, PageQuery, PathParam, count_request, markdown};
use crate::AppState;
use crate::plugins::Plugin;
use crate::session::{self, CurrentSession, new_password_reset};

/// The largest plugin zip (ADR 0036), streamed to a scratch file as it arrives.
const MAX_PLUGIN_BYTES: u64 = 10 * 1024 * 1024;

pub fn routes<S, A>(state: &AppState<S, A>) -> Router<AppState<S, A>>
where
    S: DocStore + AccountStore,
    A: Authorizer,
{
    Router::new()
        .route("/admin/users", get(list_users))
        .route(
            "/admin/users/{user}",
            patch(update_user).delete(delete_user),
        )
        .route("/admin/users/{user}/password-reset", post(create_reset))
        .route("/admin/plugins", get(list_plugins))
        // The last layer runs first: the session has to be there for the role check.
        .route_layer(from_fn(require_instance_admin))
        .route_layer(from_fn_with_state(state.clone(), session::require::<S, A>))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .merge(uploads(state))
}

/// The routes that change plugins, apart: an install's body is a zip, never read whole, so it has
/// no `DefaultBodyLimit`. Off, both answer `404` to anyone, before any session check (ADR 0036).
fn uploads<S, A>(state: &AppState<S, A>) -> Router<AppState<S, A>>
where
    S: DocStore + AccountStore,
    A: Authorizer,
{
    if !state.plugin_upload {
        // `GET` has the path: without this, a `POST` would be a `405`.
        return Router::new().route("/admin/plugins", post(super::not_found));
    }
    Router::new()
        .route("/admin/plugins", post(install_plugin))
        .route(
            "/admin/plugins/{id}/{version}",
            delete(remove_plugin).layer(DefaultBodyLimit::max(MAX_BODY_BYTES)),
        )
        .route_layer(from_fn(require_instance_admin))
        .route_layer(from_fn_with_state(state.clone(), session::require::<S, A>))
}

async fn require_instance_admin(
    Extension(current): Extension<CurrentSession>,
    request: Request,
    next: Next,
) -> Response {
    if !current.user.is_instance_admin {
        return ApiError::new(ErrorCode::Forbidden).into_response();
    }
    let mut response = next.run(request).await;
    // Every answer here holds accounts, or a link that takes one over.
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// Both families, in their serving version (ADR 0034), each with every version installed, and
/// whether this instance takes uploads (ADR 0036).
async fn list_plugins<S, A>(State(state): State<AppState<S, A>>) -> Json<serde_json::Value> {
    let library = state.plugins.library();
    let plugins: Vec<_> = library
        .plugins()
        .map(|plugin| {
            let versions: Vec<_> = library
                .versions(&plugin.id)
                .map(|one| serde_json::json!({ "version": one.version, "builtin": one.builtin }))
                .collect();
            let mut body = serde_json::json!(plugin);
            body["versions"] = versions.into();
            body
        })
        .collect();
    Json(serde_json::json!({ "upload": state.plugin_upload, "plugins": plugins }))
}

/// Proves the admin is there: the password, else a fresh session (ADR 0036). Each try counts
/// against the password budget, a password guess or not.
async fn prove<S: AccountStore, A>(
    state: &AppState<S, A>,
    current: &CurrentSession,
    (peer, headers): (SocketAddr, &HeaderMap),
    password: Option<String>,
) -> Result<(), ApiError> {
    let client = (peer, headers);
    let checked = require_password_or_fresh_session(state, current, client, password).await?;
    // A password check counted already.
    if checked.is_none() {
        count_request(&state.password_guesses, &state.http, peer, headers)?;
    }
    Ok(())
}

/// The zip of one plugin version as the body (ADR 0036). Its password comes in
/// `X-Current-Password`, percent-encoded, since a header holds ASCII only.
async fn install_plugin<S: AccountStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Body,
) -> Result<(StatusCode, Json<Plugin>), ApiError> {
    let password = headers.get("x-current-password").map(|value| {
        percent_decode(value.as_bytes())
            .decode_utf8_lossy()
            .into_owned()
    });
    prove(&state, &current, (peer, &headers), password).await?;
    let file = markdown::receive(&*state.files, body, MAX_PLUGIN_BYTES).await?;
    let plugin = state.plugins.install(file).await?;
    Ok((StatusCode::CREATED, Json(plugin)))
}

async fn remove_plugin<S: AccountStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    PathParam((id, version)): PathParam<(String, String)>,
    JsonBody(body): JsonBody<PasswordRequest>,
) -> Result<StatusCode, ApiError> {
    prove(&state, &current, (peer, &headers), body.current_password).await?;
    state.plugins.remove(id, version).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
struct AdminUserBody {
    #[serde(flatten)]
    user: UserBody,
    disabled_at: Option<i64>,
    created_at: i64,
}

impl From<UserRecord> for AdminUserBody {
    fn from(record: UserRecord) -> Self {
        Self {
            user: record.user.into(),
            disabled_at: record.disabled_at,
            created_at: record.created_at,
        }
    }
}

async fn list_users<S: AccountStore, A>(
    State(state): State<AppState<S, A>>,
    page: PageQuery,
) -> Result<Json<Page<AdminUserBody>>, ApiError> {
    let after = page.cursor.as_deref();
    let users = state.store.list_users(after, page.fetch()).await?;
    Ok(Json(page.cut(users, |record| record.user.id.clone())))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateUserRequest {
    disabled: Option<bool>,
    is_instance_admin: Option<bool>,
}

async fn update_user<S: AccountStore, A>(
    State(state): State<AppState<S, A>>,
    PathParam(user): PathParam,
    JsonBody(body): JsonBody<UpdateUserRequest>,
) -> Result<Json<AdminUserBody>, ApiError> {
    let changes = AdminChanges {
        disabled: body.disabled,
        is_instance_admin: body.is_instance_admin,
    };
    let record = state
        .store
        .administer_user(&user, changes, now_ms())
        .await?;
    state.access_changed();
    Ok(Json(record.into()))
}

/// One's own account goes through `DELETE /me`, which asks for the password: a stolen admin
/// session must not skip it here.
async fn delete_user<S: AccountStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
    PathParam(user): PathParam,
) -> Result<StatusCode, ApiError> {
    if user == current.user.id {
        return Err(ApiError::new(ErrorCode::InvalidRequest)
            .with_message("Delete your own account with DELETE /me"));
    }
    state.store.delete_user(&user, None).await?;
    state.access_changed();
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
struct ResetBody {
    link: String,
    expires_at: i64,
}

async fn create_reset<S: AccountStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
    PathParam(user): PathParam,
) -> Result<Response, ApiError> {
    let (link, reset) = new_password_reset(&state.http.public_url, &user, Some(&current.user.id))
        .map_err(ApiError::internal)?;
    state.store.create_password_reset(&reset).await?;
    let body = ResetBody {
        link,
        expires_at: reset.expires_at,
    };
    Ok((StatusCode::CREATED, Json(body)).into_response())
}
