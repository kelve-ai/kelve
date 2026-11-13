//! What kelve's local API sends and takes: who's asking, the agents
//! connected, the persona and what was learnt, reports of problems and
//! updates. Plain data, exported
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
    /// The persona changed: lines learnt, its look, its character.
    Persona,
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

// ---------------------------------------------------------------- the persona

/// A line, as the person's page shows it: its trait, and opened, its
/// sentence, where it came from, their words and the date.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LineView {
    #[ts(type = "number")]
    pub id: i64,
    #[serde(rename = "trait")]
    #[ts(rename = "trait")]
    pub trait_: String,
    pub sentence: String,
    /// When the agent hears it: its cue, without "When".
    pub cue: String,
    /// Their reason, as they gave it: empty when they gave none.
    pub reason: String,
    /// Their own words it came from, as they wrote them.
    pub said: Vec<String>,
    pub area: String,
    pub origin: crate::line::Origin,
    /// `active`, `replaced` or `removed`.
    pub state: String,
    /// Times it was given.
    #[ts(type = "number")]
    pub given: i64,
    pub made: crate::Timestamp,
}

impl LineView {
    pub fn of(l: &crate::line::Line) -> LineView {
        LineView {
            id: l.id,
            trait_: crate::line::render(l, crate::line::Form::Quarters),
            sentence: l.sentence.clone(),
            cue: l.parts.when.clone(),
            reason: l.parts.reason.clone(),
            said: l.said.clone(),
            area: l.area.clone(),
            origin: l.origin.clone(),
            state: l.state.name().to_string(),
            given: l.used.given,
            made: crate::Timestamp(
                chrono::DateTime::from_timestamp_millis(l.made).unwrap_or_default(),
            ),
        }
    }
}

/// An area's lines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AreaLines {
    pub area: String,
    pub title: String,
    pub lines: Vec<LineView>,
}

/// The persona: its name, the agents it's on in, its look, its character
/// as written, its active lines by area, and the words its agent is given
/// as a session starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaView {
    pub name: String,
    pub agents: Vec<ConnectedAgent>,
    pub look: Option<crate::character::Look>,
    pub character: String,
    pub areas: Vec<AreaLines>,
    pub start: String,
}

/// What was learnt from a run: the lines kept or changed, and how many of
/// its partings were only order, already said, or left for later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Learnt {
    pub lines: Vec<LineView>,
    /// Lines of theirs each found to say the same again: they gained the
    /// new words.
    #[ts(type = "Array<number>")]
    pub same: Vec<i64>,
    /// Lines a new one replaced.
    #[ts(type = "Array<number>")]
    pub replaced: Vec<i64>,
    /// Partings that were only order, not a wish.
    pub order: usize,
    /// Partings left to learn from later: their lines failed kelve's checks
    /// twice.
    pub left: usize,
}
