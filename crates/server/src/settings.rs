//! The person's settings, as kelve keeps them: kelve's own model, whether
//! they've had the tour, and their account.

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
}
