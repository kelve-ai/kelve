//! The person's settings, as kelve keeps them: kelve's own model.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// kelve's own model (`model`): whose, and which of theirs (empty for
    /// the provider's default).
    pub model_provider: kelve_core::model::ModelProvider,
    pub model: String,
}
