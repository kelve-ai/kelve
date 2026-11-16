//! The agents kelve is connected to, by its hook or MCP server in their
//! settings (`hooks`), for Settings, under Agents, and the quarters, which
//! turn the persona on or off in each.

use kelve_core::agents::Agent;
use kelve_core::views::{AgentSettings, AgentSettingsIn, ConnectedAgent, ServerEvent};

use crate::error::{ApiError, ApiResult};
use crate::hooks::Places;
use crate::state::Shared;

/// The agents kelve is in, and whether the persona is on in each.
fn connected(app: &Shared) -> Vec<ConnectedAgent> {
    let places = Places::of(&app.config);
    let off = app.settings().off.clone();
    Agent::ALL
        .into_iter()
        .filter(|a| crate::hooks::connected(*a, &places))
        .map(|a| ConnectedAgent {
            agent: a.name().to_string(),
            name: a.shown().to_string(),
            on: !off.iter().any(|o| o == a.name()),
            works: a.adapter().works.shown().to_string(),
        })
        .collect()
}

/// Turns the persona on or off in one agent. Off, kelve's hook still keeps
/// the session log there, and says nothing.
pub async fn set_on(app: &Shared, name: &str, on: bool) -> ApiResult<()> {
    let agent = Agent::parse(name).ok_or_else(|| {
        ApiError::bad_request("kelve doesn't know that agent. Reload the page, and try again.")
    })?;
    app.update_settings(|s| {
        s.off.retain(|o| o != agent.name());
        if !on {
            s.off.push(agent.name().to_string());
        }
        Ok(())
    })
    .await?;
    app.publish(ServerEvent::Persona);
    app.publish(ServerEvent::Settings);
    Ok(())
}

/// The settings as they stand.
pub fn settings(app: &Shared) -> AgentSettings {
    AgentSettings {
        connected: connected(app),
        start_agent: app.settings().start_agent,
    }
}

/// Takes kelve out of an agent, its hook and its MCP server; or lets kelve
/// start the person's agent for checks and Try it, or not.
pub async fn set_settings(app: &Shared, change: AgentSettingsIn) -> ApiResult<AgentSettings> {
    if let Some(on) = change.start_agent {
        app.update_settings(|s| {
            s.start_agent = on;
            Ok(())
        })
        .await?;
    }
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
