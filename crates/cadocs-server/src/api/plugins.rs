//! The plugins each user chooses for themselves, and the content plugins a workspace offers
//! (docs/API.md#plugins, ADR 0034).

use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::routing::{get, put};
use axum::{Extension, Json, Router};
use cadocs_collab::{Authorizer, Event};
use cadocs_store::{AccountStore, WorkspaceStore, now_ms};
use serde::{Deserialize, Serialize};

use super::auth::MAX_BODY_BYTES;
use super::{ApiError, ErrorCode, JsonBody, PathParam};
use crate::AppState;
use crate::plugins::{Family, Plugin};
use crate::session::{self, CurrentSession};

pub fn routes<S, A>(state: &AppState<S, A>) -> Router<AppState<S, A>>
where
    S: AccountStore + WorkspaceStore,
    A: Authorizer,
{
    Router::new()
        .route("/me/plugins", get(list_mine))
        .route("/me/plugins/{id}", put(choose_mine))
        .route("/workspaces/{ws}/plugins", get(list_offered))
        .route("/workspaces/{ws}/plugins/{id}", put(offer).delete(withdraw))
        .route("/workspaces/{ws}/plugins/{id}/me", put(choose_offered))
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
    let library = state.plugins.library();
    let plugins: Vec<_> = library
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
        .library()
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

#[derive(Serialize)]
struct Offered<'a> {
    #[serde(flatten)]
    plugin: &'a Plugin,
    offered: bool,
    enabled: bool,
}

/// Whether `id` is an installed content plugin.
fn installed_content<S, A>(state: &AppState<S, A>, id: &str) -> bool {
    state
        .plugins
        .library()
        .plugins()
        .any(|plugin| plugin.id == id && plugin.family == Family::Content)
}

async fn list_offered<S: WorkspaceStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
    PathParam(workspace): PathParam,
) -> Result<Json<serde_json::Value>, ApiError> {
    let offer = state
        .store
        .offered_plugins(&workspace, &current.user.id)
        .await?;
    let library = state.plugins.library();
    let plugins: Vec<_> = library
        .plugins()
        .filter(|plugin| plugin.family == Family::Content)
        .filter_map(|plugin| {
            let found = offer.offered.iter().find(|(id, _)| *id == plugin.id);
            (found.is_some() || offer.manage).then(|| Offered {
                plugin,
                offered: found.is_some(),
                enabled: found
                    .and_then(|(_, on)| *on)
                    .unwrap_or(plugin.enabled_by_default),
            })
        })
        .collect();
    Ok(Json(serde_json::json!({ "plugins": plugins })))
}

async fn offer<S: WorkspaceStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
    PathParam((workspace, id)): PathParam<(String, String)>,
) -> Result<StatusCode, ApiError> {
    // The role comes before the id, so a member learns nothing of the library.
    let offer = state
        .store
        .offered_plugins(&workspace, &current.user.id)
        .await?;
    if !offer.manage {
        return Err(ApiError::new(ErrorCode::Forbidden));
    }
    if !installed_content(&state, &id) {
        return Err(ApiError::new(ErrorCode::NotFound));
    }
    state
        .store
        .offer_plugin(&workspace, &current.user.id, &id, now_ms())
        .await?;
    state.registry.publish(&workspace, Event::plugins_changed());
    Ok(StatusCode::NO_CONTENT)
}

async fn withdraw<S: WorkspaceStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
    PathParam((workspace, id)): PathParam<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .store
        .withdraw_plugin(&workspace, &current.user.id, &id)
        .await?;
    if !found {
        return Err(ApiError::new(ErrorCode::NotFound));
    }
    state.registry.publish(&workspace, Event::plugins_changed());
    Ok(StatusCode::NO_CONTENT)
}

async fn choose_offered<S: WorkspaceStore, A>(
    State(state): State<AppState<S, A>>,
    Extension(current): Extension<CurrentSession>,
    PathParam((workspace, id)): PathParam<(String, String)>,
    JsonBody(body): JsonBody<Choice>,
) -> Result<StatusCode, ApiError> {
    let installed = installed_content(&state, &id);
    let offered = installed
        && state
            .store
            .set_member_plugin(&workspace, &current.user.id, &id, body.enabled, now_ms())
            .await?;
    if !offered {
        return Err(ApiError::new(ErrorCode::NotFound));
    }
    Ok(StatusCode::NO_CONTENT)
}
