//! kelve's hosted service, version 2 (docs/skills.md, "The hosted service
//! and pages"): a person's account, their page's address, their agent's
//! character, verified runs of their agent against a standard one, and the
//! scores those runs give, each with its own link, which they choose to
//! share or keep private.
//!
//! Nothing of the person's work goes here. A verified run takes their
//! skills, with secrets and paths stripped by kelve first, for that run
//! only; the service deletes them as the run ends. A score's page shows
//! what the score says, and a person's page, once they publish it, their
//! agent's character, its name and the scores they shared: never skills or
//! work.
//!
//! The shapes keep to version 1's habits: the version in every URL, RFC
//! 9457 problem details for errors, sentences people can read in every
//! refusal, and the account's key as a bearer token.

pub mod character;
pub mod client;
pub mod handle;
#[cfg(feature = "openapi")]
pub mod openapi;
pub mod sample;
#[cfg(feature = "stand-in")]
pub mod stand_in;
pub mod tar;

use kelve_core::time::Timestamp;
use serde::{Deserialize, Serialize};

pub use character::{Character, Palette};

/// The version of the API this speaks, in every URL.
pub const API: &str = "v2";

/// The person's account on the hosted service.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// Their page's address, `@{handle}`, once they've chosen one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    /// Their page's address in full, once they've chosen one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// What their agent is called on their page: "Sam’s agent".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Whether their page is public. Nothing is, until they publish.
    pub public: bool,
    /// Whether they've given their agent a character. Without one, the
    /// page shows kelve's robot.
    pub character: bool,
    /// The verified runs they may start today.
    pub runs: Allowance,
}

/// How many verified runs an account may start in a day, and how many are
/// left.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Allowance {
    pub left: u32,
    pub a_day: u32,
    /// When more come: midnight UTC.
    pub more: Timestamp,
}

/// What a person's kelve sends to sign in, once the service has sent their
/// browser back to it, as version 1 does: [`crate::SignInCode`].
pub use crate::SignInCode;

/// What it gets for the code: a key of its own, and the page's address, if
/// the account has chosen one.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedIn {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
}

impl std::fmt::Debug for SignedIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignedIn")
            .field("handle", &self.handle)
            .finish_non_exhaustive()
    }
}

/// What deleting an account took with it.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deleted {
    /// Whether it had a page, which is gone.
    pub page: bool,
    pub scores: u32,
}

/// A page's address to check, or to choose, as typed: in a body, never a
/// path, so a secret pasted by mistake reaches no log.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandleAsk {
    pub handle: String,
}

/// Whether an address can be had.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandleCheck {
    /// The address as it would be kept: trimmed, in lower case.
    pub handle: String,
    pub available: bool,
    /// What to change, when it can't be had, in a sentence: "Someone has
    /// that one."
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Others like it that can be had, when someone has this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub instead: Vec<String>,
}

/// What the person changes about their page: its agent's name, and whether
/// it's public.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageSettings {
    /// None for "{Handle}’s agent".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub public: bool,
}

/// The longest an agent's name may be, in characters.
pub const MOST_NAME: usize = 40;

/// A kind of work tasks are set in: `rust`.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindOffer {
    pub kind: String,
    /// As people read it: "Rust".
    pub name: String,
    /// What the tasks are like: "Command-line tools, libraries, and fixing
    /// bugs in code that already exists."
    pub about: String,
    /// How many tasks a run does.
    pub tasks: u32,
    /// How they're scored, in a sentence.
    pub scored: String,
    /// The version of the task bank runs use now.
    pub bank: String,
    /// Retired tasks, shown in full as examples of what the live ones are
    /// like. The live tasks are never shown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<ExampleTask>,
}

/// A retired task, in full: the request, the starting folder, and how it
/// was checked.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExampleTask {
    /// Its short name: `greet-name`.
    pub name: String,
    /// `cli`, `library` or `fix`.
    pub area: String,
    /// The request the agent got.
    pub instruction: String,
    /// Its hidden checks: `test`, `static` or `judge`, and what each looks
    /// for.
    pub checks: Vec<ExampleCheck>,
    /// The starting folder's files, and its hidden tests under `tests/`.
    pub files: Vec<ExampleFile>,
}

#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExampleCheck {
    pub kind: String,
    pub about: String,
}

#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExampleFile {
    pub path: String,
    pub text: String,
}

/// An agent that can be run, and the models it can run on.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentOffer {
    /// `claude-code`.
    pub agent: String,
    /// "Claude Code".
    pub name: String,
    pub models: Vec<ModelOffer>,
    /// What a person may pay for its runs with: an API key always, and a
    /// Claude Code subscription only for Claude Code, and only where the
    /// service is run for that person alone.
    #[serde(default = "api_key_only")]
    pub credentials: Vec<Credential>,
}

/// What a person pays for a run with, for the model's provider.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Credential {
    /// An API key from the provider's console: `sk-ant-api…`. The run is
    /// paid for in dollars.
    #[default]
    ApiKey,
    /// A Claude Code subscription's token, from `claude setup-token`:
    /// `sk-ant-oat…`. The run uses the plan's allowance, in tokens.
    Subscription,
}

impl Credential {
    /// Why a key can't be this kind of credential, by its look alone: a
    /// subscription's token sent as an API key, or the other way round.
    pub fn mismatch(self, key: &str) -> Option<&'static str> {
        let key = key.trim();
        match self {
            Credential::ApiKey if key.starts_with("sk-ant-oat") => Some(
                "That’s a Claude Code subscription’s token, not an API key. Choose your subscription to pay with it, or use an API key.",
            ),
            Credential::Subscription if key.starts_with("sk-ant-api") => Some(
                "That’s an API key, not a Claude Code subscription’s token. Choose an API key to pay with it, or make a token with claude setup-token.",
            ),
            _ => None,
        }
    }
}

/// The app shows a credential as kelve's own view of it (`core::hosted`).
impl From<kelve_core::hosted::CredentialKind> for Credential {
    fn from(kind: kelve_core::hosted::CredentialKind) -> Credential {
        match kind {
            kelve_core::hosted::CredentialKind::ApiKey => Credential::ApiKey,
            kelve_core::hosted::CredentialKind::Subscription => Credential::Subscription,
        }
    }
}

impl From<Credential> for kelve_core::hosted::CredentialKind {
    fn from(c: Credential) -> kelve_core::hosted::CredentialKind {
        match c {
            Credential::ApiKey => kelve_core::hosted::CredentialKind::ApiKey,
            Credential::Subscription => kelve_core::hosted::CredentialKind::Subscription,
        }
    }
}

fn api_key_only() -> Vec<Credential> {
    vec![Credential::ApiKey]
}

#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelOffer {
    /// The model's ID at its provider: `claude-sonnet-5-6`.
    pub model: String,
    /// "Sonnet 5.6".
    pub name: String,
    /// Whose key a run on it needs: `anthropic`.
    pub provider: String,
    /// "Anthropic".
    pub provider_name: String,
    /// Whose API keys pay for a run on it besides its provider's own: an
    /// OpenRouter key, `openrouter`, pays for nearly every model. Its
    /// provider's key always does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_paid_by: Vec<String>,
}

impl ModelOffer {
    /// Whether an API key from `provider` pays for a run on it.
    pub fn paid_by(&self, provider: &str) -> bool {
        self.provider == provider || self.also_paid_by.iter().any(|p| p == provider)
    }
}

/// What a verified run can be: the kinds of work, and the agents and
/// models both runs can use. Never the tasks themselves.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub kinds: Vec<KindOffer>,
    pub agents: Vec<AgentOffer>,
}

/// The most a run's skills may be, as a tar, before base64.
pub const MOST_SKILLS: usize = 1024 * 1024;

/// A verified run asked for: the kind of work, the agent and model both
/// runs use, and every skill the person's agent has, as a tar of skill
/// folders (`rust/SKILL.md`, `rust/references/errors.md`), secrets and
/// paths stripped by kelve before it's made.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRequest {
    pub kind: String,
    pub agent: String,
    pub model: String,
    /// The tar, in standard base64.
    #[cfg_attr(feature = "openapi", schema(format = Byte))]
    pub skills: String,
    /// What the person will pay with: the estimate is in dollars for an
    /// API key, and in tokens for a subscription.
    #[serde(default)]
    pub credential: Credential,
    /// Whose API key pays, when it isn't the model's provider's own: one of
    /// the model's `also_paid_by`, `openrouter`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_by: Option<String>,
}

// Never the skills.
impl std::fmt::Debug for RunRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunRequest")
            .field("kind", &self.kind)
            .field("agent", &self.agent)
            .field("model", &self.model)
            .field("skills", &self.skills.len())
            .field("credential", &self.credential)
            .field("paid_by", &self.paid_by)
            .finish()
    }
}

/// Asking what a run would take, before any skills go: the kind of work,
/// the agent and model both runs use, and what pays. Nothing of the
/// person's is in it.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuoteRequest {
    pub kind: String,
    pub agent: String,
    pub model: String,
    #[serde(default)]
    pub credential: Credential,
    /// Whose API key pays, when it isn't the model's provider's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_by: Option<String>,
}

/// What a run would take, worked out as an estimate is, before any skills
/// go: so the person sees what it costs before they choose to start it.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quote {
    pub kind: String,
    pub agent: String,
    pub model: String,
    pub tasks: u32,
    /// How many times each task is expected to run with the person's
    /// skills.
    pub runs_per_task: u32,
    /// About how long it takes, in minutes.
    pub minutes: u32,
    /// Whose key pays for it: `anthropic`, `openrouter`.
    pub provider: String,
    pub provider_name: String,
    /// About what it costs on the person's own key, in US dollars: only the
    /// runs with their skills. Nothing for a subscription.
    pub dollars: f64,
    #[serde(default)]
    pub credential: Credential,
    /// For a subscription: about how many tokens of the plan it uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    /// The runs the account has left today.
    pub runs_left: u32,
}

/// A file of the skills that goes, as the service read it.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillFile {
    pub path: String,
    pub bytes: u64,
}

/// What a run will take, before anything runs. Nothing starts until the
/// person confirms it in kelve, with their own key for the model's
/// provider: the run is paid for on that key. An estimate nobody confirms
/// is dropped, with its skills, once it `expires`.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Estimate {
    /// The run's ID, to confirm it with.
    pub run: String,
    pub kind: String,
    pub agent: String,
    pub model: String,
    pub tasks: u32,
    /// How many times each task is expected to run with the person's
    /// skills: from 3, up to 8 where the difference takes longer to tell.
    pub runs_per_task: u32,
    /// About how long it takes, in minutes.
    pub minutes: u32,
    /// Whose key pays for it: `anthropic`.
    pub provider: String,
    /// "Anthropic".
    pub provider_name: String,
    /// About what it costs on the person's own key, in US dollars, at the
    /// provider's list prices: only the runs with their skills. The
    /// standard agent's runs, and judging, are on kelve's key. Nothing for
    /// a subscription: `tokens` says what it uses.
    pub dollars: f64,
    /// What it'll be paid with.
    #[serde(default)]
    pub credential: Credential,
    /// For a subscription: about how many tokens of the plan's allowance it
    /// uses, the runs with the person's skills only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    /// The runs the account has left today, this one not counted.
    pub runs_left: u32,
    pub expires: Timestamp,
    /// What goes: every file of the skills, as the service read them.
    pub skills: Vec<SkillFile>,
    /// How `dollars` was worked out, a line at a time: tasks, runs a task,
    /// what a run costs and where that comes from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub working: Vec<String>,
}

/// What a person sends to start a run they've seen the estimate for: their
/// own key for the model's provider, or their Claude Code subscription's
/// token, and which it is. It's used for that run only: held in memory
/// while the run goes, never kept, never logged, and forgotten as the run
/// ends.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Confirm {
    pub provider_key: String,
    #[serde(default)]
    pub credential: Credential,
}

// Never the key.
impl std::fmt::Debug for Confirm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Confirm")
            .field("credential", &self.credential)
            .finish_non_exhaustive()
    }
}

/// How a run stands.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunState {
    /// Estimated, waiting for the person to confirm it.
    Estimated,
    /// Confirmed, waiting for room to run.
    Queued,
    Running,
    Finished,
    Cancelled,
    /// It couldn't finish: `why` says.
    Failed,
}

/// How one task in a run stands: its square, as the run goes.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskState {
    Waiting,
    Running,
    Better,
    Same,
    Worse,
}

/// What a task came out as, with the person's skills, against the
/// standard agent: better when the gain is at least 10 points and clear of
/// chance, worse the same way, and the same otherwise.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Better,
    Same,
    Worse,
}

#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskProgress {
    pub state: TaskState,
    /// How many times it's run with the person's skills so far.
    pub runs: u32,
}

/// How a run stands, task by task, and its result once it's finished.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunStatus {
    pub run: String,
    pub state: RunState,
    pub kind: String,
    pub agent: String,
    pub model: String,
    /// One for each task, in the order the result gives them.
    pub tasks: Vec<TaskProgress>,
    /// About how long is left, in minutes, while it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes_left: Option<u32>,
    /// Why it failed, or was cancelled by the service, in a sentence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// While it waits for the person's Claude plan's limit to reset: when
    /// it goes on, by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<Paused>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<RunResult>,
    /// The score it made, once it’s finished: what’s shared, if the
    /// person chooses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<String>,
}

/// A run waiting, uncounted, for something that isn't the person's skills
/// or the agent's doing: so far only their Claude Code subscription's plan
/// reaching its limit. It goes on by itself at `until`.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paused {
    /// When it goes on: when the plan's limit resets.
    pub until: Timestamp,
    /// Why it's waiting, in a sentence.
    pub why: String,
}

impl Paused {
    /// Paused until `until`, when the person's Claude plan's limit resets.
    pub fn plan_limit(until: Timestamp) -> Paused {
        Paused {
            why: format!(
                "Your Claude plan reached its limit, so the run waits until it resets at {} UTC, then goes on by itself.",
                until.0.format("%H:%M")
            ),
            until,
        }
    }
}

/// What a finished run found: a verdict for each task, the gain with its
/// likely range, and whether the difference is clear enough to call
/// verified.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunResult {
    pub kind: String,
    /// "Rust".
    pub kind_name: String,
    pub agent: String,
    /// "Claude Code".
    pub agent_name: String,
    pub model: String,
    /// "Sonnet 5.6".
    pub model_name: String,
    /// The version of the task bank it ran on.
    pub bank: String,
    /// Each task's verdict. Never which task it was.
    pub tasks: Vec<Verdict>,
    /// How many times each task ran with the person's skills, most often.
    pub runs_per_task: u32,
    /// Hidden checks passed with the person's skills, of `possible`, and by
    /// the standard agent over as many runs.
    pub passed: u32,
    pub possible: u32,
    pub standard_passed: u32,
    /// The mean gain in task score, in points of 100, with its likely
    /// range: at the level `claim` names, from Student's t over the tasks;
    /// on a score kept from before the claim, a bootstrap's 95%.
    pub gain: f64,
    pub gain_low: f64,
    pub gain_high: f64,
    /// Whether the bank-level test passed at p < 0.05, with a gain large
    /// enough to say so. Otherwise the score says "no clear difference".
    pub verified: bool,
    /// Whether the judge counted throughout. When it didn't, the score can't
    /// be verified whatever the gain, and it says that instead.
    #[serde(default = "judge_counted")]
    pub judge_counted: bool,
    /// How often one run of the person's agent did better than one run of
    /// the standard agent on a task, over every task: 0.5 is no difference,
    /// 0.75 is "about 3 times in 4".
    #[serde(default = "half")]
    pub superiority: f64,
    /// The bank-level test's p: how often a gain this large would come from
    /// luck alone.
    #[serde(default = "one")]
    pub p: f64,
    /// How many tasks chance alone calls better, on average, under this
    /// run's plan.
    #[serde(default)]
    pub by_chance: f64,
    /// What a placebo skill gains on this bank, in points: what having any
    /// skill at all is worth. None until the bank has placebo runs.
    #[serde(default)]
    pub placebo_gain: Option<f64>,
    /// Whether the gain's low end clears the placebo's gain. None without
    /// one.
    #[serde(default)]
    pub clears_placebo: Option<bool>,
    /// What the person's runs cost against the standard agent's: 1.2 is a
    /// fifth more. None when a cost isn't known.
    #[serde(default)]
    pub cost_ratio: Option<f64>,
    /// The basics, the obvious job, passed with the person's skills, of how
    /// many there were over its runs.
    #[serde(default)]
    pub basics_passed: u32,
    #[serde(default)]
    pub basics_possible: u32,
    /// What the task scores counted.
    #[serde(default)]
    pub scored_on: ScoredOn,
    /// Tasks left out of the score: none of their runs with the person's
    /// skills finished, through trouble on kelve.ai's side, so they're
    /// neither in `tasks` nor in the gain.
    #[serde(default)]
    pub tasks_left_out: u32,
    /// The gain as a score says it: a percentage, with both levels beside
    /// it. None on a score kept from before November 2026, whose gain is in
    /// points alone.
    #[serde(default)]
    pub claim: Option<Claim>,
    pub finished: Timestamp,
}

/// The gain as a score says it: "+18% (61 → 72 of 100 expert points; likely
/// between +4% and +32%)". The percentage is the mean score with the skills
/// over the mean score without, less one: the ratio of the two means over
/// the tasks, never the mean of each task's own ratio.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Claim {
    /// The gain as a percentage of the level without, with its likely
    /// range: 18.0 is "+18%".
    pub percent: f64,
    pub percent_low: f64,
    pub percent_high: f64,
    /// Both levels: the mean score without the skills and with them, of 100
    /// expert points.
    pub without: f64,
    pub with: f64,
    /// The level the ranges are at, of 100: 90 is "9 times in 10".
    pub level: u32,
    /// Whether the run came out worse: the bank-level test passed the
    /// other way.
    #[serde(default)]
    pub worse: bool,
    /// How many times each task ran without the skills: runs shared by
    /// everyone scored on the bank with this agent and model.
    #[serde(default)]
    pub standard_runs: u32,
    /// What a placebo skill gains on the bank, as a percentage of the level
    /// without. None until the bank has placebo runs.
    #[serde(default)]
    pub placebo_percent: Option<f64>,
}

fn judge_counted() -> bool {
    true
}

fn half() -> f64 {
    0.5
}

fn one() -> f64 {
    1.0
}

/// What a task's score counts: every hidden check, or only the blind spots,
/// the checks a standard agent gets wrong at least three times in ten, chosen
/// on its own calibration runs.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoredOn {
    #[default]
    AllChecks,
    BlindSpots,
}

impl RunResult {
    /// How many tasks came out better: the headline's "10" of "10 of 12".
    pub fn better(&self) -> usize {
        self.count(Verdict::Better)
    }

    pub fn count(&self, verdict: Verdict) -> usize {
        self.tasks.iter().filter(|v| **v == verdict).count()
    }

    /// The gain as its headline counts it: the percentage, or, on a score
    /// kept from before the claim, its points.
    pub fn percent(&self) -> f64 {
        self.claim.map_or(self.gain, |c| c.percent)
    }

    /// The gain as the score says it: "+18%", or "+18 points" on a score
    /// kept from before the claim.
    pub fn gain_said(&self) -> String {
        let signed = |n: f64| {
            let n = n.round() as i64;
            format!("{}{}", if n < 0 { "−" } else { "+" }, n.abs())
        };
        match self.claim {
            Some(c) => format!("{}%", signed(c.percent)),
            None => format!("{} points", signed(self.gain)),
        }
    }
}

/// A score: a finished run's result, with its own link, `/s/{id}`, public
/// only once the person shares it, and then on their page too while it's
/// published.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Score {
    /// Its public ID, in its link: `/s/{id}`.
    pub id: String,
    pub link: String,
    pub run: String,
    /// Whether it's shared: its link opens for anyone. Until then, and once
    /// it's taken down, the link finds nothing.
    pub published: bool,
    /// Whether a later shared score on the same kind didn't beat it by more
    /// than its uncertainty, so the page shows this one with "no meaningful
    /// change since".
    #[serde(default)]
    pub superseded: bool,
    pub result: RunResult,
}

/// The account's scores, newest first.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scores {
    pub scores: Vec<Score>,
}

/// The title of the problem a run gets, with a 429, once its account has
/// started as many as it may today: `Retry-After` is the seconds to
/// midnight UTC.
pub const NO_RUNS_LEFT: &str = "No runs left today";

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_score_says_its_gain_as_a_percentage_and_one_kept_from_before_in_points() {
        // A result as kelve.ai kept it before the claim: points alone.
        let mut kept = serde_json::json!({
            "kind": "rust", "kind_name": "Rust", "agent": "claude-code",
            "agent_name": "Claude Code", "model": "claude-opus-5-5", "model_name": "Opus 5.5",
            "bank": "rust-1", "tasks": ["better", "same"], "runs_per_task": 3,
            "passed": 5, "possible": 6, "standard_passed": 4,
            "gain": 17.6, "gain_low": 9.0, "gain_high": 27.0, "verified": true,
            "finished": Timestamp::now(),
        });
        let before: RunResult = serde_json::from_value(kept.clone()).unwrap();
        assert_eq!(before.claim, None);
        assert_eq!(before.gain_said(), "+18 points");
        assert_eq!(before.percent(), 17.6);
        // With the claim: the ratio of the two levels, 72 over 61, and the
        // points beside it.
        kept["gain"] = 11.0.into();
        kept["claim"] = serde_json::json!({
            "percent": 18.03, "percent_low": 4.0, "percent_high": 32.0,
            "without": 61.0, "with": 72.0, "level": 90,
        });
        let now: RunResult = serde_json::from_value(kept).unwrap();
        let claim = now.claim.unwrap();
        assert_eq!(now.gain_said(), "+18%");
        assert_eq!(now.percent(), 18.03);
        assert!((claim.with / claim.without - 1.0 - claim.percent / 100.0).abs() < 1e-3);
        assert_eq!(
            (claim.worse, claim.standard_runs, claim.placebo_percent),
            (false, 0, None)
        );
        // A loss says so, with a true minus.
        let mut worse = now.clone();
        worse.claim = Some(Claim {
            percent: -4.4,
            worse: true,
            ..claim
        });
        assert_eq!(worse.gain_said(), "−4%");
    }
}
