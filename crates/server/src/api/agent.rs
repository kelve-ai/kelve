//! What kelve's own command line calls with this computer's secret, beside
//! signing in and stopping: it says it changed kelve's hook. kelve's hook
//! and MCP server never call here: they read and write the store
//! themselves (`persona`).

use axum::Json;
use axum::extract::State;
use kelve_core::views::ServerEvent;
use serde_json::Value;

use crate::auth::Agent;
use crate::state::Shared;

/// The command line put kelve's hook in the agent's settings, or took it
/// out: a page that's open says so at once.
pub async fn hook_changed(State(app): State<Shared>, _agent: Agent) -> Json<Value> {
    app.publish(ServerEvent::Settings);
    Json(serde_json::json!({}))
}
