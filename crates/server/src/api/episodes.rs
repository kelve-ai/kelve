//! Outside: its episodes, and one played for the person's agent as it is
//! now. Only the person. With a character, an episode is in its own voice,
//! which needs the key for kelve's model the first time; with none, kelve
//! says so (`needsKey`).

use axum::Json;
use axum::extract::{Path, State};
use kelve_core::views::{EpisodeView, EpisodesView};

use crate::auth::Me;
use crate::error::ApiResult;
use crate::state::Shared;

pub async fn list(State(app): State<Shared>, _me: Me) -> ApiResult<Json<EpisodesView>> {
    Ok(Json(crate::episodes::list(&app).await?))
}

pub async fn one(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<String>,
) -> ApiResult<Json<EpisodeView>> {
    Ok(Json(crate::episodes::one(&app, &id).await?))
}
