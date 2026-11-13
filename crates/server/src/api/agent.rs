//! What the person's own agent calls, through `kelve mcp` or the command
//! line, with this computer's secret: say it's here, and say it changed
//! kelve's hook. The hook's own moments go to `moment`. The agent never
//! reads what kelve keeps.

use axum::Json;
use axum::extract::State;
use kelve_core::views::ServerEvent;
use serde::Deserialize;
use serde_json::Value;

use crate::auth::Agent;
use crate::error::ApiResult;
use crate::state::Shared;

/// Who's calling: the agent, as it names itself, and the model and plan it
/// says it runs on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Caller {
    pub agent: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub plan: Option<String>,
}

impl Caller {
    /// The agent's name, kept short and plain.
    fn name(&self) -> String {
        let name: String = self
            .agent
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
            .take(60)
            .collect();
        if name.is_empty() {
            "agent".into()
        } else {
            name
        }
    }
}

/// A model or a plan as kelve keeps it: one plain line, short.
fn clip(m: &str) -> String {
    m.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect()
}

/// Says the agent is here, with the model and plan it runs on.
pub async fn hello(
    State(app): State<Shared>,
    _agent: Agent,
    Json(caller): Json<Caller>,
) -> ApiResult<Json<Value>> {
    let mut conn = app.db.acquire().await?;
    kelve_store::agents::seen(
        &mut conn,
        &caller.name(),
        caller.model.as_deref().map(clip).as_deref(),
        caller.plan.as_deref().map(clip).as_deref(),
    )
    .await?;
    drop(conn);
    app.publish(ServerEvent::Agent);
    Ok(Json(serde_json::json!({ "connected": true })))
}

/// The command line put kelve's hook in the agent's settings, or took it
/// out: a page that's open says so at once.
pub async fn hook_changed(State(app): State<Shared>, _agent: Agent) -> Json<Value> {
    app.publish(ServerEvent::Settings);
    Json(serde_json::json!({}))
}
