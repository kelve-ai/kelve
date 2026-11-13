//! The persona, learning from a run, and drawing a new look: only the
//! person. Each of these needs the key for kelve's model; with none, kelve
//! says so (`needsKey`), and does it once one is given.

use axum::Json;
use axum::extract::{Path, State};
use kelve_core::character::Look;
use kelve_core::views::{Learnt, PersonaView};
use serde::Deserialize;

use crate::auth::Me;
use crate::error::ApiResult;
use crate::state::Shared;

/// The persona: its name, the agents it's on in, its look, its character,
/// its lines by area, and what a session starts with.
pub async fn get(State(app): State<Shared>, _me: Me) -> ApiResult<Json<PersonaView>> {
    Ok(Json(crate::persona::view(&app).await?))
}

/// Learns lines from the task's latest run that reached its end.
pub async fn learn(
    State(app): State<Shared>,
    _me: Me,
    Path(task): Path<String>,
) -> ApiResult<Json<Learnt>> {
    Ok(Json(crate::jobs::learn_from_run(&app, &task).await?))
}

/// What the person says the agent looks like.
#[derive(Debug, Deserialize)]
pub struct Described {
    pub description: String,
}

/// Draws the agent from their description, and keeps the look.
pub async fn look(
    State(app): State<Shared>,
    _me: Me,
    Json(d): Json<Described>,
) -> ApiResult<Json<Look>> {
    Ok(Json(crate::jobs::look(&app, &d.description).await?))
}
