//! kelve's own model, on the person's key: the providers and models they can
//! choose, what Settings shows of it, and how a key is shown and checked.
//! Pure: the server keeps the key and checks it with the provider
//! (`server::model`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Whose model kelve calls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ModelProvider {
    #[default]
    Anthropic,
    #[serde(rename = "openai")]
    OpenAi,
}

impl ModelProvider {
    pub const ALL: [ModelProvider; 2] = [ModelProvider::Anthropic, ModelProvider::OpenAi];

    /// How it's named in a store's key and a log line.
    pub fn name(self) -> &'static str {
        match self {
            ModelProvider::Anthropic => "anthropic",
            ModelProvider::OpenAi => "openai",
        }
    }

    /// How people name it.
    pub fn shown(self) -> &'static str {
        match self {
            ModelProvider::Anthropic => "Anthropic",
            ModelProvider::OpenAi => "OpenAI",
        }
    }

    /// Where it's reached, unless `KELVE_MODEL_URL` says otherwise.
    pub fn base(self) -> &'static str {
        match self {
            ModelProvider::Anthropic => "https://api.anthropic.com",
            ModelProvider::OpenAi => "https://api.openai.com",
        }
    }

    /// The models kelve offers for it, the default first: each provider's
    /// own names, as its docs give them (Anthropic's and OpenAI's model
    /// pages, 11 November 2026).
    pub fn models(self) -> &'static [(&'static str, &'static str, &'static str)] {
        match self {
            ModelProvider::Anthropic => &[
                (
                    "claude-opus-5-5",
                    "Opus 5.5",
                    "The most capable for kelve’s jobs, at a fair price.",
                ),
                (
                    "claude-sonnet-5-5",
                    "Sonnet 5.5",
                    "Quicker, and half the price of Opus.",
                ),
                (
                    "claude-haiku-5-5",
                    "Haiku 5.5",
                    "The quickest and cheapest. Good enough for small jobs.",
                ),
                (
                    "claude-fable-5-2",
                    "Fable 5.2",
                    "The most capable of all, at twice the price of Opus.",
                ),
            ],
            ModelProvider::OpenAi => &[
                (
                    "gpt-6-astra",
                    "GPT-6 Astra",
                    "OpenAI’s most capable, and its dearest.",
                ),
                (
                    "gpt-6.1-sol",
                    "GPT-6.1 Sol",
                    "Nearly as capable, for a fifth of the price.",
                ),
                (
                    "gpt-6.1-terra",
                    "GPT-6.1 Terra",
                    "Quicker and cheaper again.",
                ),
                (
                    "gpt-6-luna",
                    "GPT-6 Luna",
                    "The quickest and cheapest. Good enough for small jobs.",
                ),
            ],
        }
    }

    /// The model kelve uses unless the person chooses.
    pub fn default_model(self) -> &'static str {
        self.models()[0].0
    }

    /// The model to call: the one chosen, when it's one of this provider's,
    /// else its default.
    pub fn model(self, chosen: &str) -> &'static str {
        self.models()
            .iter()
            .find(|(id, _, _)| *id == chosen.trim())
            .map(|(id, _, _)| *id)
            .unwrap_or_else(|| self.default_model())
    }
}

/// A choice Settings offers: its value, its name, and a line on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelOption {
    pub value: String,
    pub label: String,
    pub what: String,
}

/// kelve's model, as Settings shows it. The key is never sent back: only
/// its kind's beginning, then dots.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelView {
    pub provider: ModelProvider,
    pub providers: Vec<ModelOption>,
    pub model: String,
    /// The provider's models, the default first.
    pub models: Vec<ModelOption>,
    /// The key kept for this provider, masked: `sk-ant-api03-••••••••`.
    pub key: Option<String>,
}

/// A change to kelve's model: only what's given changes. A key of `""`
/// forgets the one kept for the provider.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ModelIn {
    #[ts(optional)]
    pub provider: Option<ModelProvider>,
    #[ts(optional)]
    pub model: Option<String>,
    #[ts(optional)]
    pub key: Option<String>,
}

/// What came of checking the key: whether it worked, in a full sentence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelChecked {
    pub ok: bool,
    pub said: String,
}

/// The beginnings of keys, shown in the clear so one key can be told from
/// another; the longest first.
const PREFIXES: [&str; 6] = [
    "sk-ant-api03-",
    "sk-ant-oat01-",
    "sk-proj-",
    "sk-ant-",
    "sk-svcacct-",
    "sk-",
];

/// A key as Settings shows it: its kind's beginning, then dots. Nothing of
/// what makes it secret.
pub fn masked(key: &str) -> String {
    let pre = PREFIXES
        .iter()
        .find(|p| key.starts_with(*p) && key.len() > p.len() + 8)
        .copied()
        .unwrap_or("");
    format!("{pre}••••••••")
}

/// Whether a key looks like one for this provider: why not, in a sentence
/// that says what to do.
pub fn check_key(provider: ModelProvider, key: &str) -> Result<(), String> {
    if key.len() < 20 || key.len() > 500 || key.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!(
            "That doesn’t look like an API key. Copy your key from {}’s console again, and paste it whole.",
            provider.shown()
        ));
    }
    match provider {
        ModelProvider::Anthropic if key.starts_with("sk-ant-oat") => Err(
            "That’s a subscription’s token. kelve’s model needs an API key, from the Claude Console.".into(),
        ),
        ModelProvider::Anthropic if key.starts_with("sk-proj-") => Err(
            "That looks like an OpenAI key. Choose OpenAI above, or paste an Anthropic key.".into(),
        ),
        ModelProvider::OpenAi if key.starts_with("sk-ant-") => Err(
            "That looks like an Anthropic key. Choose Anthropic above, or paste an OpenAI key.".into(),
        ),
        _ => Ok(()),
    }
}

/// The API version kelve speaks to Anthropic.
pub const ANTHROPIC_VERSION: &str = "2026-10-21";

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]
    use super::*;

    #[test]
    fn keys_are_masked_and_checked_for_their_provider() {
        assert_eq!(
            masked("sk-ant-api03-abcdefghijklmnop"),
            "sk-ant-api03-••••••••"
        );
        assert_eq!(masked("short"), "••••••••");
        assert!(!masked("sk-proj-abcdefghijklmnopqrstu").contains("abc"));
        assert!(check_key(ModelProvider::Anthropic, "sk-ant-api03-abcdefghijklmnop").is_ok());
        assert!(check_key(ModelProvider::Anthropic, "sk-ant-oat01-abcdefghijklmnop").is_err());
        assert!(check_key(ModelProvider::OpenAi, "sk-ant-api03-abcdefghijklmnop").is_err());
        assert!(check_key(ModelProvider::OpenAi, "sk-proj abc").is_err());
        assert_eq!(
            ModelProvider::Anthropic.model("nonsense"),
            "claude-opus-5-5"
        );
        assert_eq!(ModelProvider::OpenAi.model("gpt-6-luna"), "gpt-6-luna");
    }
}
