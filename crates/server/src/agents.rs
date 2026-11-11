//! The agents kelve is connected to, by its hook in their settings, and
//! whether kelve may start the person's agent for comparisons' runs, for
//! Settings, under Agents.

use kelve_core::hook::Agent;
use kelve_core::views::{AgentSettings, AgentSettingsIn, ConnectedAgent, ServerEvent};

use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// The agents whose settings hold kelve's hook.
pub fn connected(app: &Shared) -> Vec<ConnectedAgent> {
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
        check_runs: crate::check_runner::allowed(&app.config.data).map(|a| a.shown().to_string()),
        check_runs_cant: crate::check_runner::agent(app).and_then(Result::err),
    }
}

/// The agent kelve starts for comparisons' runs when the person turns them
/// on in Settings: the one they said yes to before, else the first connected
/// one kelve can run headless.
fn agent_for_runs(app: &Shared) -> Option<Agent> {
    crate::check_runner::allowed(&app.config.data).or_else(|| {
        connected(app)
            .into_iter()
            .filter_map(|c| Agent::parse(&c.agent))
            .find(|a| kelve_core::skills::runs::recipe(*a).is_some())
    })
}

/// Changes them, or takes kelve's hook out of an agent's settings.
pub async fn set_settings(app: &Shared, change: AgentSettingsIn) -> ApiResult<AgentSettings> {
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
    // Starting the person's agent for comparisons' runs: their yes, here,
    // or taken back. Off, any run going stops.
    if let Some(on) = change.check_runs {
        let agent = if on {
            Some(agent_for_runs(app).ok_or_else(|| {
                ApiError::bad_request(
                    "kelve doesn’t know which agent to start for comparisons. Run `kelve setup` where you use it, and say yes.",
                )
            })?)
        } else {
            None
        };
        crate::check_runner::allow(&app.config.data, agent).map_err(|e| {
            tracing::warn!(error = %e, "couldn't keep whether kelve starts the agent for comparisons");
            ApiError::internal(e)
        })?;
        if !on {
            app.runner.stop_all();
        }
    }
    app.publish(ServerEvent::Settings);
    Ok(settings(app))
}
