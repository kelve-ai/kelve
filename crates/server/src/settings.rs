//! The person's settings, as kelve keeps them: what the settings page
//! shows, and kelve's own model. What an older kelve kept beside them, such
//! as how your agent looked, is kept as it was, unread (`rest`).

use kelve_core::views::{AgentKind, Highlighting, SettingsIn, Size};
use serde::{Deserialize, Serialize};

/// The hints shown once, and the offers made once: the hook.
const HINTS: [&str; 1] = ["hook"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// The coding agent the person uses.
    pub agent: AgentKind,
    pub code_size: Size,
    pub text_size: Size,
    pub highlighting: Highlighting,
    /// The hints seen.
    pub hints: Vec<String>,
    /// kelve's own model (`model`): whose, which of theirs (empty for the
    /// provider's default), and the most tokens it may use a day.
    pub model_provider: kelve_core::model::ModelProvider,
    pub model: String,
    pub model_daily: i64,
    /// The model a comparison's runs use, as an older kelve's Settings chose
    /// it for checks: a model's ID, `own` for the model the agent uses, or
    /// nothing, for the one runs use unless told (`core::skills::runs::model`).
    pub check_model: String,
    /// What an older kelve kept here, kept as it was and never read, so
    /// changing a setting loses none of it.
    #[serde(flatten)]
    pub rest: serde_json::Map<String, serde_json::Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            agent: AgentKind::default(),
            code_size: Size::default(),
            text_size: Size::default(),
            highlighting: Highlighting::default(),
            hints: Vec::new(),
            model_provider: kelve_core::model::ModelProvider::default(),
            model: String::new(),
            model_daily: kelve_core::model::DAILY_DEFAULT,
            check_model: String::new(),
            rest: serde_json::Map::new(),
        }
    }
}

impl Settings {
    /// The settings as the API shows them.
    pub fn view(&self) -> kelve_core::views::Settings {
        kelve_core::views::Settings {
            agent: self.agent,
            code_size: self.code_size,
            text_size: self.text_size,
            highlighting: self.highlighting,
            hints: self.hints.clone(),
            hook: false,
            hooks_elsewhere: Vec::new(),
        }
    }

    /// Applies a change from the settings page, or says, in a sentence,
    /// what's wrong with it.
    pub fn apply(&mut self, change: SettingsIn) -> Result<(), String> {
        if let Some(agent) = change.agent {
            self.agent = agent;
        }
        if let Some(size) = change.code_size {
            self.code_size = size;
        }
        if let Some(size) = change.text_size {
            self.text_size = size;
        }
        if let Some(h) = change.highlighting {
            self.highlighting = h;
        }
        if let Some(hint) = change.hint_seen {
            if !HINTS.contains(&hint.as_str()) {
                return Err("That isn't a hint kelve shows.".into());
            }
            if !self.hints.contains(&hint) {
                self.hints.push(hint);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    #[test]
    fn bad_changes_say_why_good_ones_stick_and_what_was_kept_before_stays() {
        let kept = serde_json::json!({ "codeSize": "small", "look": { "hat": "wizard" }, "debriefs": "every" });
        let mut s: Settings = serde_json::from_value(kept).expect("reads");
        s.apply(SettingsIn {
            agent: Some(AgentKind::Codex),
            code_size: Some(Size::Large),
            highlighting: Some(Highlighting::None),
            hint_seen: Some("hook".into()),
            ..SettingsIn::default()
        })
        .expect("applied");
        s.apply(SettingsIn {
            hint_seen: Some("hook".into()),
            ..SettingsIn::default()
        })
        .expect("seen again");
        let v = s.view();
        assert_eq!(v.agent, AgentKind::Codex);
        assert_eq!(v.code_size, Size::Large);
        assert_eq!(v.text_size, Size::Medium);
        assert_eq!(v.highlighting, Highlighting::None);
        assert_eq!(v.hints, vec!["hook".to_string()], "once each");
        assert!(
            s.apply(SettingsIn {
                hint_seen: Some("<script>".into()),
                ..SettingsIn::default()
            })
            .is_err()
        );
        // What an older kelve kept is written back as it was.
        let written = serde_json::to_value(&s).expect("writes");
        assert_eq!(written["look"]["hat"], "wizard");
        assert_eq!(written["debriefs"], "every");
        assert_eq!(written["codeSize"], "large");
    }
}
