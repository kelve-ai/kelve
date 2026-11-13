//! The agents kelve is connected to, by its hook or MCP server in their
//! settings (`hooks`), for Settings, under Agents.

use kelve_core::agents::Agent;
use kelve_core::views::{AgentSettings, AgentSettingsIn, ConnectedAgent, ServerEvent};

use crate::error::{ApiError, ApiResult};
use crate::hooks::Places;
use crate::state::Shared;

/// The agents kelve is in.
fn connected(app: &Shared) -> Vec<ConnectedAgent> {
    let places = Places::of(&app.config);
    Agent::ALL
        .into_iter()
        .filter(|a| crate::hooks::connected(*a, &places))
        .map(|a| ConnectedAgent {
            agent: a.name().to_string(),
            name: a.shown().to_string(),
        })
        .collect()
}

/// The settings as they stand.
pub fn settings(app: &Shared) -> AgentSettings {
    AgentSettings {
        connected: connected(app),
    }
}

/// Takes kelve out of an agent: its hook and its MCP server.
pub fn set_settings(app: &Shared, change: AgentSettingsIn) -> ApiResult<AgentSettings> {
    if let Some(name) = &change.disconnect {
        let agent = Agent::parse(name).ok_or_else(|| {
            ApiError::bad_request("kelve doesn't know that agent. Reload the page, and try again.")
        })?;
        crate::hooks::disconnect(agent, &Places::of(&app.config)).map_err(|e| {
            tracing::warn!(
                agent = agent.name(),
                "couldn't take kelve out of an agent's settings"
            );
            ApiError::bad_request(e)
        })?;
    }
    app.publish(ServerEvent::Settings);
    Ok(settings(app))
}
