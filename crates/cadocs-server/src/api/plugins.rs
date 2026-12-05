//! The plugins each user chooses for themselves (docs/API.md#plugins, ADR 0034).

use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::routing::{get, put};
use axum::{Extension, Json, Router};
use cadocs_collab::Authorizer;
use cadocs_store::AccountStore;
use serde::{Deserialize, Serialize};

use super::auth::MAX_BODY_BYTES;
use super::{ApiError, ErrorCode, JsonBody, PathParam};
use crate::AppState;
use crate::plugins::{Family, Plugin};
use crate::session::{self, CurrentSession};

pub fn routes<S, A>(state: &AppState<S, A>) -> Router<AppState<S, A>>
where
    S: AccountStore,
    A: Authorizer,
{
    Router::new()
        .route("/me/plugins", get(list_mine))
        .route("/me/plugins/{id}", put(choose_mine))
        .route_layer(from_fn_with_state(state.clone(), session::require::<S, A>))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
}

#[derive(Serialize)]
struct Chosen<'a> {
    #[serde(flatten)]
    plugin: &'a Plugin,
    enabled: bool,
}

#[derive(Deserialize)]
struct Choice {
    enabled: bool,
}

async fn list_mine<S: AccountStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let choices = state.store.user_plugins(&current.user.id).await?;
    let plugins: Vec<_> = state
        .plugins
        .plugins()
        .filter(|plugin| plugin.family == Family::User)
        .map(|plugin| Chosen {
            plugin,
            enabled: choices
                .iter()
                .find(|(id, _)| *id == plugin.id)
                .map_or(plugin.enabled_by_default, |(_, on)| *on),
        })
        .collect();
    Ok(Json(serde_json::json!({ "plugins": plugins })))
}

async fn choose_mine<S: AccountStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
    PathParam(id): PathParam,
    JsonBody(body): JsonBody<Choice>,
) -> Result<StatusCode, ApiError> {
    let installed = state
        .plugins
        .plugins()
        .any(|plugin| plugin.id == id && plugin.family == Family::User);
    if !installed {
        return Err(ApiError::new(ErrorCode::NotFound));
    }
    state
        .store
        .set_user_plugin(&current.user.id, &id, body.enabled)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
