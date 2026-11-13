//! What kelve's local API sends and takes: who's asking, the agents
//! connected, reports of problems and updates. Plain data, exported
//! to TypeScript for the web app (`web/src/api/gen`), so the two never
//! disagree.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

// ---------------------------------------------------------------- you

/// Whether kelve can do anything yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Me {
    /// The agent that last did kelve's work, if one has: kelve shows
    /// getting started until one connects.
    pub agent: Option<AgentSeen>,
    /// Every agent that asked kelve for something in the last 30 days, the
    /// latest first.
    pub agents: Vec<AgentSeen>,
    /// The coding agents installed here, found by their commands.
    pub found: Vec<AgentKind>,
    /// The tour was played or skipped: kelve opens at home, not arriving.
    pub toured: bool,
    pub account: Account,
}

/// The person's kelve account: signed in, or signing in while their
/// browser has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Account {
    pub signed_in: bool,
    /// Signing in: their browser has it for a moment.
    pub opening: bool,
}

/// Which kelve this is, and the newest out, when that's newer: what
/// settings shows, and what `kelve update` and `kelve status` ask.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateView {
    /// This kelve's version: `0.2.1`.
    pub version: String,
    /// The newest release, once kelve has heard of one newer than this.
    pub newer: Option<NewerKelve>,
}

/// A newer kelve, as its release says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewerKelve {
    pub version: String,
    /// The first line of its notes, plain: empty when they say nothing.
    pub line: String,
}

/// A coding agent the person uses with kelve.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AgentKind {
    #[default]
    ClaudeCode,
    Codex,
    Cursor,
    Gemini,
    /// Any other agent that speaks MCP.
    Other,
}

// ---------------------------------------------------------------- events

/// Something changed: fetch it again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum ServerEvent {
    Settings,
    /// An agent called kelve.
    Agent,
    /// The page kelve serves, by its build: on every stream, so a tab that
    /// reconnects to a kelve on another build reloads.
    Page {
        build: String,
    },
}

/// The agent that last did kelve's work, as settings show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentSeen {
    /// As it names itself: `claude-code`.
    pub name: String,
    pub model: Option<String>,
    pub plan: Option<String>,
    pub last_seen_at: crate::Timestamp,
}

/// A report of something that went wrong, kept for the person and sent
/// nowhere: shown as it is, with an issue it could make.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Problem {
    pub id: String,
    /// What went wrong: `kelve stopped`, or `the page`.
    pub what: String,
    pub at: crate::Timestamp,
    /// The report, exactly as it's kept and as an issue would carry it.
    pub text: String,
    /// A new issue on kelve's repository, filled in with the report.
    pub issue: String,
}

/// An error on kelve's page, to keep a report of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PageProblem {
    pub message: String,
    pub stack: String,
}

/// An agent whose settings hold kelve's hook.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConnectedAgent {
    /// As kelve names it: `claude`.
    pub agent: String,
    /// As people call it: "Claude Code".
    pub name: String,
}

/// Settings for the agents connected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentSettings {
    pub connected: Vec<ConnectedAgent>,
}

/// A change to those settings: only what's given changes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct AgentSettingsIn {
    /// Take kelve's hook out of this agent's settings, by kelve's name for it.
    #[ts(optional)]
    pub disconnect: Option<String>,
}
