//! The person's settings: how things look, and the agents kelve is
//! connected to.

use axum::Json;
use axum::extract::State;
use kelve_core::views::{AgentSettings, AgentSettingsIn, ServerEvent, Settings, SettingsIn};

use crate::auth::Me;
use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

pub async fn get(State(app): State<Shared>, _me: Me) -> ApiResult<Json<Settings>> {
    Ok(Json(view(&app)))
}

/// The settings as the page shows them.
fn view(app: &Shared) -> Settings {
    let mut view = app.settings().view();
    view.hook = hook_installed(app);
    view.hooks_elsewhere = hooks_elsewhere(app);
    view
}

/// The agents other than the person's whose settings have kelve's hook, as
/// people name them: so a hook put in for another agent is no surprise.
fn hooks_elsewhere(app: &Shared) -> Vec<String> {
    let mine = hook_agent(app);
    kelve_core::hook::Agent::ALL
        .into_iter()
        .filter(|a| Some(*a) != mine)
        .filter(|a| crate::hooks::installed(*a, &app.config.agents_home, &app.config.claude_dir))
        .map(|a| a.shown().to_string())
        .collect()
}

/// The hooks of the agent the person uses, when it has them.
fn hook_agent(app: &Shared) -> Option<kelve_core::hook::Agent> {
    use kelve_core::hook::Agent;
    use kelve_core::views::AgentKind;
    match app.settings().agent {
        AgentKind::ClaudeCode => Some(Agent::Claude),
        AgentKind::Codex => Some(Agent::Codex),
        AgentKind::Cursor => Some(Agent::Cursor),
        AgentKind::Gemini => Some(Agent::Gemini),
        AgentKind::Other => None,
    }
}

fn hook_installed(app: &Shared) -> bool {
    hook_agent(app).is_some_and(|a| {
        crate::hooks::installed(a, &app.config.agents_home, &app.config.claude_dir)
    })
}

/// Adds kelve's hook to the person's agent's settings, or takes it out, leaving
/// everything else in the file as it was.
fn set_hook(app: &Shared, on: bool) -> ApiResult<()> {
    let Some(agent) = hook_agent(app) else {
        return Err(ApiError::bad_request(
            "kelve has no hook for that agent. Connect another agent with `kelve setup`.",
        ));
    };
    crate::hooks::set(agent, on, &app.config.agents_home, &app.config.claude_dir)
        .map(|_| ())
        .map_err(|e| {
            tracing::warn!(agent = agent.name(), "couldn't change an agent's hooks");
            ApiError::bad_request(e)
        })
}

pub async fn post(
    State(app): State<Shared>,
    _me: Me,
    Json(change): Json<SettingsIn>,
) -> ApiResult<Json<Settings>> {
    if let Some(on) = change.hook {
        set_hook(&app, on)?;
    }
    app.update_settings(|s| s.apply(change).map_err(ApiError::bad_request))
        .await?;
    app.publish(ServerEvent::Settings);
    Ok(Json(view(&app)))
}

/// The agents connected, and whether kelve starts yours for comparisons.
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
