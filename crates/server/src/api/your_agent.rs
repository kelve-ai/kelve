//! Your agent, for the person signed in on this browser: its character and
//! name, the drawings they asked it for, the Your agent page, starting a
//! skill for a kind of work kelve can score, and the settings for it and
//! for skill checks (`crate::your_agent`).

use axum::extract::{Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use kelve_core::skills::WorkKind;
use kelve_core::views::{
    AgentSettings, AgentSettingsIn, CharacterIn, CharacterView, DrawIn, DrawingView, HoldsOn,
    StartAreaIn, YourAgentView,
};

use crate::auth::Me;
use crate::error::{ApiError, ApiResult};
use crate::state::Shared;
use crate::your_agent;

pub fn router() -> Router<Shared> {
    Router::new()
        .route("/character", get(character).post(set_character))
        .route("/character/draw", post(draw))
        .route("/character/drawings", get(drawings))
        .route("/your-agent", get(page))
        .route("/your-agent/areas", post(start_area))
        .route("/your-agent/holds", get(holds))
        .route("/settings/agent", get(settings).post(set_settings))
}

async fn character(State(app): State<Shared>, _me: Me) -> ApiResult<Json<CharacterView>> {
    Ok(Json(your_agent::view(&app)))
}

async fn set_character(
    State(app): State<Shared>,
    _me: Me,
    Json(change): Json<CharacterIn>,
) -> ApiResult<Json<CharacterView>> {
    Ok(Json(your_agent::set(&app, change).await?))
}

async fn draw(
    State(app): State<Shared>,
    _me: Me,
    Json(asked): Json<DrawIn>,
) -> ApiResult<Json<DrawingView>> {
    Ok(Json(your_agent::draw(&app, asked).await?))
}

async fn drawings(State(app): State<Shared>, _me: Me) -> ApiResult<Json<Vec<DrawingView>>> {
    Ok(Json(your_agent::drawings(&app).await?))
}

async fn page(State(app): State<Shared>, _me: Me) -> ApiResult<Json<YourAgentView>> {
    Ok(Json(your_agent::page(&app).await?))
}

async fn start_area(
    State(app): State<Shared>,
    _me: Me,
    Json(start): Json<StartAreaIn>,
) -> ApiResult<Json<YourAgentView>> {
    Ok(Json(your_agent::start_area(&app, start).await?))
}

async fn settings(State(app): State<Shared>, _me: Me) -> ApiResult<Json<AgentSettings>> {
    Ok(Json(your_agent::settings(&app).await?))
}

async fn set_settings(
    State(app): State<Shared>,
    _me: Me,
    Json(change): Json<AgentSettingsIn>,
) -> ApiResult<Json<AgentSettings>> {
    Ok(Json(your_agent::set_settings(&app, change).await?))
}

/// A kind of work and a model, as the step before a verified run asks of
/// them.
#[derive(Debug, serde::Deserialize)]
pub struct HoldsAsk {
    /// The kind of work: `rust`.
    pub work: String,
    /// The model a score would use, by its ID.
    pub model: String,
}

/// What holds of a kind of work on a model: how many parts, and the parts
/// still to check there.
pub async fn holds(
    State(app): State<Shared>,
    _me: Me,
    Query(ask): Query<HoldsAsk>,
) -> ApiResult<Json<HoldsOn>> {
    let work = WorkKind::of(&ask.work)
        .ok_or_else(|| ApiError::bad_request("kelve doesn’t know that kind of work."))?;
    let model = ask.model.trim();
    if model.is_empty() || model.len() > 100 {
        return Err(ApiError::bad_request("Say which model, by its ID."));
    }
    Ok(Json(your_agent::holds_on(&app, work, model).await?))
}
