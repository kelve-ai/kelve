//! The person's settings, as kelve keeps them: kelve's own model, whether
//! they've had the tour, their account, and the agents their persona is
//! off in.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// kelve's own model (`model`): whose, and which of theirs (empty for
    /// the provider's default).
    pub model_provider: kelve_core::model::ModelProvider,
    pub model: String,
    /// The tour was played or skipped.
    pub toured: bool,
    /// Signed in to their kelve account: for now, a stand-in for the
    /// shared API, which isn't there yet (`api::account`).
    pub signed_in: bool,
    /// The agents the persona is off in, by kelve's name for each: their
    /// sessions are still logged, and nothing is said to them.
    pub off: Vec<String>,
    /// kelve may start the person's agent for checks and Try it, each
    /// time in its own sandbox: their yes at setup (`kelve setup`), which
    /// Settings turns off.
    pub start_agent: bool,
}

impl Settings {
    /// As kept in the store: what kelve's hook reads, with no server.
    pub async fn read(conn: &mut kelve_store::Conn) -> kelve_store::Result<Self> {
        Ok(serde_json::from_value(kelve_store::settings::get(conn).await?).unwrap_or_default())
    }
}
