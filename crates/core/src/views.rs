//! What kelve's local API sends and takes: home, debriefs, skills, your
//! agent, what's open and settings. Plain data, exported to TypeScript for the web app
//! (`web/src/api/gen`), so the two never disagree.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::character::{Character, Look, Move, Part, Slot};
use crate::debrief::{Followed, Origin};
use crate::due::DebriefsWhen;
use crate::skills::{SectionKind, SkillKind, WorkKind};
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
    /// Whether kelve sends its hosted service a count of how it was used,
    /// once a week: numbers only. Off until the person turns it on.
    pub share_counts: bool,
    /// What turned counts off where kelve runs, whatever was chosen:
    /// `DO_NOT_TRACK` or `KELVE_TELEMETRY`. None when nothing did.
    pub counts_off: Option<String>,
    /// The coding agent the person uses: named in what kelve says, and in
    /// the line that connects it.
    pub agent: AgentKind,
    /// How large code is drawn, and prose: debriefs and skills.
    pub code_size: Size,
    pub text_size: Size,
    /// Which parts of code have colours of their own.
    pub highlighting: Highlighting,
    /// The hints the person has seen, each shown once: `hook`, `met`.
    pub hints: Vec<String>,
    /// Whether the agent's settings have kelve's hook, which gives it the
    /// person's skills as it works.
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
    pub share_counts: Option<bool>,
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

// ---------------------------------------------------------------- counts

/// The weekly count of how kelve was used: this week's so far, exactly as
/// it would go, and the ones sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CountsView {
    /// This week's count so far, as the JSON that would be sent.
    pub this_week: String,
    /// The counts sent, newest first.
    pub sent: Vec<CountSent>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CountSent {
    /// The Monday the week began.
    pub week: String,
    /// Exactly what was sent.
    pub report: String,
}

/// Where to send the browser to sign in to kelve's hosted service.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HostedSignIn {
    pub address: String,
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

/// kelve's jobs session: the one session of their own agent the person
/// started to do kelve's jobs (`/kelve-jobs`, or "Do kelve's jobs as they
/// come"), which `kelve wait` keeps up. Only it does them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JobsSession {
    /// Whether one is doing kelve's jobs now.
    pub active: bool,
    /// The latest, active or not: the agent as it names itself
    /// (`claude-code`), the model it said, as people name it ("Opus 5.5",
    /// `hosted::model_said`), and the folder it runs in, by name. None until
    /// one has been.
    pub agent: Option<String>,
    pub model: Option<String>,
    pub folder: Option<String>,
    /// When it started, and when kelve last heard from it.
    pub since: Option<crate::Timestamp>,
    pub last_seen: Option<crate::Timestamp>,
    /// The job it's doing now, if any.
    pub now: Option<JobDone>,
    /// The jobs it did today, the latest first, with what came of each.
    pub today: Vec<JobDone>,
    /// A check's run couldn't sign in to Claude Code from its temporary
    /// home, and kelve keeps no token for check runs: the jobs step asks,
    /// once, for one from `claude setup-token`.
    pub check_sign_in: bool,
    /// What checks wait for the person to do before their runs can start,
    /// when they do: their agent's command line isn't signed in, or isn't
    /// found. None when nothing's needed.
    pub check_needs: Option<CheckNeeds>,
    /// How many of kelve's jobs wait for it.
    #[ts(type = "number")]
    pub waiting: i64,
    /// What waits, said for the line that tells the person to start a
    /// session: "your “Walk folders with walkdir” part waits to be checked".
    /// None with nothing waiting.
    pub waits: Option<String>,
    /// A check kelve is running itself, with how far it's got: "Checking
    /// “Walk folders with walkdir” on past work", 2 of 4 runs done. None
    /// when none is.
    pub checking: Option<KelveChecking>,
}

/// A check kelve is running itself, starting the person's agent for its
/// runs: what it's for, and its runs done of how many.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KelveChecking {
    pub about: String,
    pub progress: CheckProgress,
    /// The check was stopped, and its runs are ending: "Stopping the runs",
    /// till they're gone.
    pub stopping: bool,
}

/// A job kelve's jobs session took, and what came of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JobDone {
    #[ts(type = "number")]
    pub job: i64,
    /// `debrief`, `learn`, `research`, `explain`, `signal`, `question` or
    /// `draw`.
    pub kind: String,
    /// What it's for: "Checking “Exit 1 on a bad argument” on past work".
    pub about: String,
    /// When it was taken, for the job it's doing; else when it came to
    /// what it did.
    pub at: crate::Timestamp,
    pub came: JobCame,
    /// Why, for a job set aside, or one whose answers didn't fit.
    pub why: Option<String>,
    /// For a check's runs it's doing: how many the agent said finished, of
    /// how many.
    pub progress: Option<CheckProgress>,
}

/// What came of a job kelve's jobs session took.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum JobCame {
    /// It's doing it now.
    Doing,
    /// Handed in, and taken.
    Done,
    /// Set aside, as one it couldn't do properly.
    SetAside,
    /// Its answers didn't fit what the job asked, twice: put aside.
    NotTaken,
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

// ---------------------------------------------------------------- skills

/// What a part's checks found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PartCheck {
    /// Not checked yet: it can be.
    #[default]
    NotChecked,
    /// Its check is asked for, and no agent has taken any of it to do yet:
    /// nothing has started.
    Waiting,
    /// An agent is redoing past tasks, with it and without.
    Checking,
    /// It changes what the agent does: it stays.
    Works,
    /// The agent does it anyway: it can go.
    NoDifference,
    /// The agent still got it wrong with it: it needs other words.
    Failed,
    /// Not checked by a redo, but the agent followed it in real work, more
    /// than once: it counts.
    Held,
}

/// Where a part came from, as its margin says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PartSource {
    /// What the person told their agent while it worked.
    Said,
    /// What they changed after it handed over.
    Edit,
    /// A decision they kept, or changed, in a debrief.
    Debrief,
    /// What they wrote in the file themselves.
    ByHand,
}

/// One piece of a part's evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PartEvidence {
    pub source: PartSource,
    /// What showed it, in a line.
    pub text: String,
    pub at: Timestamp,
    /// The debrief it came from, when it came from one.
    pub debrief: Option<String>,
}

/// A skill in the skills page's list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillItem {
    /// How the app addresses it: its name for one of the person's own, its
    /// number for a project's.
    pub id: String,
    /// Its name, as its folder and front matter have it: `rust`.
    pub name: String,
    /// Its title, as people read it: "Rust".
    pub title: String,
    pub kind: SkillKind,
    /// The kind of work a "how you like it" skill is for.
    pub work: Option<WorkKind>,
    /// The project a project's skill is kept in, by its folder's name.
    pub project: Option<String>,
    pub parts: u32,
    /// How many of its parts failed their checks.
    pub failed: u32,
    /// How many things wait for the person's say in it.
    pub to_choose: u32,
    /// Whether its parts are being checked now.
    /// A check is asked for, and no agent has taken any of it yet.
    pub waiting: bool,
    pub checking: bool,
    /// The agent followed one of its parts in the person's work this week.
    pub followed: bool,
}

/// The skills page's list, in its four groups.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillsView {
    /// Skills kelve suggests, not made yet.
    pub suggested: Vec<SuggestedItem>,
    /// The person's skills and their projects', one list by name: a skill
    /// can be called anything, and the agent finds it by what it's for.
    pub skills: Vec<SkillItem>,
}

/// A suggested skill, in the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SuggestedItem {
    pub id: String,
    pub title: String,
}

/// One skill, as its page shows it: rendered with its margin, or as its
/// `SKILL.md`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillView {
    /// How the app addresses it, as in the list.
    pub id: String,
    pub name: String,
    pub title: String,
    /// What it's for: the line under its title.
    pub intro: String,
    pub description: String,
    pub kind: SkillKind,
    pub work: Option<WorkKind>,
    pub project: Option<String>,
    /// The `SKILL.md`, as it is.
    pub markdown: String,
    pub sections: Vec<SkillSectionView>,
    /// How many lines it has, and the most it can.
    pub lines: u32,
    pub most_lines: u32,
    /// What's wrong with the file, as sentences that say what to change.
    pub problems: Vec<String>,
    /// What checking its parts not checked yet would take.
    pub offer: CheckOffer,
    /// Its check, while it runs.
    pub running: Option<CheckRun>,
    /// What's waiting to go in: what contradicts a part, and what wouldn't fit.
    pub waiting: Vec<WaitingPart>,
    /// Questions from the person's work wait for this skill: going deeper
    /// in it (`#/teach/<name>`) has one to ask.
    pub teach: bool,
}

/// A part waiting for the person's say on the skills page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WaitingPart {
    /// The candidate kelve keeps it as.
    #[ts(type = "number")]
    pub id: i64,
    pub heading: String,
    /// The part as it would go in, heading and all.
    pub markdown: String,
    /// The heading of the part it goes against: none when it only wouldn't fit.
    pub against: Option<String>,
}

/// Checking a skill's new parts, before it starts: which, on how many past
/// tasks, and roughly how many runs of the agent it takes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CheckOffer {
    /// The parts a check would take now: those not checked yet, as many as
    /// this week's runs allow.
    pub parts: Vec<OfferedPart>,
    /// The past tasks each part is redone on.
    pub tasks: u32,
    /// Runs of the agent it takes: two a part on each task.
    pub runs: u32,
    /// When checks run, as the person set it.
    pub when: ChecksWhen,
    /// Runs of the agent left this week, of the most the person allows.
    pub left: u32,
    /// Parts not checked yet that wait, because checks are off or this
    /// week's runs are used, and why, in a sentence.
    pub waiting: u32,
    pub held: Option<String>,
}

/// A part a check would redo past work with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OfferedPart {
    pub key: String,
    pub heading: String,
}

/// What a check needs of the person before its runs can start: what's
/// wrong ("Claude Code’s command line isn’t signed in on this computer."),
/// and what to do, as a sentence with a command in it to copy: "Run",
/// `claude`, "in a terminal and sign in, then check again." The check
/// waits, not stopped and not counted, and carries on once it's done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CheckNeeds {
    pub what: String,
    pub lead: String,
    pub command: String,
    pub after: String,
}

impl From<crate::skills::runs::Needs> for CheckNeeds {
    fn from(n: crate::skills::runs::Needs) -> Self {
        CheckNeeds {
            what: n.what,
            lead: n.lead,
            command: n.command,
            after: n.after,
        }
    }
}

/// A skill's check, while it runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CheckRun {
    /// The parts being checked.
    pub parts: u32,
    /// Runs of the agent done, of how many, as kelve starts and ends them.
    pub done: u32,
    pub runs: u32,
    pub stage: CheckStage,
    /// What it waits for, from before kelve started runs itself: always
    /// false now.
    pub quiet: bool,
    /// Whether kelve may start the person's agent for check runs, here: they
    /// said yes, and its sandbox runs on this system. Else nothing starts.
    pub agent: bool,
    /// What it waits for the person to do before its runs can start, when
    /// it does: sign their agent's command line in.
    pub needs: Option<CheckNeeds>,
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

/// What saving a skill came to: saved, or what's wrong with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillSaved {
    pub saved: bool,
    /// What's wrong with it, as sentences that say what to change.
    pub problems: Vec<String>,
    /// How the app addresses it now.
    pub id: String,
    /// How many of its parts aren't checked yet.
    pub unchecked: u32,
}

/// What a change to a skill came to, with the file before and after it, to
/// undo it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillChanged {
    /// What happened, in a line: "Removed from Rust."
    pub said: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// A section of a skill, with its parts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillSectionView {
    pub title: String,
    pub kind: Option<SectionKind>,
    pub parts: Vec<SkillPartView>,
}

/// A part of a skill, with what its checks found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillPartView {
    /// Its number, as home's links name it (`?part=12`): none for a part
    /// kelve hasn't read yet.
    #[ts(type = "number | null")]
    pub id: Option<i64>,
    /// Its key: the skill, and its heading normalised.
    pub key: String,
    pub heading: String,
    /// The part as written, heading and all.
    pub markdown: String,
    /// The line its heading is on in the `SKILL.md`, from 1: where its mark
    /// goes in the markdown view.
    pub line: u32,
    pub check: PartCheck,
    /// The person kept it though it makes no difference.
    pub kept: bool,
    /// What the check found, in a line: "Better on 2 of 2 past tasks".
    pub hint: String,
    /// While it's checked: how many past tasks are redone, of how many.
    pub progress: Option<CheckProgress>,
    /// How often the agent followed it in real work, as debriefs said, and
    /// how often it didn't.
    pub held: u32,
    pub missed: u32,
    /// What it did in the person's own work lately, in a line under its
    /// state, whatever its check found: "Followed 3 times this week", or
    /// "Missed last time, in Retry failed downloads".
    pub real: Option<PartReal>,
    /// Where it came from, the latest first.
    pub evidence: Vec<PartEvidence>,
    /// The one question under it, while it's asked: when a check found it
    /// changed nothing, or that it wasn't followed.
    pub ask: Option<PartAskView>,
    /// What its latest check found, in the six verdicts.
    pub verdict: Option<PartVerdict>,
    /// Whether it's sent to the agent: a part that changed nothing in two
    /// checks isn't, and stays in the skill for the person to rewrite or
    /// take out.
    pub sent: bool,
    /// Why it can't be checked as written, when it can't: "It ends
    /// mid-sentence."
    pub uncheckable: Option<String>,
}

/// What a part did in the person's own work lately.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PartReal {
    pub line: String,
    /// The latest work that tested it didn't follow it.
    pub missed: bool,
}

impl PartReal {
    /// The line for a part followed `week` times in the last week and
    /// `held` times in all, with the title of the latest work that missed
    /// it when that's the latest that tested it. None when the work has
    /// never tested it.
    pub fn of(week: u32, held: u32, missed_last: Option<&str>) -> Option<Self> {
        if let Some(title) = missed_last {
            let line = if title.trim().is_empty() {
                "Missed last time".to_string()
            } else {
                format!("Missed last time, in {}", title.trim())
            };
            return Some(Self { line, missed: true });
        }
        let line = match (week, held) {
            (1, _) => "Followed once this week".to_string(),
            (n, _) if n > 1 => format!("Followed {n} times this week"),
            (_, 0) => return None,
            (_, 1) => "Followed once".to_string(),
            (_, n) => format!("Followed {n} times"),
        };
        Some(Self {
            line,
            missed: false,
        })
    }
}

/// How far a check has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CheckProgress {
    pub done: u32,
    pub of: u32,
}

/// What a check of a part found, in the person's words: whether the part
/// changes what their agent does (`core::skills::verdict` decides it, in
/// code). Each has its state colour (`colour`): `holds` for Changes,
/// `finding` for AlreadyDoes and NoClearChange, `not` for NotTakenUp and
/// Worse, and `waiting` for NotEnough.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CheckVerdict {
    /// Clear wins with it, and no losses.
    Changes,
    /// Without the part, the agent does it anyway.
    AlreadyDoes,
    /// With the part, the agent still doesn't do it.
    NotTakenUp,
    /// Enough tasks, and no consistent difference.
    NoClearChange,
    /// Too few relevant tasks so far: the part stays, and is tried again as
    /// work comes.
    NotEnough,
    /// With it, the build or the tests broke, or it cost far more.
    Worse,
}

impl CheckVerdict {
    pub const ALL: [CheckVerdict; 6] = [
        CheckVerdict::Changes,
        CheckVerdict::AlreadyDoes,
        CheckVerdict::NotTakenUp,
        CheckVerdict::NoClearChange,
        CheckVerdict::NotEnough,
        CheckVerdict::Worse,
    ];

    /// What the person reads.
    pub fn words(self) -> &'static str {
        match self {
            CheckVerdict::Changes => "Changes what your agent does",
            CheckVerdict::AlreadyDoes => "Your agent already does this",
            CheckVerdict::NotTakenUp => "Not taken up",
            CheckVerdict::NoClearChange => "No clear change",
            CheckVerdict::NotEnough => "Not enough yet",
            CheckVerdict::Worse => "Makes things worse",
        }
    }

    /// Its state colour, as the tokens in `web/src/styles/app.css` are
    /// named: `holds`, `finding`, `not` or `waiting`.
    pub fn colour(self) -> &'static str {
        match self {
            CheckVerdict::Changes => "holds",
            CheckVerdict::AlreadyDoes | CheckVerdict::NoClearChange => "finding",
            CheckVerdict::NotTakenUp | CheckVerdict::Worse => "not",
            CheckVerdict::NotEnough => "waiting",
        }
    }

    /// As the store keeps it.
    pub fn name(self) -> &'static str {
        match self {
            CheckVerdict::Changes => "changes",
            CheckVerdict::AlreadyDoes => "already_does",
            CheckVerdict::NotTakenUp => "not_taken_up",
            CheckVerdict::NoClearChange => "no_clear_change",
            CheckVerdict::NotEnough => "not_enough",
            CheckVerdict::Worse => "worse",
        }
    }

    pub fn of(name: &str) -> Option<CheckVerdict> {
        CheckVerdict::ALL.into_iter().find(|v| v.name() == name)
    }

    /// The part changed nothing: after two checks like this, it's no
    /// longer sent to the agent.
    pub fn changed_nothing(self) -> bool {
        matches!(
            self,
            CheckVerdict::AlreadyDoes | CheckVerdict::NotTakenUp | CheckVerdict::NoClearChange
        )
    }

    /// The part's state as the rest of kelve keeps it (`parts.state`), and
    /// reads as a `PartCheck`.
    pub fn state(self) -> &'static str {
        match self {
            CheckVerdict::Changes => "works",
            CheckVerdict::AlreadyDoes | CheckVerdict::NoClearChange => "no_difference",
            CheckVerdict::NotTakenUp | CheckVerdict::Worse => "failed",
            CheckVerdict::NotEnough => "unchecked",
        }
    }
}

/// A part's verdict, as its margin on the skills page shows it, and as the
/// one question and home take it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PartVerdict {
    pub verdict: CheckVerdict,
    /// The verdict, in the person's words.
    pub words: String,
    /// What showed it, in a line: "Your agent did it with the part on 4 of
    /// 4 past tasks, and not without it."
    pub line: String,
    /// Whether the part reached the agent in its runs with it, when that
    /// can be told: "It loaded the skill in 3 of 4 runs with it.", or, where
    /// kelve's hook gave it the part, "kelve’s hook gave it the part in
    /// every run with it (4)."
    pub used: Option<String>,
    /// What couldn't be kept apart in the runs, said plainly: "Your Cursor
    /// account's own rules loaded in both runs."
    pub partial: Option<String>,
    /// What it was checked with, said quietly: "Checked with Claude Code on
    /// Sonnet 5.5". None for a verdict from before kelve kept it.
    pub checked_with: Option<String>,
    pub at: Timestamp,
}

/// A skill kelve suggests making, drafted in full.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SuggestedSkill {
    pub id: String,
    pub name: String,
    pub title: String,
    pub description: String,
    pub kind: SkillKind,
    /// Why it's suggested: "A new skill from five of your decisions."
    pub why: String,
    pub markdown: String,
    pub sections: Vec<SkillSectionView>,
    /// A skill the person has whose description is close, to add to
    /// instead.
    pub close_to: Option<SkillItem>,
}

// ---------------------------------------------------------------- debriefs

/// Where a debrief is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DebriefState {
    /// Waiting for the agent, busy with something else.
    Waiting,
    /// The agent is writing it.
    Writing,
    /// Ready to read.
    Ready,
    /// It failed its checks twice: it can be asked for again.
    Failed,
    /// Sent to the agent.
    Sent,
}

/// The person's call on a decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DecisionChoice {
    /// Look into it: research.
    LookInto,
}

/// What a decision's margin says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DecisionStatus {
    YourCall,
    Researching,
    ResearchReady,
}

/// Where a job's answer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AnswerState {
    /// Asked: waiting for the agent, or being written.
    Asked,
    Ready,
    /// It failed its checks twice.
    Failed,
}

/// Another debrief of the same work, to go to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebriefLink {
    pub id: String,
    pub title: String,
}

/// A debrief, as its page shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebriefView {
    pub id: String,
    pub title: String,
    pub state: DebriefState,
    /// The example, to try: nothing in it changes the person's skills.
    pub example: bool,
    /// While it's written: what the agent is doing.
    pub steps: Vec<WritingStep>,
    /// How many files the work changed, and lines added and taken out.
    pub files: u32,
    pub added: u32,
    pub removed: u32,
    /// What it did, and how it works, in markdown.
    pub did: String,
    pub how: String,
    /// How it works, by part, when it says so: each with what it does.
    pub parts: Vec<PartOfChange>,
    /// How it went about the work: where skills come from.
    pub approach: Vec<DecisionView>,
    /// What kelve caught the person correcting or changing, ready to teach.
    pub caught: Vec<CaughtView>,
    /// The skills what's taught can go in.
    pub skills: Vec<SkillTarget>,
    pub suggested: Option<SuggestedItem>,
    /// What it used from the person's skills.
    pub used: Vec<UsedPart>,
    /// What the work rests on.
    pub ideas: Vec<IdeaView>,
    /// Every file, by folder.
    pub folders: Vec<DebriefFolder>,
    /// What happens when it's sent, a line each.
    pub on_send: Vec<SendLine>,
    /// When it failed: what was wrong with it.
    pub problems: Vec<String>,
    /// When it was sent.
    pub sent_at: Option<Timestamp>,
    /// What the agent is getting better at first, and how far along that is.
    pub first_skill: Option<FirstSkillView>,
    /// The person asked what else it chose, so it isn't asked again.
    pub asked_how: bool,
    /// How far the person has gone through it, one thing at a time.
    pub reached: u32,
    /// Once it's sent: each thing taught, as the part of a skill it became,
    /// and how its check is going.
    pub became: Vec<TaughtPart>,
    /// Once they're in a skill: checking the parts it became that aren't
    /// checked yet.
    pub check: Option<DebriefCheck>,
    /// The debrief the person read of this work, when this is what's new
    /// since: "Since you read it".
    pub follows: Option<DebriefLink>,
    /// Once it's sent: the debrief of what's new in the work since, when
    /// there is one.
    pub since: Option<DebriefLink>,
}

/// Something taught in a debrief, as the part of a skill it became.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaughtPart {
    /// The skill, as the app addresses it, and as people read it.
    pub skill: String,
    pub skill_title: String,
    /// The part's key, to check it, and its heading.
    pub key: String,
    pub heading: String,
    /// Whether the agent has put it in the skill yet.
    pub placed: bool,
    pub check: PartCheck,
    /// What the check found, in a line: "Better on 2 of 2 past tasks".
    pub hint: String,
    pub progress: Option<CheckProgress>,
    /// The work, or works, it came from, when that isn't the debrief's own.
    pub from: Option<String>,
}

/// Checking what a debrief taught, from its end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebriefCheck {
    /// The skill, as the app addresses it.
    pub skill: String,
    /// The parts a check would take now.
    pub keys: Vec<String>,
    /// The past tasks each is redone on, and the runs of the agent it takes.
    pub tasks: u32,
    pub runs: u32,
    /// When checks run, as the person set it.
    pub when: ChecksWhen,
    /// Why it can't be checked now, in a sentence, when it can't.
    pub held: Option<String>,
}

/// A step the agent takes as it writes a debrief.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WritingStep {
    pub text: String,
    pub done: bool,
    /// Whether it's the step the agent is on.
    pub now: bool,
}

/// A decision in a debrief.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DecisionView {
    /// Its number in the debrief, from 1.
    pub n: u32,
    pub title: String,
    /// Why, in markdown.
    pub why: String,
    pub from: Origin,
    /// On a large change, the part of it the decision belongs to.
    pub group: Option<String>,
    /// Where it is: "src/fetch.rs, lines 59 to 66".
    pub place: String,
    pub could_have: Vec<String>,
    pub rests_on: Vec<String>,
    pub choice: Option<DecisionChoice>,
    pub status: DecisionStatus,
    /// How they want it, when they chose to change it.
    pub note: String,
    /// The question, when they asked their agent to look into it, and its
    /// answer.
    pub question: String,
    pub research: Option<ResearchView>,
    /// Where it is in the change, each file's lines: what the viewer shows
    /// first, with the code its phrases lead to.
    pub lines: Vec<ItemLines>,
    /// For a choice in how it went about the work: what the person is
    /// teaching their agent from it.
    pub teaching: Option<TeachingView>,
    /// And the question that would make a good rule of it.
    pub ask: Option<String>,
    /// And the ways into a rule under it: a mistake, a default, a step.
    pub hints: Vec<crate::debrief::Hint>,
    /// And the ways the person could take into a rule, the one the agent
    /// took first.
    pub ways: Vec<crate::debrief::Direction>,
    /// And the heading and section the part would have in a skill, as the
    /// agent suggests them.
    pub heading: Option<String>,
    pub section: Option<crate::skills::SectionKind>,
    /// What the person has written about it, in markdown: theirs alone.
    pub notes: String,
    /// Each thing they've asked their agent about it, the oldest first.
    pub questions: Vec<AskedView>,
    /// Its own lines of code, as a print for what explains them.
    pub code: Vec<DebriefLine>,
    /// The file its code is in, and that file's language, for colouring it.
    pub path: Option<String>,
    pub lang: Option<String>,
}

/// Research on a decision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResearchView {
    pub state: AnswerState,
    /// The answer, in markdown, once it's ready.
    pub markdown: Option<String>,
    /// What it suggests, in a sentence.
    pub suggests: Option<String>,
}

/// A question the person asked their agent, in their notebook.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AskedView {
    #[ts(type = "number")]
    pub id: i64,
    pub question: String,
    pub state: AnswerState,
    /// The answer, in markdown, once it's ready.
    pub markdown: Option<String>,
    /// What it suggests, in a sentence.
    pub suggests: Option<String>,
    /// Its answer is in the person's page already, as their text: what
    /// they deleted stays deleted.
    pub placed: bool,
}

/// The skill something goes into.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillTarget {
    pub name: String,
    pub title: String,
    /// Whether it's a new skill kelve suggests.
    pub new: bool,
}

/// One line of a decision's code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebriefLine {
    pub kind: DebriefLineKind,
    /// Its number in the file as it is now, or as it was for a line taken
    /// out; none for a fold.
    pub n: Option<u32>,
    pub text: String,
    /// For a fold: how many lines it hides.
    pub folded: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DebriefLineKind {
    Added,
    Removed,
    /// What the person changed after the agent handed over.
    Yours,
    Context,
    /// Lines left out, as before.
    Fold,
}

/// A part the debrief adds to a skill.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CaughtView {
    /// The candidate kelve keeps it as.
    #[ts(type = "number")]
    pub id: i64,
    /// `message`, for what they said while the agent worked; `edit`, for what
    /// they changed after it handed over.
    pub kind: String,
    /// The rule it would make, in a few words.
    pub heading: String,
    /// What shows it.
    pub said: String,
    /// The file it's about, when kelve knows.
    pub path: Option<String>,
    /// The person left it, for now.
    pub left: bool,
    /// The earlier piece of work it came from, by its title, when it isn't
    /// this one: what they didn't answer comes back to the next debrief.
    /// Empty when that work has no title.
    pub from: Option<String>,
    /// What they're teaching from it: empty until they write, with what the
    /// agent would do as a draft to start from.
    pub teaching: TeachingView,
}

/// What the person is teaching their agent from one place in a debrief.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TeachingView {
    /// What it's on, to say so when it changes.
    pub key: String,
    /// Their words, in markdown: all they've written so far.
    pub words: String,
    /// They've said to teach it, when the debrief goes.
    pub taught: bool,
    /// The skill it goes in.
    pub skill: SkillTarget,
    /// What the agent would do, in its words, as a draft to start from:
    /// shown as the agent's, never as the person's words, and taught only
    /// once they've made it their own.
    pub draft: String,
}

/// A part of a change, as How it works names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PartOfChange {
    pub title: String,
    /// What it does, in markdown.
    pub how: String,
}

/// A file's lines an item in a debrief is about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ItemLines {
    pub path: String,
    /// Each run of lines, from and to: none for the file as a whole.
    pub ranges: Vec<crate::debrief::Range>,
}

/// A part of the person's skills the work used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsedPart {
    pub skill: SkillTarget,
    pub heading: String,
    pub followed: Followed,
    /// What shows it, in markdown.
    pub how: String,
    /// Whether a check found it changes what the agent does.
    pub works: bool,
    /// Where it wasn't followed: what the person is teaching from it.
    pub teaching: Option<TeachingView>,
}

/// An idea the work rests on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IdeaView {
    pub name: String,
    /// What it is, in a line.
    pub what: String,
    /// Whether it's new to the person, by `marks.md`.
    pub new_to_you: bool,
    /// Its explanation, once asked for.
    pub explanation: Option<ExplanationView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExplanationView {
    pub state: AnswerState,
    pub markdown: Option<String>,
}

/// A folder of the work's files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebriefFolder {
    /// Its path, or "the top folder".
    pub name: String,
    /// How many files it has in the change.
    pub count: u32,
    /// Whether it starts open: past about 20 files, folders start closed.
    pub open: bool,
    pub files: Vec<DebriefFile>,
}

/// A file of the work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebriefFile {
    pub path: String,
    pub added: u32,
    pub removed: u32,
    /// Whether the person changed it after the agent handed over.
    pub yours: bool,
    /// The decisions in it, by number.
    pub decisions: Vec<u32>,
    /// Whether kelve reads it as text, and shows it.
    pub shown: bool,
}

/// A line of what happens when a debrief is sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SendLine {
    pub kind: SendKind,
    pub text: String,
    /// What it leads to, when it leads somewhere.
    pub action: Option<String>,
    pub to: Option<String>,
}

/// What a line of what happens when a debrief is sent is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SendKind {
    /// Research still running.
    Research,
    /// Into a skill the person has.
    Skill,
    /// A new skill.
    NewSkill,
    /// Decisions left open, or nothing to do.
    Open,
}

/// A debrief's change, file by file: the change view's list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebriefChangeView {
    pub id: String,
    pub title: String,
    pub files: u32,
    pub added: u32,
    pub removed: u32,
    pub folders: Vec<DebriefFolder>,
}

/// One file of a debrief's change, whole, with each decision beside its
/// lines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebriefDiffView {
    pub path: String,
    /// Its language, for colouring it.
    pub lang: Option<String>,
    /// `new`, `changed`, `deleted` or `your edit`, or `unchanged` for a file
    /// the work didn't change, from the repository as it was handed over.
    pub kind: String,
    /// Whether kelve shows it: not when it's a secret, a lockfile or not text.
    pub shown: bool,
    /// Its lines, the ones taken out where they were. A fold stands for
    /// lines kelve didn't keep.
    pub lines: Vec<DebriefLine>,
    /// The decisions in it, each beside its first line.
    pub notes: Vec<DiffNote>,
}

/// What finding a file or a name beside a debrief found, best first: this
/// change's files, then the names defined in it and the repository, then the
/// repository's other files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CodeFound {
    pub found: Vec<CodeHit>,
    /// Whether the rest of the repository was searched, not only the change.
    pub whole: bool,
}

/// A file or a name, found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CodeHit {
    pub path: String,
    /// The name, for a name defined there; none for a file.
    pub name: Option<String>,
    /// What the name is: `function`, `type`, `constant`, `variable` or `module`.
    pub kind: Option<String>,
    /// The line it's defined on, from 1.
    pub line: Option<u32>,
    /// Whether the file is in the change, and what changed in it.
    pub changed: bool,
    pub added: u32,
    pub removed: u32,
    /// Where the letters matched, by character, in the name or else the path.
    pub hits: Vec<u32>,
}

/// The places a name is, as a list to step through: where it's defined,
/// then where it's used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CodePlaces {
    pub name: String,
    pub places: Vec<CodePlace>,
    /// How many places there are in all, listed or not, and in how many files.
    pub total: u32,
    pub files: u32,
    /// Whether the rest of the repository was searched, not only the change.
    pub whole: bool,
}

/// A line a name is in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CodePlace {
    pub path: String,
    pub line: u32,
    /// The line, as it reads.
    pub text: String,
    /// Its file's language, for colouring it.
    pub lang: Option<String>,
    /// Its file, as the change view says it: `new`, `changed`, `deleted`,
    /// `your edit`, or `unchanged` for one the work didn't change.
    pub kind: String,
    /// What it defines here, when it's where the name is defined.
    pub defines: Option<String>,
    /// Where the name is in the line, by character.
    pub at: Vec<u32>,
}

/// A decision, in the change view's margin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiffNote {
    /// The line it's beside, as a place in the file's lines, from 1.
    pub at: u32,
    pub n: u32,
    pub title: String,
    pub status: DecisionStatus,
    /// A choice in how it went about the work, not a decision to accept.
    pub approach: bool,
}

// ---------------------------------------------------------------- home

/// Which of home's states it's in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HomeState {
    /// Things for the person, or nothing.
    Normal,
    /// The agent is at work.
    Working,
    /// Nothing yet: a new person.
    Empty,
    /// Something needs fixing.
    Attention,
}

/// Home (board LoopHome): the agent, with the jobs session's one line under
/// its name (read from `/api/jobs-session`), the one skill closest to a
/// verified score as a track and the rest in a line, the top line, which
/// only tells and opens, and what happened. Nothing is edited or done here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HomeView {
    pub state: HomeState,
    /// The agent's name: the one given, or "Sam's agent".
    pub name: String,
    /// How it moves.
    pub moving: Move,
    /// The top line, when there's anything to tell: the first of what could
    /// be, in the order `home` keeps. ↵ opens where it's done.
    pub next: Option<HomeNext>,
    /// The skills closest to a verified score, or worked on last: up to
    /// three, each with its track.
    pub tracks: Vec<SkillTrack>,
    /// Where each of `tracks` opens, in their order: the skill's questions,
    /// `teach/rust`, when one waits or the skill isn't written yet; else
    /// the skill, `skills/rust`.
    pub track_to: Vec<String>,
    /// The person's other skills, by name, for one quiet line that opens
    /// Your agent: "Also SQL, Python".
    pub also: Vec<String>,
    pub days: Vec<HomeDay>,
    /// Someone new, before their first answer: where their first run is.
    pub first_run: Option<FirstRunView>,
}

/// What home's top line tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HomeAskKind {
    /// What the person taught goes against a part, or new parts wait for a
    /// yes to check them: on the skills page.
    Check,
    /// kelve's hook is gone from an agent's settings.
    Hook,
    /// kelve's own jobs wait for its model: a key, or the day's limit.
    Model,
    /// The agent stopped before it finished.
    Stalled,
    /// A skill has questions to teach from: "Teach Rust", opening go deeper.
    Teach,
    /// A part changes what the agent does: it did it with the part, and
    /// not without.
    Held,
    /// A part changed nothing: the agent already does it.
    Flat,
    /// Enough parts hold for a verified score.
    Ready,
    /// A verified score.
    Score,
    /// Someone new: their first question, or what kelve needs for one.
    FirstRun,
}

/// Home's top line (board LoopHome): what happened or what's there, in a
/// heading and a sentence, and what ↵ opens. It tells and opens; it never
/// does anything itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HomeNext {
    /// What it is: opening it marks it seen, and a new one has a new id.
    pub id: String,
    pub kind: HomeAskKind,
    /// "Changes what your agent does": a verdict in its own words.
    pub title: String,
    /// One sentence: "With it, your agent walked folders with walkdir…".
    pub sub: String,
    /// What ↵ does, in words: "Open the part in Rust". None when there's
    /// nothing to open.
    pub go: Option<String>,
    /// Where ↵ goes.
    pub to: Option<String>,
    /// For a check's result: a square for each past task redone, better
    /// with the part or not.
    pub squares: Vec<ScoreSquare>,
}

/// Someone's first run (board LoopFirstRun), until they've answered their
/// first question: the work kelve chose for it, and the skill it goes into;
/// or, when none of their recent work is in a language with a verified
/// benchmark, what it is in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FirstRunView {
    /// The first question's debrief, once it's started.
    #[ts(type = "number | null")]
    pub debrief: Option<i64>,
    /// The first skill, as people read it: "Rust".
    pub skill: Option<String>,
    /// The work it's on, said: "Your latest commit," **"skills: list…"**,
    /// ", 12 minutes ago."
    pub work: Option<FirstWork>,
    /// None of their recent work fits: the screen that says so. Its first
    /// line: "Hand over some Rust, Python or TypeScript".
    pub none: Option<FirstNone>,
    /// Whether the first question has been answered, or let go: the first
    /// run is over, and home stops offering it.
    pub answered: bool,
}

/// The work a first question is on, as the line above it says it, around
/// its title in bold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FirstWork {
    /// "Your latest commit," or "From your latest Rust work,".
    pub lead: String,
    pub title: String,
    /// ", 12 minutes ago." or " in kelve, yesterday. Your latest commit, in
    /// Nix, isn't one kelve can score."
    pub tail: String,
}

/// None of the person's recent work is in a language with a verified
/// benchmark: kelve says so, and starts nothing it can't score.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FirstNone {
    /// "Hand over some Rust, Python or TypeScript".
    pub title: String,
    /// What it means and what to do, a paragraph each.
    pub lines: Vec<String>,
    /// The last, quieter: that any work can teach later.
    pub later: String,
}

/// A day on home's timeline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HomeDay {
    /// "Today", "Yesterday", or the date.
    pub label: String,
    pub items: Vec<TimelineItem>,
}

/// What a line on the timeline is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TimelineKind {
    Debrief,
    Check,
    /// A skill was added to, or started.
    Skill,
    /// A verified score.
    Score,
    /// The agent drew a part or a character.
    Part,
    /// A piece of work done, debriefed.
    Done,
    /// A small change, with no debrief.
    Small,
    /// A debrief the agent couldn't write.
    Failed,
    /// A piece of work in which parts the person taught held.
    Held,
    /// The agent added to a skill's pile: choices, or what the person corrected.
    Pile,
}

/// What a line on the timeline can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TimelineAct {
    Undo,
    Open,
    TryItOn,
    SeeIt,
}

/// A line on home's timeline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TimelineItem {
    pub id: String,
    pub kind: TimelineKind,
    pub title: String,
    pub at: Timestamp,
    pub act: Option<TimelineAct>,
    /// Where it leads.
    pub to: Option<String>,
    /// For a score: a square for each task.
    pub squares: Vec<ScoreSquare>,
    /// What it gave each skill to teach, in a few words: "2 for Rust".
    pub note: Option<String>,
    /// For a part added to a skill: the edit that undoes it.
    #[ts(type = "number | null")]
    pub edit: Option<i64>,
}

/// How the person's agent did on one task, against a standard one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ScoreSquare {
    Better,
    Same,
    Worse,
}

// ---------------------------------------------------------------- your agent

/// The person's agent as a character.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CharacterView {
    /// Its name: the one given, or "Sam's agent".
    pub name: String,
    /// Whether the person gave it that name.
    pub named: bool,
    pub look: Look,
    /// It drawn, as an SVG whose layers the app's CSS moves.
    pub svg: String,
    /// The parts and characters the agent drew for the person.
    pub made: Vec<MadeView>,
}

/// A part or a character the agent drew.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MadeView {
    /// What it's known by, in a look.
    pub key: String,
    pub name: String,
    /// The slot a part goes in; none for a whole character.
    pub slot: Option<Slot>,
    /// It drawn on its own, as an SVG.
    pub svg: String,
    pub at: Timestamp,
    /// What it is, so the app can try it on: a part, or a whole character.
    pub part: Option<Part>,
    pub character: Option<Character>,
}

/// A change to the person's agent: only what's given changes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CharacterIn {
    /// Its name; empty for the one it has until it's given one.
    #[ts(optional)]
    pub name: Option<String>,
    #[ts(optional)]
    pub look: Option<Look>,
}

/// Asking the person's agent to draw a part or a character.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DrawIn {
    /// What to draw, in the person's words: "a party hat".
    pub asked: String,
    /// Something the agent drew that this may be a change to, by its key:
    /// what the person just put on.
    #[serde(default)]
    #[ts(optional)]
    pub about: Option<String>,
}

/// Where a drawing the person asked for is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DrawingState {
    /// Waiting for the agent to take it.
    Waiting,
    /// The agent is drawing it.
    Drawing,
    /// Drawn, checked and kept: it's in what the agent made.
    Done,
    /// Nothing the agent drew fitted, twice.
    Failed,
}

/// A drawing the person asked their agent for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DrawingView {
    pub id: String,
    pub asked: String,
    pub state: DrawingState,
    /// What it made, by key, once it's done: up to three to choose from.
    pub made: Vec<String>,
    /// What the agent drew before that it was about, by key, if anything.
    pub about: Option<String>,
    /// Why it failed, in the agent's last try, as the agent was told.
    pub why: Option<String>,
    /// Why it failed, for the person, when it came out too big: "it came
    /// out 7 rows tall, and a hat has 4 on kelve’s grid".
    pub too_big: Option<String>,
    pub at: Timestamp,
}

/// When kelve runs skill checks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChecksWhen {
    /// What settings kept before checks ran unasked said for the default:
    /// read as `WhenFree` (`ChecksWhen::now`). Checks never wait for a yes.
    Ask,
    /// When the person's agent has nothing else to do: new and changed parts
    /// are checked without asking, within the week's runs (docs/skills.md).
    #[default]
    WhenFree,
    /// Never: parts stay not checked.
    Never,
}

impl ChecksWhen {
    /// As it stands now: checks run unasked unless they're off, whatever
    /// settings kept from before said.
    pub fn now(self) -> ChecksWhen {
        match self {
            ChecksWhen::Never => ChecksWhen::Never,
            _ => ChecksWhen::WhenFree,
        }
    }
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

/// Settings for the person's agent, and for skill checks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentSettings {
    pub connected: Vec<ConnectedAgent>,
    /// How often a debrief comes.
    pub debriefs: DebriefsWhen,
    /// Whether the person's skills go in each agent's own skills folder too.
    pub skills_folder: bool,
    pub checks: ChecksWhen,
    /// How many check runs a week, at most.
    pub checks_a_week: u32,
    /// How many ran this week so far.
    pub checks_this_week: u32,
    /// Whether kelve keeps a token from `claude setup-token`, sealed, for
    /// checks that run apart from the person's own set-up, in a temporary
    /// home, which it uses for nothing else.
    pub check_token: bool,
    /// The agent kelve starts for skill check runs, each inside its own
    /// sandbox, as people name it ("Claude Code"): the person said yes at
    /// setup, or turned it on here. None when they haven't, or turned it
    /// off: then checks don't run.
    pub check_runs: Option<String>,
    /// Why kelve can't start that agent's runs where it runs, when it
    /// can't: its sandbox doesn't run on this system.
    pub check_runs_cant: Option<String>,
    /// What checks wait for the person to do before their runs can start,
    /// when they do: sign that agent's command line in.
    pub check_needs: Option<CheckNeeds>,
    /// The model check runs use, of `check_models`, by its value.
    pub check_model: String,
    /// The models to check with, for the agent kelve starts: its own that
    /// kelve knows, the one checks use unless the person chooses first, and
    /// last the model the agent uses itself. Empty with no agent to start.
    pub check_models: Vec<CheckModel>,
}

/// A model to check with, as the setting offers it: its value, a model's
/// ID or `own` for the model the agent uses, and as people name it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CheckModel {
    pub value: String,
    pub label: String,
}

/// A change to those settings: only what's given changes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct AgentSettingsIn {
    #[ts(optional)]
    pub debriefs: Option<DebriefsWhen>,
    #[ts(optional)]
    pub skills_folder: Option<bool>,
    #[ts(optional)]
    pub checks: Option<ChecksWhen>,
    #[ts(optional)]
    pub checks_a_week: Option<u32>,
    /// A token from `claude setup-token` for check runs, kept sealed; empty
    /// forgets the one kept.
    #[ts(optional)]
    pub check_token: Option<String>,
    /// Let kelve start the person's agent for skill check runs, or stop it.
    #[ts(optional)]
    pub check_runs: Option<bool>,
    /// The model check runs use, by its value in `check_models`.
    #[ts(optional)]
    pub check_model: Option<String>,
    /// Take kelve's hook out of this agent's settings, by kelve's name for it.
    #[ts(optional)]
    pub disconnect: Option<String>,
}

/// A skill's way to a verified score, as home and Your agent draw it: its
/// parts that hold, out of the three a score takes. One view, so both say
/// the same. Only a skill for a kind of work kelve.ai has verified tasks
/// for has a track; any other shows what holds, and no track.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillTrack {
    /// The skill, by name: `rust`.
    pub skill: String,
    /// As people read it: "Rust".
    pub title: String,
    /// The kind of work its verified tasks are in, `rust`, when kelve.ai
    /// has tasks for it: then it has a track.
    pub work: Option<String>,
    /// Its parts that hold: checked to change what the agent does, or
    /// followed in the person's own work. For a track, every part that held
    /// on its kind of work, whichever skill it's in: what a verified run
    /// takes.
    pub holds: u32,
    /// How many hold for a verified score: 3.
    pub needs: u32,
    /// Whether enough hold for a verified score, and there are tasks for one.
    pub ready: bool,
    /// Whether it has a verified score already.
    pub scored: bool,
    /// Its latest verified score, as a gain, "+18%": home says it in place
    /// of the line, as Your agent has a row for each score.
    pub score: Option<String>,
    /// What it says beside the track: "1 part holds on Sonnet 5.5. 2 more
    /// for a verified score."
    pub line: String,
    /// The model those parts hold on, by its ID: a part holds on the model
    /// it was checked with, and a verified score is offered on that one.
    /// None for the model the person's agent uses itself, where parts held
    /// in their own work or kelve kept no model, and with nothing holding.
    pub model: Option<String>,
    /// That model as people name it: "Sonnet 5.5".
    pub model_name: Option<String>,
}

/// What holds of a kind of work on one model, for the step before a
/// verified run: how many of its parts hold there, and the parts still to
/// check on that model, with one action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HoldsOn {
    /// The kind of work: `rust`.
    pub work: String,
    /// Its own skill, by name, where its parts are checked: none before
    /// there is one.
    pub skill: Option<String>,
    /// The model, by its ID, and as people name it.
    pub model: String,
    pub model_name: String,
    /// The parts that hold on it, of the three a verified score takes.
    pub holds: u32,
    pub needs: u32,
    /// Whether enough hold there for a verified score, and there are tasks
    /// for one.
    pub ready: bool,
    /// The skill's parts that don't hold on this model yet, held on another
    /// or not checked: what "Check" on this model would take, by key.
    pub to_check: Vec<OfferedPart>,
}

/// A kind of work kelve can score: one with a verified benchmark.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScoredArea {
    /// The kind of work, by name: `rust`.
    pub work: String,
    /// As people read it: "Rust".
    pub label: String,
    /// Whether the person has a skill for it, so it has a track.
    pub yours: bool,
    /// Whether its tasks are still coming: kelve.ai has no bank for it
    /// yet, so no skill is started for it from here.
    pub coming: bool,
}

/// Starting a skill for a kind of work kelve can score.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StartAreaIn {
    /// The kind of work, by name: `rust`.
    pub work: String,
}

/// Your agent: its character, what it knows, and how it scores.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct YourAgentView {
    pub character: CharacterView,
    /// Each of the person's own skills on its way to a verified score: those
    /// with a track first, the closest to a score first.
    pub tracks: Vec<SkillTrack>,
    /// What kelve can score: every kind of work with a verified benchmark,
    /// in the order kelve lists them.
    pub areas: Vec<ScoredArea>,
    /// The person's first name, as their git config has it: the address
    /// their agent's page is offered at, `kelve.ai/@nathan`.
    pub person: Option<String>,
    /// A row for each skill: a square for each part, by what its check found.
    pub knows: Vec<KnowsRow>,
    /// What it's getting better at first, and how far along that is.
    pub first_skill: Option<FirstSkillView>,
    /// What it followed of what the person taught, this week: what home's
    /// line leads to. The latest first.
    pub followed: Vec<FollowedPart>,
}

/// A part the agent followed in the person's work this week.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FollowedPart {
    /// The skill it's in, by name: `rust`.
    pub skill: String,
    pub heading: String,
    /// The work it was followed in, the latest first: "Retry failed downloads".
    pub works: Vec<String>,
}

impl FollowedPart {
    /// Each time a part was followed, latest first, as (skill, heading,
    /// work), gathered into one row a part, each work once.
    pub fn gather(times: Vec<(String, String, String)>) -> Vec<Self> {
        let mut out: Vec<Self> = Vec::new();
        for (skill, heading, work) in times {
            match out
                .iter_mut()
                .find(|f| f.skill == skill && f.heading == heading)
            {
                Some(f) if f.works.contains(&work) => {}
                Some(f) => f.works.push(work),
                None => out.push(Self {
                    skill,
                    heading,
                    works: vec![work],
                }),
            }
        }
        out
    }
}

/// How far along the way to proving a first skill is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PathStage {
    /// Nothing taught yet.
    Teach,
    /// Taught, and not enough changes what the agent does yet.
    Check,
    /// Enough does, and kelve.ai has tasks for it.
    Score,
    /// Enough does, and there are no tasks for it: the checks are the proof.
    Proven,
    /// A verified run found no clear difference.
    NoClear,
    /// A verified run found it better.
    Scored,
}

/// What the agent is getting better at first, and how far along that is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FirstSkillView {
    /// The kind of work, as a skill's name: `rust`.
    pub work: String,
    /// As people read it: "Rust".
    pub label: String,
    /// The skill it's kept in, once there is one.
    pub skill: Option<String>,
    /// What's been taught in it, what changes what the agent does, and
    /// what's being checked.
    pub taught: u32,
    pub works: u32,
    /// Of those that work, how many held in the person's own work rather
    /// than on past tasks.
    pub held: u32,
    pub checking: u32,
    pub stage: PathStage,
    /// How many of the three steps are done.
    pub done: u32,
    /// Whether kelve.ai has tasks for it.
    pub has_tasks: bool,
    /// The latest verified run: tasks better, of how many, and the run.
    pub better: u32,
    pub tasks: u32,
    pub run: Option<String>,
}

/// A skill, in what the agent knows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowsRow {
    pub name: String,
    pub title: String,
    pub kind: SkillKind,
    pub parts: Vec<PartCheck>,
}

#[cfg(test)]
mod tests {
    use super::{FollowedPart, PartReal};

    #[test]
    fn what_it_followed_is_one_row_a_part() {
        let t = |s: &str, h: &str, w: &str| (s.to_string(), h.to_string(), w.to_string());
        let rows = FollowedPart::gather(vec![
            t("rust", "Errors are one enum", "Show progress"),
            t("words", "Say what happened", "Read the timeout"),
            t("rust", "Errors are one enum", "Read the timeout"),
            t("rust", "Errors are one enum", "Read the timeout"),
        ]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].works, vec!["Show progress", "Read the timeout"]);
        assert_eq!(rows[1].skill, "words");
    }

    #[test]
    fn a_part_says_what_it_did_in_real_work() {
        let line =
            |week, held, missed| PartReal::of(week, held, missed).map(|r| (r.line, r.missed));
        assert_eq!(line(0, 0, None), None);
        assert_eq!(
            line(3, 5, None),
            Some(("Followed 3 times this week".into(), false))
        );
        assert_eq!(
            line(1, 4, None),
            Some(("Followed once this week".into(), false))
        );
        assert_eq!(line(0, 1, None), Some(("Followed once".into(), false)));
        assert_eq!(line(0, 2, None), Some(("Followed 2 times".into(), false)));
        assert_eq!(
            line(2, 2, Some("Retry failed downloads")),
            Some(("Missed last time, in Retry failed downloads".into(), true))
        );
        assert_eq!(
            line(0, 0, Some(" ")),
            Some(("Missed last time".into(), true))
        );
    }
}

// ---------------------------------------------------------------- teaching a skill

/// A skill with questions waiting in its pile, on home: the one to go
/// deeper in next first. Never counted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TeachWaiting {
    pub skill: SkillTarget,
    /// The first one's question.
    pub first: String,
}

// ---------------------------------------------------------------- the one-question loop

/// Where a question comes from, as the line above it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum QuestionFrom {
    /// What the person corrected while the agent worked, or changed after.
    Corrected,
    /// A choice the agent made.
    Choice,
}

/// The one question kelve asks: at the hand-over, and going deeper into a
/// skill's pile. The question is kelve's, never saved; the draft is the
/// agent's, faint until the person takes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuestionView {
    /// The debrief it's in, and its key there.
    #[ts(type = "number")]
    pub debrief: i64,
    pub key: String,
    /// The skill whose pile it's in, which its answer becomes a part of.
    pub skill: SkillTarget,
    /// The skill's file: `rust/SKILL.md`.
    pub file: String,
    pub from: QuestionFrom,
    /// The work it came from, by title; its project, by its folder's name;
    /// and when it was handed over.
    pub work: String,
    pub project: String,
    pub at: Timestamp,
    /// How many pieces of work the same question came up in.
    pub recurs: u32,
    /// What the agent did, and what the person corrected, in the agent's
    /// own words, its phrases leading to the lines: markdown.
    pub context: String,
    pub question: String,
    pub draft: String,
    /// The heading its part would have, as the agent drafted it, and where
    /// in the skill it goes.
    pub heading: String,
    pub section: crate::skills::SectionKind,
    /// On the first run, before its first answer: its skill has a verified
    /// benchmark, so answering it makes that the agent's first skill, as the
    /// page says under it.
    pub first_skill: bool,
}

/// The question page: at the hand-over, the work's own question; going
/// deeper, a skill's best.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuestionPage {
    /// At the hand-over: the work, by title, and when it was handed over.
    pub work: Option<String>,
    pub at: Option<Timestamp>,
    /// The agent is still writing its question.
    pub writing: bool,
    /// The agent stopped before it wrote its question: it can be asked for
    /// again.
    pub stopped: bool,
    /// The question, or none: nothing worth asking, or nothing left.
    pub question: Option<QuestionView>,
    /// Going deeper: the pile's skill, as people read it, so a pile with
    /// nothing to ask says which.
    pub pile: Option<String>,
}

/// An answer, as the part of a skill it became, and how its check stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AnsweredView {
    pub skill: SkillTarget,
    pub file: String,
    /// The part's key, to follow its check, and its heading and body.
    pub key: String,
    pub heading: String,
    pub body: String,
    pub check: PartCheck,
    /// What its check found, in a line: "Better on 3 of 4 past tasks".
    pub hint: String,
    /// While it's checked: how many past tasks are redone, of how many.
    pub progress: Option<CheckProgress>,
    /// Why it isn't being checked, in a sentence, when it can't be.
    pub held: Option<String>,
    /// The one question under it, while it's asked.
    pub ask: Option<PartAskView>,
    /// What its latest check found at its text now, in the six verdicts, as
    /// the skills page's margin shows it.
    pub verdict: Option<PartVerdict>,
    /// Its skill's check, while it waits or runs: how far, and whether the
    /// agent went quiet.
    pub run: Option<CheckRun>,
}

/// A `?` line in an answer (boards LoopHandOver and PartHintsAsk): a
/// question for the person's agent as they answer, and what it found, which
/// lands faint under the line, for them to take with Tab, write over, or let
/// go with Esc.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResearchAskView {
    #[ts(type = "number")]
    pub id: i64,
    /// The question, as its line asks it.
    pub question: String,
    /// What the agent found, in markdown, without its heading, once it's
    /// back.
    pub found: Option<String>,
    /// While it isn't: the agent is looking into it now, as it took the job
    /// or a jobs session is doing kelve's jobs; else it waits for one.
    pub looking: bool,
    /// It couldn't: its answer failed kelve's checks twice.
    pub failed: bool,
}

/// One question under a part (board PartHintsAsk): kelve's, never saved,
/// and the agent's draft of its answer, which becomes the part's next
/// paragraph once the person takes it or writes their own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PartAskView {
    #[ts(type = "number")]
    pub id: i64,
    pub question: String,
    /// The agent's draft, once it's there.
    pub draft: Option<String>,
    /// While there's no draft: an agent is drafting it now; else it waits
    /// for one.
    pub drafting: bool,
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
