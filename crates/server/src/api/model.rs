//! kelve's own model, in Settings: the provider, the model, the key, and
//! what it costs. Only the person: the key is never sent back, only its
//! kind's beginning, then dots.

use axum::Json;
use axum::extract::State;
use kelve_core::model::{ModelChecked, ModelIn, ModelView};

use crate::auth::Me;
use crate::error::ApiResult;
use crate::state::Shared;

pub async fn get(State(app): State<Shared>, _me: Me) -> ApiResult<Json<ModelView>> {
    Ok(Json(crate::model::view(&app).await?))
}

pub async fn post(
    State(app): State<Shared>,
    _me: Me,
    Json(change): Json<ModelIn>,
) -> ApiResult<Json<ModelView>> {
    Ok(Json(crate::model::change(&app, change).await?))
}

/// Checks the key kept, with one call that costs nothing.
pub async fn check(State(app): State<Shared>, _me: Me) -> ApiResult<Json<ModelChecked>> {
    Ok(Json(crate::model::check(&app).await?))
}
