//! The REST API under `/api/v1`: its error shape and what every route shares (`docs/API.md`).

mod admin;
pub(crate) mod attachments;
pub mod auth;
pub mod comments;
mod copies;
pub mod exports;
mod groups;
mod imports;
pub mod invitations;
pub(crate) mod markdown;
mod oidc;
mod pages;
mod passkeys;
mod plugins;
mod revisions;
mod search;
mod shares;
mod spaces;
mod templates;
mod workspaces;

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, FromRequest, FromRequestParts, Path, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use axum::{Json, Router};
use cadocs_collab::{Authorizer, CollabError};
use cadocs_store::{
    AccountStore, AttachmentStore, CommentStore, DocStore, GroupStore, PageStore, PasskeyStore,
    RevisionStore, SearchStore, ShareStore, SpaceStore, StoreError, TemplateStore, WorkspaceStore,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::AppState;
use crate::config::HttpConfig;
use crate::password::PasswordError;
use crate::rate_limit::RateLimiter;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    InvalidRequest,
    ValidationFailed,
    Unauthenticated,
    Forbidden,
    CsrfFailed,
    NotFound,
    MethodNotAllowed,
    Conflict,
    TooLarge,
    RateLimited,
    Internal,
    Unavailable,
}

impl ErrorCode {
    pub const ALL: [Self; 12] = [
        Self::InvalidRequest,
        Self::ValidationFailed,
        Self::Unauthenticated,
        Self::Forbidden,
        Self::CsrfFailed,
        Self::NotFound,
        Self::MethodNotAllowed,
        Self::Conflict,
        Self::TooLarge,
        Self::RateLimited,
        Self::Internal,
        Self::Unavailable,
    ];

    pub fn status(self) -> StatusCode {
        match self {
            Self::InvalidRequest | Self::ValidationFailed => StatusCode::BAD_REQUEST,
            Self::Unauthenticated => StatusCode::UNAUTHORIZED,
            Self::Forbidden | Self::CsrfFailed => StatusCode::FORBIDDEN,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Self::Conflict => StatusCode::CONFLICT,
            Self::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::ValidationFailed => "validation_failed",
            Self::Unauthenticated => "unauthenticated",
            Self::Forbidden => "forbidden",
            Self::CsrfFailed => "csrf_failed",
            Self::NotFound => "not_found",
            Self::MethodNotAllowed => "method_not_allowed",
            Self::Conflict => "conflict",
            Self::TooLarge => "too_large",
            Self::RateLimited => "rate_limited",
            Self::Internal => "internal",
            Self::Unavailable => "unavailable",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Self::InvalidRequest => "Invalid request",
            Self::ValidationFailed => "Validation failed",
            Self::Unauthenticated => "Not logged in",
            Self::Forbidden => "Forbidden",
            Self::CsrfFailed => "Missing or invalid CSRF token",
            Self::NotFound => "Not found",
            Self::MethodNotAllowed => "Method not allowed",
            Self::Conflict => "Conflict",
            Self::TooLarge => "Too large",
            Self::RateLimited => "Too many requests",
            Self::Internal => "Internal error",
            Self::Unavailable => "Unavailable",
        }
    }
}

/// An error as clients see it. A handler returns this, with `?` where it can.
#[derive(Debug)]
pub struct ApiError {
    code: ErrorCode,
    message: Cow<'static, str>,
    fields: BTreeMap<&'static str, &'static str>,
    retry_after: Option<u64>,
}

impl ApiError {
    pub fn new(code: ErrorCode) -> Self {
        Self {
            code,
            message: code.message().into(),
            fields: BTreeMap::new(),
            retry_after: None,
        }
    }

    /// Replaces the generic message with one a user can act on.
    pub fn with_message(mut self, message: impl Into<Cow<'static, str>>) -> Self {
        self.message = message.into();
        self
    }

    /// Names the problem with one field, as a stable code the front end can translate.
    pub fn with_field(mut self, field: &'static str, problem: &'static str) -> Self {
        self.fields.insert(field, problem);
        self
    }

    /// A `429` that says how long to wait.
    pub fn rate_limited(wait: Duration) -> Self {
        Self {
            retry_after: Some(whole_secs(wait)),
            ..Self::new(ErrorCode::RateLimited)
        }
    }

    #[cfg(test)]
    pub(crate) fn code(&self) -> ErrorCode {
        self.code
    }

    #[cfg(test)]
    pub(crate) fn field(&self, name: &str) -> Option<&'static str> {
        self.fields.get(name).copied()
    }

    /// Logs the cause and hides it from the client.
    pub fn internal(cause: impl Display) -> Self {
        tracing::error!(%cause, "request failed");
        Self::new(ErrorCode::Internal)
    }
}

impl From<CollabError> for ApiError {
    fn from(error: CollabError) -> Self {
        match error {
            CollabError::CorruptDocument { .. } => {
                tracing::error!(%error, "cannot open a document");
                ApiError::new(ErrorCode::Internal)
            }
            CollabError::Store(_)
            | CollabError::AtCapacity
            | CollabError::ShuttingDown
            | CollabError::StorageFailing => ApiError::new(ErrorCode::Unavailable),
        }
    }
}

impl From<StoreError> for ApiError {
    fn from(error: StoreError) -> Self {
        let conflict = ApiError::new(ErrorCode::Conflict);
        let invalid =
            |field, problem| ApiError::new(ErrorCode::ValidationFailed).with_field(field, problem);
        match error {
            StoreError::AlreadySetUp => conflict.with_message("This instance is already set up"),
            StoreError::EmailTaken => conflict
                .with_message("Another account uses this email")
                .with_field("email", "taken"),
            StoreError::StaleCredentials => ApiError::new(ErrorCode::Unauthenticated),
            StoreError::LastOwner => {
                conflict.with_message("This account is the last owner of a workspace")
            }
            StoreError::LastInstanceAdmin => {
                conflict.with_message("This account is the last instance admin")
            }
            StoreError::UserDisabled => conflict.with_message("This account is disabled"),
            StoreError::TotpOn => conflict.with_message("The authenticator app is on already"),
            StoreError::TotpOff => conflict.with_message("The authenticator app is off"),
            StoreError::IdentityTaken => {
                conflict.with_message("This provider or this identity is tied to an account")
            }
            StoreError::PasskeyTaken => conflict
                .with_message("This passkey is registered already")
                .with_field("id", "taken"),
            StoreError::LastLogin => conflict.with_message("This is the only way into the account"),
            StoreError::GroupNameTaken => conflict
                .with_message("Another group of this workspace has this name")
                .with_field("name", "taken"),
            StoreError::AlreadyMember => conflict
                .with_message("This email belongs to a member")
                .with_field("email", "member"),
            StoreError::NameMismatch => ApiError::new(ErrorCode::ValidationFailed)
                .with_message("This is not the name of the workspace")
                .with_field("name", "mismatch"),
            StoreError::UnknownGrantTarget => ApiError::new(ErrorCode::ValidationFailed)
                .with_message("A grant names a user or group outside this workspace")
                .with_field("grants", "unknown_target"),
            StoreError::DuplicateGrant => ApiError::new(ErrorCode::ValidationFailed)
                .with_message("Two grants name the same user or group")
                .with_field("grants", "duplicate"),
            StoreError::UnknownParent => invalid("parent_id", "unknown"),
            StoreError::NestedReply => invalid("parent_id", "nested"),
            StoreError::NotAThread => conflict.with_message("Only a thread can be resolved"),
            StoreError::TooManyReplies => conflict.with_message("A thread takes no more replies"),
            StoreError::PageCycle => invalid("parent_id", "cycle"),
            StoreError::TooDeep => invalid("parent_id", "too_deep"),
            StoreError::UnknownSibling => invalid("after", "unknown"),
            StoreError::OtherWorkspace => invalid("space_id", "other_workspace"),
            StoreError::WrongCode => invalid("code", "wrong").with_message("Wrong code"),
            StoreError::NotAllowed => ApiError::new(ErrorCode::Forbidden),
            StoreError::QuotaExceeded => ApiError::new(ErrorCode::TooLarge)
                .with_message("The workspace has no room left for this file"),
            StoreError::UserNotFound
            | StoreError::WorkspaceNotFound
            | StoreError::MemberNotFound
            | StoreError::InvitationNotFound
            | StoreError::GroupNotFound
            | StoreError::SpaceNotFound
            | StoreError::PageNotFound
            | StoreError::AttachmentNotFound
            | StoreError::RevisionNotFound
            | StoreError::CommentNotFound
            | StoreError::PasskeyNotFound => ApiError::new(ErrorCode::NotFound),
            StoreError::ShareNotFound | StoreError::TemplateNotFound => {
                ApiError::new(ErrorCode::NotFound)
            }
            StoreError::TooManyTemplates => {
                conflict.with_message("A space holds too many templates")
            }
            error => {
                tracing::error!(%error, "storage failed");
                ApiError::new(ErrorCode::Unavailable)
            }
        }
    }
}

impl From<PasswordError> for ApiError {
    fn from(error: PasswordError) -> Self {
        match error {
            PasswordError::Busy => ApiError::new(ErrorCode::Unavailable),
            PasswordError::Failed(cause) => ApiError::internal(cause),
        }
    }
}

/// `axum::Json` for a request, with its refusals in the error shape. It only accepts a JSON
/// content type, which a cross-site form cannot send without a CORS preflight.
pub struct JsonBody<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for JsonBody<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, ApiError> {
        match Json::<T>::from_request(request, state).await {
            Ok(Json(body)) => Ok(Self(body)),
            Err(rejection) => Err(body_refused(&rejection)),
        }
    }
}

fn body_refused(rejection: &JsonRejection) -> ApiError {
    if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
        ApiError::new(ErrorCode::TooLarge)
    } else {
        ApiError::new(ErrorCode::InvalidRequest).with_message(rejection.body_text())
    }
}

/// The parameters of a path, with their refusal in the error shape: a `String` for one, a tuple
/// for more.
pub struct PathParam<T = String>(pub T);

impl<S: Send + Sync, T: DeserializeOwned + Send> FromRequestParts<S> for PathParam<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        match Path::<T>::from_request_parts(parts, state).await {
            Ok(Path(value)) => Ok(Self(value)),
            Err(rejection) => {
                Err(ApiError::new(ErrorCode::InvalidRequest).with_message(rejection.body_text()))
            }
        }
    }
}

/// `?limit=` and `?cursor=`. By hand: two parameters do not justify axum's `query` feature and a
/// form decoder. A cursor is an id or another value of ours, which needs no decoding.
#[derive(Debug, PartialEq, Eq)]
pub struct PageQuery {
    pub limit: u32,
    pub cursor: Option<String>,
}

impl PageQuery {
    const DEFAULT_LIMIT: u32 = 50;
    const MAX_LIMIT: u32 = 100;

    fn parse(query: &str) -> Result<Self, ApiError> {
        let mut page = Self {
            limit: Self::DEFAULT_LIMIT,
            cursor: None,
        };
        for pair in query.split('&') {
            match pair.split_once('=') {
                Some(("limit", limit)) => {
                    let limit = limit.parse().ok();
                    page.limit = limit
                        .filter(|limit| (1..=Self::MAX_LIMIT).contains(limit))
                        .ok_or_else(|| {
                            ApiError::new(ErrorCode::ValidationFailed)
                                .with_field("limit", "invalid")
                        })?;
                }
                Some(("cursor", cursor)) => page.cursor = Some(cursor.to_owned()),
                _ => {}
            }
        }
        Ok(page)
    }

    /// How many rows to ask for: one more than the page says whether another one exists.
    pub fn fetch(&self) -> u32 {
        self.limit + 1
    }

    /// The page out of what `fetch` brought. The cursor of a row is what the next query starts
    /// after.
    pub fn cut<R, T: From<R>>(&self, mut rows: Vec<R>, cursor: impl Fn(&R) -> String) -> Page<T> {
        let more = rows.len() > self.limit as usize;
        rows.truncate(self.limit as usize);
        let next_cursor = rows.last().filter(|_| more).map(cursor);
        Page {
            items: rows.into_iter().map(Into::into).collect(),
            next_cursor,
        }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for PageQuery {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, ApiError> {
        Self::parse(parts.uri.query().unwrap_or_default())
    }
}

/// A page of a list. `next_cursor` is `None` on the last one.
#[derive(Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    error: ErrorDetail<'a>,
}

#[derive(Serialize)]
struct ErrorDetail<'a> {
    code: &'static str,
    message: &'a str,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    fields: &'a BTreeMap<&'static str, &'static str>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ErrorBody {
            error: ErrorDetail {
                code: self.code.as_str(),
                message: &self.message,
                fields: &self.fields,
            },
        };
        let mut response = (self.code.status(), Json(body)).into_response();
        if let Some(wait) = self.retry_after {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(wait));
        }
        response
    }
}

pub fn router<S, A>(state: &AppState<S, A>) -> Router<AppState<S, A>>
where
    S: DocStore
        + AccountStore
        + WorkspaceStore
        + GroupStore
        + SpaceStore
        + PageStore
        + AttachmentStore
        + SearchStore
        + RevisionStore
        + CommentStore
        + ShareStore
        + TemplateStore
        + PasskeyStore,
    A: Authorizer,
{
    // A nested fallback only sees paths below the root of the nest. `router` in `lib.rs` also
    // covers the root with a slash, which a nest cannot reach.
    let routes = Router::new()
        .route("/", any(not_found))
        .merge(auth::routes(state))
        .merge(oidc::routes(state))
        .merge(passkeys::routes(state))
        .merge(plugins::routes(state))
        .merge(admin::routes(state))
        .merge(workspaces::routes(state))
        .merge(invitations::routes(state))
        .merge(groups::routes(state))
        .merge(spaces::routes(state))
        .merge(pages::routes(state))
        .merge(copies::routes(state))
        .merge(attachments::routes(state))
        .merge(markdown::routes(state))
        .merge(exports::routes(state))
        .merge(imports::routes(state))
        .merge(search::routes(state))
        .merge(revisions::routes(state))
        .merge(comments::routes(state))
        .merge(shares::routes(state))
        .merge(templates::routes(state));
    finish(routes, state.http.clone())
}

/// Must come after every route: both calls below only reach the routes that already exist.
fn finish<T>(routes: Router<T>, http: Arc<HttpConfig>) -> Router<T>
where
    T: Clone + Send + Sync + 'static,
{
    routes
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .layer(from_fn_with_state(http, check_origin))
}

pub(crate) async fn not_found() -> ApiError {
    ApiError::new(ErrorCode::NotFound)
}

async fn method_not_allowed() -> ApiError {
    ApiError::new(ErrorCode::MethodNotAllowed)
}

pub(crate) async fn check_origin(
    State(http): State<Arc<HttpConfig>>,
    request: Request,
    next: Next,
) -> Response {
    if http.public_url.allows(request.headers()) {
        next.run(request).await
    } else {
        ApiError::new(ErrorCode::Forbidden).into_response()
    }
}

/// A layer for one route: `route_layer(from_fn_with_state((limiter, http), api::rate_limit))`.
pub async fn rate_limit(
    State((limiter, http)): State<(Arc<RateLimiter>, Arc<HttpConfig>)>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    match count_request(&limiter, &http, peer, request.headers()) {
        Ok(()) => next.run(request).await,
        Err(error) => error.into_response(),
    }
}

/// For a handler that only limits some of its requests.
pub fn count_request(
    limiter: &RateLimiter,
    http: &HttpConfig,
    peer: SocketAddr,
    headers: &HeaderMap,
) -> Result<(), ApiError> {
    let client = http.trusted_proxies.client_ip(peer.ip(), headers);
    limiter.check(client).map_err(ApiError::rate_limited)
}

/// Rounded up: a client that waits this long is sure to pass.
fn whole_secs(wait: Duration) -> u64 {
    wait.as_secs() + u64::from(wait.subsec_nanos() > 0)
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::routing::post;
    use tower::ServiceExt;

    use super::*;
    use crate::client_ip::TrustedProxies;
    use crate::config::PublicUrl;

    /// A route as later steps will add them, finished the way `router` finishes its routes.
    fn with_a_post_route() -> Router {
        let http = HttpConfig {
            public_url: PublicUrl::parse("https://wiki.example.org").unwrap(),
            trusted_proxies: TrustedProxies::default(),
            session_lifetime: Duration::from_secs(60),
        };
        finish(
            Router::new().route("/thing", post(|| async { "done" })),
            Arc::new(http),
        )
    }

    #[tokio::test]
    async fn a_wrong_method_answers_in_the_error_shape() {
        let request = Request::get("/thing").body(Body::empty()).unwrap();
        let response = with_a_post_route().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["error"]["code"], "method_not_allowed");
    }

    #[tokio::test]
    async fn the_origin_check_covers_real_routes() {
        let request = |origin| {
            Request::post("/thing")
                .header(header::ORIGIN, origin)
                .body(Body::empty())
                .unwrap()
        };
        let app = with_a_post_route();
        let refused = app.clone().oneshot(request("https://evil.example"));
        assert_eq!(refused.await.unwrap().status(), StatusCode::FORBIDDEN);
        let allowed = app.oneshot(request("https://wiki.example.org"));
        assert_eq!(allowed.await.unwrap().status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn an_internal_error_hides_its_cause() {
        let response = ApiError::internal("disk /srv/secret is full").into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({ "error": { "code": "internal", "message": "Internal error" } })
        );
    }

    #[tokio::test]
    async fn a_validation_error_names_its_fields() {
        let response = ApiError::new(ErrorCode::ValidationFailed)
            .with_message("Title is too long")
            .with_field("title", "too_long")
            .into_response();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({ "error": {
                "code": "validation_failed",
                "message": "Title is too long",
                "fields": { "title": "too_long" },
            } })
        );
    }

    #[test]
    fn a_wait_is_rounded_up_to_whole_seconds() {
        assert_eq!(whole_secs(Duration::from_secs(90)), 90);
        assert_eq!(whole_secs(Duration::from_millis(1)), 1);
        assert_eq!(whole_secs(Duration::from_millis(1500)), 2);
    }

    #[test]
    fn each_code_has_the_status_of_the_api_guide() {
        let expected = [
            (ErrorCode::InvalidRequest, 400, "invalid_request"),
            (ErrorCode::ValidationFailed, 400, "validation_failed"),
            (ErrorCode::Unauthenticated, 401, "unauthenticated"),
            (ErrorCode::Forbidden, 403, "forbidden"),
            (ErrorCode::CsrfFailed, 403, "csrf_failed"),
            (ErrorCode::NotFound, 404, "not_found"),
            (ErrorCode::MethodNotAllowed, 405, "method_not_allowed"),
            (ErrorCode::Conflict, 409, "conflict"),
            (ErrorCode::TooLarge, 413, "too_large"),
            (ErrorCode::RateLimited, 429, "rate_limited"),
            (ErrorCode::Internal, 500, "internal"),
            (ErrorCode::Unavailable, 503, "unavailable"),
        ];
        assert_eq!(expected.len(), ErrorCode::ALL.len());
        for (code, status, name) in expected {
            assert_eq!(code.status().as_u16(), status, "{name}");
            assert_eq!(code.as_str(), name);
            assert!(!code.message().is_empty(), "{name}");
        }
    }
}
