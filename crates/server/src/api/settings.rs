//! The agents kelve is connected to, in Settings.

use axum::Json;
use axum::extract::State;
use kelve_core::views::{AgentSettings, AgentSettingsIn};

use crate::auth::Me;
use crate::error::ApiResult;
use crate::state::Shared;

/// The agents connected.
pub async fn agents(State(app): State<Shared>, _me: Me) -> Json<AgentSettings> {
    Json(crate::agents::settings(&app))
}

pub async fn set_agents(
    State(app): State<Shared>,
    _me: Me,
    Json(change): Json<AgentSettingsIn>,
) -> ApiResult<Json<AgentSettings>> {
    Ok(Json(crate::agents::set_settings(&app, change).await?))
}
