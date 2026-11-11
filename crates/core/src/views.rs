//! What kelve's local API sends and takes: settings, what's handed over,
//! the decision log, the persona and comparing. Plain data, exported to TypeScript for the web app
//! (`web/src/api/gen`), so the two never disagree.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::change::Origin;
use crate::time::Timestamp;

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

// ---------------------------------------------------------------- settings

/// Your settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Settings {
    /// The coding agent the person uses: named in what kelve says, and in
    /// the line that connects it.
    pub agent: AgentKind,
    /// How large code is drawn, and prose.
    pub code_size: Size,
    pub text_size: Size,
    /// Which parts of code have colours of their own.
    pub highlighting: Highlighting,
    /// The hints the person has seen, each shown once: `hook`.
    pub hints: Vec<String>,
    /// Whether the agent's settings have kelve's hook, which keeps a log of
    /// its sessions and gives it the person's rules.
    pub hook: bool,
    /// The other agents whose settings have kelve's hook, as people name
    /// them: "Codex".
    pub hooks_elsewhere: Vec<String>,
}

/// How large text is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

/// Which parts of code have colours of their own: strings, constants,
/// comments and definitions, or nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Highlighting {
    /// Everything an IDE colours: keywords, types, properties and calls too.
    #[default]
    Full,
    /// Only what you scan for: strings, constants, comments and what's defined.
    Quiet,
    /// Code in one colour.
    None,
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

/// A change to your settings: only what's given changes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SettingsIn {
    #[ts(optional)]
    pub agent: Option<AgentKind>,
    #[ts(optional)]
    pub code_size: Option<Size>,
    #[ts(optional)]
    pub text_size: Option<Size>,
    #[ts(optional)]
    pub highlighting: Option<Highlighting>,
    /// A hint the person has now seen.
    #[ts(optional)]
    pub hint_seen: Option<String>,
    /// Add kelve's hook to Claude Code's settings, or take it out.
    #[ts(optional)]
    pub hook: Option<bool>,
}

// ---------------------------------------------------------------- events

/// Something changed: fetch it again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum ServerEvent {
    Settings,
    /// Work was handed over.
    Opened,
    /// What's waiting for the person's agent changed.
    Asks,
    /// An agent called kelve.
    Agent,
    /// The page kelve serves, by its build: on every stream, so a tab that
    /// reconnects to a kelve on another build reloads.
    Page {
        build: String,
    },
    /// The person's skills, or their checks, changed.
    Skills,
    /// A debrief moved on: written, answered, researched, explained or sent;
    /// or a handover came in. Home and the debrief fetch again.
    Debriefs,
    /// The person's persona changed: a rule kept, written down by kelve's
    /// model, changed or retired.
    Persona,
    /// A comparison moved on: a run ended, its logs were read, its pairs
    /// made, or a pick or a reveal.
    Comparisons,
    /// Work was handed over: the kelve tab the person used last goes to it,
    /// if it was open by then. A tab opened since is for something else.
    Show {
        #[ts(type = "number")]
        opened: i64,
        /// When it was handed over, in ms since 1970.
        #[ts(type = "number")]
        at: i64,
    },
}

/// A job kept for the person's agent, as `kelve kept` lists them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Kept {
    #[ts(type = "number")]
    pub id: i64,
    /// `debrief`, `learn`, `research`, `explain`, `signal`, `question` or
    /// `draw`.
    pub kind: String,
    /// What it's for: "Debriefing kelve since main".
    pub about: String,
    /// Whether the agent has it now.
    pub taken: bool,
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

// ---------------------------------------------------------------- work handed over

/// Work handed over in kelve: a change in a repo.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Opened {
    #[ts(type = "number")]
    pub id: i64,
    /// The folder it's in, as the person would write it: `~/projects/kelve`.
    pub root: String,
    /// Which change: `uncommitted`, `against main`, `since main`, `commit 3f2a9c1`.
    pub change: Option<String>,
    /// What it is, in a few words: "Retries that back off", "Uncommitted changes".
    pub title: String,
    pub opened_at: crate::Timestamp,
    /// The agent's own line about the work, when an agent opened it.
    #[serde(default)]
    pub said: String,
    /// The agent that handed it over, when one did.
    #[serde(default)]
    pub agent: Option<String>,
    /// The latest handover kept for it, if there is one.
    #[serde(default)]
    #[ts(type = "number | null")]
    pub handover: Option<i64>,
    /// And its debrief, once there is one: where the app shows it.
    #[serde(default)]
    #[ts(type = "number | null")]
    pub debrief: Option<i64>,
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

/// Where a check is: only runs kelve has started count as under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CheckStage {
    /// No run is going: its signal is still to come from the jobs session,
    /// a run waits its turn, or kelve may not start the agent.
    Waiting,
    /// kelve is redoing past tasks with the person's agent, a run at a time.
    Checking,
    /// Every run is done, and kelve is comparing them.
    Comparing,
    /// It was stopped, and its runs are ending: from the moment it's
    /// stopped till their processes are gone. Never comparing: a run that
    /// was stopped isn't done.
    Stopping,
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

/// Settings for the agents connected, and for comparing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentSettings {
    pub connected: Vec<ConnectedAgent>,
    /// The agent kelve starts for a comparison's runs, each inside its own
    /// sandbox, as people name it ("Claude Code"): the person said yes at
    /// setup, or turned it on here. None when they haven't, or turned it
    /// off: then comparisons don't run.
    pub check_runs: Option<String>,
    /// Why kelve can't start that agent's runs where it runs, when it
    /// can't: its sandbox doesn't run on this system.
    pub check_runs_cant: Option<String>,
}

/// A change to those settings: only what's given changes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct AgentSettingsIn {
    /// Let kelve start the person's agent for comparisons' runs, or stop it.
    #[ts(optional)]
    pub check_runs: Option<bool>,
    /// Take kelve's hook out of this agent's settings, by kelve's name for it.
    #[ts(optional)]
    pub disconnect: Option<String>,
}

// ---------------------------------------------------------------- the persona

/// The person's persona: its records, every state, the newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaView {
    /// None until the first record is kept.
    #[ts(type = "number | null")]
    pub id: Option<i64>,
    pub name: String,
    pub kind: crate::persona::Kind,
    /// Whether the hook gives it: then it gives records, not skills.
    pub on: bool,
    pub records: Vec<PersonaRecordView>,
    /// The person's answers kelve's model hasn't written down yet: kept,
    /// and given as rules once it has.
    pub waiting: Vec<PersonaInputView>,
}

/// One record, with where it came from and how it's been used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaRecordView {
    #[ts(type = "number")]
    pub id: i64,
    /// Their answer, as they gave it.
    pub said: String,
    /// What it was about.
    pub about: crate::persona::About,
    pub rule: String,
    pub why: String,
    pub example: String,
    pub scope: crate::persona::Scope,
    pub situations: Vec<String>,
    pub state: crate::persona::State,
    /// The work handed over it was an answer about, by its number.
    #[ts(type = "number | null")]
    pub handover: Option<i64>,
    pub made: Timestamp,
    /// Times it was sent to the agent.
    #[ts(type = "number")]
    pub sent: i64,
    /// Times the person had to say it again after it was.
    #[ts(type = "number")]
    pub said_again: i64,
    pub last_sent: Option<Timestamp>,
    /// The group kelve put it under, named as a way of thinking; empty
    /// until it's grouped.
    pub group: String,
    /// When the agent is given it, as a plain sentence; empty until kelve
    /// has worked it out.
    pub when: String,
    /// Whose words the rule is.
    pub whose: crate::persona::Whose,
    pub expansion: crate::persona::Expansion,
    /// The decision in the log it came from, by its number there.
    #[ts(type = "number | null")]
    pub decision: Option<i64>,
    /// The answers and corrections it rests on: those that made it,
    /// strengthened it, or changed its words, the first first.
    pub inputs: Vec<PersonaInputView>,
    /// Times it held after a tool call its check was about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub held: Option<i64>,
    /// Times the agent went against it after a tool call its check was
    /// about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub broken: Option<i64>,
    /// When it isn't working, the sentence to show: "Given 6 times. Your
    /// agent still went against it twice." Absent while it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub not_working: Option<String>,
}

/// One of the person's answers, corrections or own rules, as they gave it,
/// with what it was about and where it came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaInputView {
    #[ts(type = "number")]
    pub id: i64,
    pub said: String,
    /// The question it answered, when there was one.
    pub question: String,
    /// What the agent decided, when it was about a decision.
    pub did: String,
    #[ts(type = "number | null")]
    pub handover: Option<i64>,
    #[ts(type = "number | null")]
    pub decision: Option<i64>,
    pub made: Timestamp,
}

/// A rule the person writes themselves, in their own words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaRuleIn {
    pub rule: String,
}

/// A rule the person changed or added, and what their agent is now told
/// of it, and when, in a sentence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaEditedView {
    pub record: PersonaRecordView,
    pub told: String,
}

/// Trying a moment: a situation the person might ask about, a file the
/// agent might use, or a command it might run, in a repository (the one
/// the agent was last given rules in, when none is named).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaTryIn {
    #[serde(default)]
    pub situation: Option<String>,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub root: Option<String>,
}

/// When a rule would be given, trying a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PersonaMoment {
    /// At the start of the session, one line each.
    Start,
    /// At the person's message.
    Message,
    /// Before the tool, with its example.
    Tool,
}

/// One rule that would be given, and when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaTriedView {
    #[ts(type = "number")]
    pub id: i64,
    pub rule: String,
    pub at: PersonaMoment,
}

/// What trying a moment found: the rules that would be given, the start's
/// first, and how much of the start's room their lines take, in characters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaTryView {
    pub root: String,
    pub lines: Vec<PersonaTriedView>,
    pub room_used: u32,
    pub room: u32,
}

/// One of the person's personas, with how many rules it has and the
/// repositories it has been given in, the latest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaSummaryView {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub kind: crate::persona::Kind,
    pub on: bool,
    #[ts(type = "number")]
    pub rules: i64,
    pub given_in: Vec<String>,
}

/// The person's personas. One is on at a time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonasView {
    pub personas: Vec<PersonaSummaryView>,
}

/// A persona's name, to make one or rename one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaNameIn {
    pub name: String,
}

/// The person's rewording of a record's rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaRewordIn {
    pub rule: String,
}

/// Where a record applies, as the person widens or narrows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonaScopeIn {
    pub scope: crate::persona::Scope,
}

// ---------------------------------------------------------------- the decision log

/// The decision log of work handed over (persona-loop-design.md, section
/// 3): a timeline, for reviewing and correcting. The person's requests are
/// the anchors; between them, stages of what the agent did; decisions are
/// the points among them, each with its detail.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogView {
    /// The hand-over it's of, and the debrief that keeps it.
    #[ts(type = "number")]
    pub handover: i64,
    #[ts(type = "number")]
    pub debrief: i64,
    pub title: String,
    pub branch: String,
    /// When it was handed over.
    pub at: Timestamp,
    pub state: LogState,
    /// While it's being read and can't go on: why, in a full sentence, such
    /// as kelve's model needing a key.
    pub said: Option<String>,
    /// How many tool calls the agent made, how many failed, and how long
    /// the work took, in ms, from the first event to the last.
    pub calls: u32,
    pub failed: u32,
    #[ts(type = "number")]
    pub took: i64,
    /// Whether it was read from a trace; false when there was none, and the
    /// log is the agent's account alone.
    pub traced: bool,
    pub requests: Vec<LogRequest>,
    /// What the agent said that the trace doesn't bear out, about no one
    /// decision.
    pub mismatches: Vec<String>,
    /// How many questions are waiting from this work.
    pub questions: u32,
    /// When the work was too long to look for decisions in all of it, the
    /// sentence that says its oldest requests are laid out as stages only.
    pub stages_only: Option<String>,
    /// What kelve's model took to find this log and write its questions.
    pub tokens: LogTokens,
}

/// Tokens kelve's model took, in and out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LogTokens {
    #[serde(rename = "in")]
    #[ts(type = "number")]
    pub tokens_in: i64,
    #[serde(rename = "out")]
    #[ts(type = "number")]
    pub tokens_out: i64,
}

/// How a decision log stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LogState {
    /// kelve is reading what the agent did: waiting for its account, or
    /// for kelve's model.
    Reading,
    Ready,
    /// kelve's model couldn't find the decisions, twice.
    Stopped,
}

/// One of the person's requests, and what came of it, in order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogRequest {
    /// What they asked, whole, with the agent's harness markup taken out
    /// and "(pasted text)" where they pasted something in; None for what
    /// came before their first request in the trace, or for decisions from
    /// the agent's account alone.
    pub said: Option<String>,
    /// Its first sentence or two, at most about 200 characters.
    pub said_short: Option<String>,
    pub at: Option<Timestamp>,
    pub steps: Vec<LogStep>,
}

/// A stage or a decision, as the timeline shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "step", rename_all = "camelCase")]
#[ts(export)]
pub enum LogStep {
    Stage(LogStage),
    Decision(Box<LogDecision>),
}

/// What the agent did between decisions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogStage {
    pub kind: crate::decisions::StageKind,
    pub summary: String,
    /// The events it covers, first and last.
    pub from: u32,
    pub to: u32,
    /// Its tool calls and how many failed, counted by kelve from the trace.
    pub calls: u32,
    pub failed: u32,
    /// The subagent whose work it was, in a few words; None for the
    /// session's own.
    pub by: Option<String>,
}

/// One decision, with all its detail.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogDecision {
    #[ts(type = "number")]
    pub id: i64,
    /// Its number in the log, from 1.
    pub number: u32,
    pub chose: String,
    /// The paths not taken.
    pub over: Vec<String>,
    /// Why, and where that comes from: empty when never said.
    pub why: String,
    pub why_source: crate::decisions::WhySource,
    pub why_events: Vec<u32>,
    pub kind: crate::decisions::DecisionKind,
    /// Whose call it was.
    pub origin: Origin,
    /// The events that show it.
    pub events: Vec<u32>,
    /// What it had seen before deciding.
    pub seen: Vec<LogSeen>,
    /// The number of the earlier decision it rests on, and what that chose.
    pub after: Option<u32>,
    pub after_chose: Option<String>,
    /// What followed from it: events, and lines in the change.
    pub followed: Vec<u32>,
    pub lines: Vec<LogLines>,
    /// Whether its account and the trace agree.
    pub checked: crate::decisions::Checked,
    /// What it said that the trace doesn't bear out, a sentence each.
    pub mismatches: Vec<String>,
    /// The record it followed, when the session was given one.
    #[ts(type = "number | null")]
    pub from_record: Option<i64>,
    /// The person's call on it.
    pub call: Option<LogCall>,
    /// The subagent that made it, in a few words; None for the session's
    /// own. Its `after` is the decision that started the subagent.
    pub by: Option<String>,
    /// What it did, up to five plain steps built from the events it cites:
    /// "Ran `cargo test --all`", "Edited `src/lib.rs`", "Read 3 files".
    pub did: Vec<crate::decisions::Did>,
}

/// Something the agent had seen before deciding.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogSeen {
    pub text: String,
    pub events: Vec<u32>,
}

/// Lines in the change, both ends included.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogLines {
    pub path: String,
    pub from: u32,
    pub to: u32,
}

/// The person's call on a decision: right, or corrected in their words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogCall {
    pub right: bool,
    /// Their correction, as they wrote it.
    pub words: Option<String>,
    pub at: Timestamp,
}

/// The questions kelve wrote from a decision log, one at a time, the most
/// worth asking first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogQuestions {
    #[ts(type = "number")]
    pub handover: i64,
    #[ts(type = "number")]
    pub debrief: i64,
    pub title: String,
    /// kelve's model is still writing them.
    pub writing: bool,
    pub questions: Vec<LogQuestion>,
}

/// One question, with the small piece of the log it's about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogQuestion {
    pub question: String,
    pub worth: crate::decisions::Worth,
    /// The request it's in, as `LogRequest` says it, and when it was made.
    pub request: Option<String>,
    pub request_short: Option<String>,
    pub request_at: Option<Timestamp>,
    /// The stage just before the decision.
    pub stage: Option<LogStage>,
    pub decision: LogDecision,
}

/// The person corrects a decision, in their own words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogCorrectIn {
    pub words: String,
}

/// The person answers a question about a decision, or lets it go.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogAnswerIn {
    #[ts(type = "number")]
    pub decision: i64,
    #[serde(default)]
    pub answer: String,
}

// ---------------------------------------------------------------- comparing

/// The past tasks a comparison could redo, the best first, each with why
/// (persona-loop-design.md, section 6); what starting one means; and the
/// comparisons there are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompareTasks {
    pub tasks: Vec<CompareTask>,
    /// Said when no task qualifies, in a full sentence. kelve never falls
    /// back to a task it learned from.
    pub none: Option<String>,
    /// How many runs of the person's agent a comparison takes, and that
    /// said plainly, before it starts.
    pub runs: u32,
    pub runs_said: String,
    /// Why a comparison can't start now, in a full sentence that says what
    /// to do: none when it can.
    pub blocked: Option<String>,
    /// The comparisons there are, the newest first.
    pub comparisons: Vec<ComparisonItem>,
}

/// A past task a comparison could redo, and why it qualifies.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompareTask {
    #[ts(type = "number")]
    pub task: i64,
    /// What the person asked.
    pub request: String,
    pub at: Timestamp,
    /// Whether it was done after the answers it tests.
    pub later: bool,
    /// How many of the persona's lines apply to it.
    pub records: u32,
    /// How big the change the person kept was.
    pub files: u32,
    pub lines: u32,
    /// Why it qualifies, a sentence each.
    pub why: Vec<String>,
}

/// A comparison, as a list shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ComparisonItem {
    #[ts(type = "number")]
    pub id: i64,
    pub request: String,
    pub made: Timestamp,
    pub state: ComparisonState,
}

/// The person starts a comparison of a past task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompareStartIn {
    #[ts(type = "number")]
    pub task: i64,
}

/// How a comparison stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ComparisonState {
    /// kelve's model is writing the stand-in's lines.
    Making,
    /// The person's agent is redoing the task.
    Running,
    /// kelve's model is reading each run as a decision log.
    Reading,
    /// kelve's model is pairing the runs' decisions.
    Pairing,
    /// Ready for the person's picks.
    Ready,
    /// The person finished picking, both ways: revealed.
    Finished,
    /// It couldn't go on: `said` says why.
    Failed,
}

/// How far a comparison has got, said plainly. Nothing in it says which
/// run had what.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ComparisonProgress {
    #[ts(type = "number")]
    pub id: i64,
    pub request: String,
    pub state: ComparisonState,
    /// Where it's got, or why it stopped, in a full sentence.
    pub said: String,
    /// The runs in all, those that finished, those that didn't and won't
    /// count, and those going now.
    pub runs: u32,
    pub finished: u32,
    pub failed: u32,
    pub running: u32,
    /// Each run that didn't count, why, a sentence each.
    pub failures: Vec<String>,
}

/// One comparison of the person's persona against nothing or against the
/// stand-in: the two runs as two decision logs, Run 1 and Run 2, in an
/// order chosen at random and kept, and their decisions paired. Until the
/// person finishes picking, nothing in it says which run had their persona,
/// and tokens and turns are withheld.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompareView {
    #[ts(type = "number")]
    pub id: i64,
    pub against: crate::compare::Against,
    pub request: String,
    pub state: ComparisonState,
    /// Why it can't be shown yet, while it runs or after it failed.
    pub said: Option<String>,
    /// How many runs each side's differences held across: two, or one when
    /// a run didn't count, when what differs is an illustration.
    pub repeats: u32,
    pub run1: CompareRun,
    pub run2: CompareRun,
    /// What the runs decided, paired by what it's about, in order.
    pub pairs: Vec<ComparePair>,
    /// The differences the person picks at, and how many they've picked.
    pub differences: u32,
    pub picked: u32,
    /// Whether they've finished picking here.
    pub finished: bool,
    /// Once they've finished picking both ways: which was which.
    pub reveal: Option<CompareReveal>,
}

/// One side's run as a decision log, in the log's own shapes. Before the
/// reveal no decision says which record it followed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompareRun {
    pub requests: Vec<LogRequest>,
    pub calls: u32,
    pub failed: u32,
}

/// Something the runs decided, paired: the decision on each side by its
/// number in that side's log, none where that side made none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ComparePair {
    #[ts(type = "number")]
    pub id: i64,
    pub about: String,
    pub state: crate::compare::PairState,
    pub run1: Option<u32>,
    pub run2: Option<u32>,
    /// The person's pick, at a difference.
    pub pick: Option<ComparePick>,
}

/// What the person picked at a difference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ComparePick {
    Run1,
    Run2,
    Same,
}

/// The person picks the decision they prefer at a difference: Run 1's or
/// Run 2's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ComparePickIn {
    pub run: u8,
}

/// Which run had the person's persona, what they preferred from each, what
/// each cost, and the record behind each pick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompareReveal {
    /// The run that had their persona: 1 or 2.
    pub persona: u8,
    /// Of the differences they chose between, how many they preferred from
    /// their persona's run and from the other, and how many were the same
    /// to them.
    pub preferred: u32,
    pub other: u32,
    pub same: u32,
    /// Said plainly: which run had what, and what they preferred.
    pub said: String,
    /// What the stand-in is, against the stand-in.
    pub stand_in: Option<String>,
    pub run1: CompareCost,
    pub run2: CompareCost,
    pub picks: Vec<CompareRevealPick>,
}

/// What a side's runs took, on average over those that counted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompareCost {
    #[ts(type = "number | null")]
    pub tokens: Option<i64>,
    pub turns: Option<u32>,
    pub runs: u32,
}

/// A pick, revealed: whether it was for the persona's run, and the record
/// that caused the difference, when the log says the run followed one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompareRevealPick {
    #[ts(type = "number")]
    pub pair: i64,
    pub pick: ComparePick,
    pub persona: bool,
    #[ts(type = "number | null")]
    pub record: Option<i64>,
    pub rule: Option<String>,
}

/// The experiment so far, across finished comparisons: against nothing and
/// against the stand-in. No pass mark: that's the person's to set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompareSummary {
    pub comparisons: u32,
    pub nothing: CompareShare,
    pub stand_in: CompareShare,
}

/// Of the differing decisions the person chose between, how many they
/// preferred from their persona's run and from the other, how many were
/// the same to them, the share from their persona's, and in how many tasks
/// their persona's run won the majority.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompareShare {
    pub tasks: u32,
    pub preferred: u32,
    pub other: u32,
    pub same: u32,
    pub share: Option<f64>,
    pub won: u32,
}
