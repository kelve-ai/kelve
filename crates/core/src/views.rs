//! What kelve's local API sends and takes: who's asking, the agents
//! connected, the persona and what was learnt, the log's sessions,
//! Outside's episodes, reports of problems and updates. Plain data, exported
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
    /// The tour was played or skipped: kelve opens at home, not arriving.
    pub toured: bool,
    pub account: Account,
    /// kelve's model has a key: what needs it is asked for. With none, the
    /// app asks for a key there instead, without asking kelve.
    pub has_key: bool,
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

// ---------------------------------------------------------------- events

/// Something changed: fetch it again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum ServerEvent {
    Settings,
    /// The page kelve serves, by its build: on every stream, so a tab that
    /// reconnects to a kelve on another build reloads.
    Page {
        build: String,
    },
    /// The persona changed: lines learnt, its look, its character.
    Persona,
    /// The log changed: kelve's hook wrote a session's events, with no
    /// server, and kelve noticed (`server::sessions::watch`).
    Log,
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
    /// The persona is on in it: given its lines and character. Off, its
    /// sessions are still logged, and nothing is said to it.
    pub on: bool,
    /// How well kelve works with it, in a few words: "works best"
    /// (`agents::Works`).
    pub works: String,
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
    /// Where it came from, in words: "A late fee, line 15", or "The log".
    pub place: String,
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
            place: String::new(),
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

/// The person's name for their agent, as they change it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NameIn {
    pub name: String,
}

/// The persona turned on or off in one agent, by kelve's name for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentOnIn {
    pub agent: String,
    pub on: bool,
}

/// A look put back, as it was before one was tried on: none for the look
/// it starts with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LookBack {
    pub look: Option<crate::character::Look>,
    pub described: String,
}

// ---------------------------------------------------------------- the log

/// A session of the person's agent, as the log lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SessionRow {
    pub id: String,
    /// What the person first asked, on one line.
    pub title: String,
    /// The agent, as people call it: "Claude Code".
    pub agent: String,
    pub started: crate::Timestamp,
    #[ts(type = "number")]
    pub minutes: i64,
    /// The times kelve reminded it of the person's way.
    #[ts(type = "number")]
    pub reminders: i64,
}

/// A session, read as a flow: a line each, with each reminder in its place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SessionView {
    pub id: String,
    pub title: String,
    pub agent: String,
    pub started: crate::Timestamp,
    #[ts(type = "number")]
    pub minutes: i64,
    #[ts(type = "number")]
    pub reminders: i64,
    /// What the person first asked, whole.
    pub asked: String,
    /// Filled out from the agent's own session file: its words, its
    /// reasoning and what came back. Else only what kelve's hook saw.
    pub whole: bool,
    pub lines: Vec<SessionLine>,
}

/// A line of a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SessionLine {
    /// Its number in the session, from 1.
    pub n: u32,
    /// `you`, `kelve`, or the verb the agent's step reads as: `read`,
    /// `search`, `edit`, `run`, `hand`, `ask`, `plan`, `think` or `say`.
    pub kind: String,
    /// The line, as a flow writes it.
    pub text: String,
    pub at: Option<crate::Timestamp>,
    /// What came back, folded under it.
    pub back: Option<String>,
    pub failed: bool,
    /// For a reminder: when, and what kelve gave.
    pub reminder: Option<Reminder>,
    /// The lines kept from what the person said it should have done
    /// instead, here.
    pub instead: Vec<LineView>,
}

/// A reminder from kelve, in its place in a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Reminder {
    /// When it was given: "As the session started".
    pub when: String,
    /// The agent was told who it is.
    pub character: bool,
    pub lines: Vec<LineView>,
}

/// What the person says the agent should have done instead, at a line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InsteadIn {
    pub line: u32,
    pub wrote: String,
}

/// The line of instead as it's being written: up to the caret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InsteadOfferIn {
    pub before: String,
}

/// What's offered after the caret in a line of instead: the letters to
/// add, or nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InsteadOffer {
    pub offer: String,
}

// ---------------------------------------------------------------- outside

/// An episode, as Outside lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EpisodeRow {
    pub id: String,
    pub title: String,
    /// Only named: not out yet.
    pub coming: bool,
    /// In its own voice already, for the character as it is now: playing it
    /// needs nothing of kelve's model.
    pub voiced: bool,
}

/// Outside: the episodes, and whether the agent has a character yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EpisodesView {
    pub name: String,
    pub episodes: Vec<EpisodeRow>,
    pub character: bool,
}

/// An episode, played for the agent as it is now: its set, its cast, and
/// its film, a line at a time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EpisodeView {
    pub id: String,
    pub title: String,
    pub name: String,
    pub set: String,
    #[ts(type = "Record<string, string | number>")]
    pub props: serde_json::Value,
    #[ts(
        type = "Record<string, { x: number, standard?: boolean, hidden?: boolean, human?: Record<string, string | number> }>"
    )]
    pub cast: serde_json::Value,
    pub lines: Vec<FilmLineView>,
    /// In its own voice, from its character.
    pub voiced: bool,
}

/// A line of an episode's film.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FilmLineView {
    pub say: String,
    pub show: Vec<String>,
    pub echo: Option<Echo>,
}

/// Where a line of a film came from, said quietly under it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum Echo {
    /// One of their lines: where it came from, and their words.
    Line { place: String, said: String },
    /// "Who is Dot?": the prompt and their answer.
    Character { prompt: String, answer: String },
    /// It has no character yet.
    Flat { said: String },
}
