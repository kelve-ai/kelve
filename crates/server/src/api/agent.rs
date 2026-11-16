//! What kelve's own command line calls with this computer's secret, beside
//! signing in and stopping: it says it changed kelve's hook, or what kelve
//! may do, at setup. kelve's hook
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
    // Setup may have let kelve start the person's agent, in the store.
    if let Err(e) = app.reload().await {
        tracing::warn!(error = ?e, "couldn't read the settings again after setup");
    }
    app.publish(ServerEvent::Settings);
    Json(serde_json::json!({}))
}
