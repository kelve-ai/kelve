//! The agents kelve is connected to, by its hook in their settings, for
//! Settings, under Agents.

use kelve_core::hook::Agent;
use kelve_core::views::{AgentSettings, AgentSettingsIn, ConnectedAgent, ServerEvent};

use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// The agents whose settings hold kelve's hook.
fn connected(app: &Shared) -> Vec<ConnectedAgent> {
    Agent::ALL
        .into_iter()
        .filter(|a| crate::hooks::installed(*a, &app.config.agents_home, &app.config.claude_dir))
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

/// Takes kelve's hook out of an agent's settings.
pub fn set_settings(app: &Shared, change: AgentSettingsIn) -> ApiResult<AgentSettings> {
    if let Some(name) = &change.disconnect {
        let agent = Agent::parse(name).ok_or_else(|| {
            ApiError::bad_request("kelve doesn't know that agent. Reload the page, and try again.")
        })?;
        crate::hooks::set(
            agent,
            false,
            &app.config.agents_home,
            &app.config.claude_dir,
        )
        .map_err(|e| {
            tracing::warn!(
                agent = agent.name(),
                "couldn't take kelve's hook out of an agent's settings"
            );
            ApiError::bad_request(e)
        })?;
    }
    app.publish(ServerEvent::Settings);
    Ok(settings(app))
}
