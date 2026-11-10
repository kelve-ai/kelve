//! kelve.ai from the app (docs/skills.md, "Proof: two scores" and "The
//! hosted service and pages"): what the screens for an account, a page's
//! address, a verified run and its score are sent, and making a skill's
//! text fit to leave: the only thing of the person's that ever goes, and
//! only for a run they asked for.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::redact::redact;
use crate::text::re;
use crate::time::Timestamp;
use crate::views::ScoreSquare;

/// Paths on someone's computer, where they begin: `/Users/…`, `/home/…`,
/// `C:\…`, `~/…`, to the next space, quote or bracket. A path inside a
/// project, `src/main.rs`, is a skill's to keep.
static PATH: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"(^|[\s"'`(\[=,])((?:[A-Za-z]:\\|~/|/(?:Users|home|private|var|tmp|opt|root|mnt|Volumes)/)[^\s"'`<>|()\[\]{},;]*)"#,
    )
});

/// A skill's file as it leaves for a verified run: every secret it holds
/// replaced by `[secret]`, and every path on someone's computer by
/// `[path]`.
pub fn for_sending(text: &str) -> String {
    let text = redact(text);
    PATH.replace_all(&text, "${1}[path]").into_owned()
}

/// A digest of the files shown as what would go, by path and bytes, so an
/// estimate can be asked for exactly what was shown, and nothing else: a
/// skill that changed since is looked at again first.
pub fn digest<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> String {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    for (path, bytes) in files {
        hash.update(path.as_bytes());
        hash.update([0]);
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
        hash.update([0]);
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// A model provider's name as people read it: `anthropic` is Anthropic.
pub fn provider_name(provider: &str) -> String {
    match provider {
        "anthropic" => "Anthropic".into(),
        "openai" => "OpenAI".into(),
        "google" => "Google".into(),
        "openrouter" => "OpenRouter".into(),
        other => other.into(),
    }
}

/// What pays for a verified run's agent: an API key, billed by the
/// provider, or, where the service allows it (one the person runs
/// locally), their Claude subscription, through a token from
/// `claude setup-token`, which uses their plan's usage.
///
/// The app's view of the hosted service's `Credential` (graph-api v2), which
/// converts to and from it: kept here, with its words, for the web app.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS,
)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CredentialKind {
    #[default]
    ApiKey,
    Subscription,
}

impl CredentialKind {
    /// Where it's kept, sealed, for a provider: `keys.provider.anthropic`,
    /// `keys.subscription.anthropic`.
    pub fn prefix(self) -> &'static str {
        match self {
            CredentialKind::ApiKey => "keys.provider.",
            CredentialKind::Subscription => "keys.subscription.",
        }
    }
}

/// What's wrong with a credential pasted as `kind`, in a sentence, when
/// it's plainly the other kind. A test's key, `sk-test…`, is either.
pub fn credential_problem(kind: CredentialKind, key: &str) -> Option<String> {
    let key = key.trim();
    if key.is_empty() {
        return Some(match kind {
            CredentialKind::ApiKey => "Paste your API key.".into(),
            CredentialKind::Subscription => "Paste the token claude setup-token gave you.".into(),
        });
    }
    match kind {
        CredentialKind::ApiKey if key.starts_with("sk-ant-oat") => Some(
            "That’s a subscription token, not an API key. Choose your Claude subscription instead, or paste an API key.".into(),
        ),
        CredentialKind::Subscription if key.starts_with("sk-ant-api") => Some(
            "That’s an API key, not a subscription token. Choose An API key instead, or paste the token from claude setup-token.".into(),
        ),
        _ => None,
    }
}

/// What pays for a verified run, as the person chooses it first: their
/// Claude subscription, through `claude setup-token`, or an API key from
/// Anthropic, OpenAI, Google or OpenRouter. What it can pay for follows.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS,
)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Payer {
    #[default]
    Subscription,
    Anthropic,
    OpenAi,
    Google,
    OpenRouter,
}

impl Payer {
    /// The five, in the order they're offered.
    pub const ALL: [Payer; 5] = [
        Payer::Subscription,
        Payer::Anthropic,
        Payer::OpenAi,
        Payer::Google,
        Payer::OpenRouter,
    ];

    /// What kind of credential it is.
    pub fn credential(self) -> CredentialKind {
        match self {
            Payer::Subscription => CredentialKind::Subscription,
            _ => CredentialKind::ApiKey,
        }
    }

    /// Whose key it is: `anthropic` for a Claude subscription too.
    pub fn provider(self) -> &'static str {
        match self {
            Payer::Subscription | Payer::Anthropic => "anthropic",
            Payer::OpenAi => "openai",
            Payer::Google => "google",
            Payer::OpenRouter => "openrouter",
        }
    }

    /// The payer a kept credential is, by its kind and provider.
    pub fn of(kind: CredentialKind, provider: &str) -> Option<Payer> {
        Payer::ALL
            .into_iter()
            .find(|p| p.credential() == kind && p.provider() == provider)
    }

    /// Whether it pays for a run on `model` in `agent`.
    pub fn pays(self, agent: &AgentChoice, model: &ModelChoice) -> bool {
        match self {
            Payer::Subscription => {
                agent.credentials.contains(&CredentialKind::Subscription)
                    && model.provider == "anthropic"
            }
            p => {
                agent.credentials.contains(&CredentialKind::ApiKey)
                    && (model.provider == p.provider()
                        || model.also_paid_by.iter().any(|x| x == p.provider()))
            }
        }
    }
}

/// What the family a model belongs to is called, for a long list of them:
/// "Claude", "GPT", "Gemini", or "Open models".
pub fn family(model: &ModelChoice) -> &'static str {
    match model.provider.as_str() {
        "anthropic" => "Claude",
        "openai" => "GPT",
        "google" => "Gemini",
        _ => "Open models",
    }
}

/// The model the person's own agent runs on, as its settings name it
/// (`opus`, `claude-opus-5-5`, `gpt-5.5`), among the models on offer: the
/// one with that ID, else the first whose ID has the name in it.
pub fn yours<'a>(named: &str, models: impl IntoIterator<Item = &'a ModelChoice>) -> Option<String> {
    let named = named.trim().to_lowercase();
    // Claude Code's `opus[1m]` is Opus.
    let named = named.split('[').next().unwrap_or_default().trim();
    if named.is_empty() || named == "default" {
        return None;
    }
    let models: Vec<&ModelChoice> = models.into_iter().collect();
    models
        .iter()
        .find(|m| m.model.eq_ignore_ascii_case(named))
        .or_else(|| {
            models
                .iter()
                .find(|m| m.model.to_lowercase().contains(named))
        })
        .map(|m| m.model.clone())
}

/// A model as people name it, from the ID an agent gives: `claude-opus-5-5`
/// is "Opus 5.5", `claude-sonnet-4-5-20250929` "Sonnet 4.5", `opus[1m]`
/// "Opus", `gpt-5.5` "GPT-5.5", `gemini-2.5-pro` "Gemini 2.5 Pro". One it
/// can't read is said as it was given.
pub fn model_said(id: &str) -> String {
    let id = id.trim();
    let bare = id.split('[').next().unwrap_or_default().trim();
    let lower = bare.to_lowercase();
    if let Some(rest) = lower.strip_prefix("gpt-") {
        return format!("GPT-{rest}");
    }
    let words: Vec<&str> = lower
        .split(['-', '_', ' '])
        .filter(|w| !w.is_empty() && *w != "claude")
        // A date the release carries: 20250929.
        .filter(|w| !(w.len() == 8 && w.chars().all(|c| c.is_ascii_digit())))
        .collect();
    let family = ["opus", "sonnet", "haiku", "fable", "gemini"];
    let Some(first) = words.first().filter(|w| family.contains(w)) else {
        return id.to_string();
    };
    let mut out = vec![capitalised(first)];
    let numbers: Vec<&str> = words[1..]
        .iter()
        .copied()
        .take_while(|w| w.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .collect();
    if !numbers.is_empty() {
        out.push(numbers.join("."));
    }
    out.extend(words[1 + numbers.len()..].iter().map(|w| capitalised(w)));
    out.join(" ")
}

fn capitalised(w: &str) -> String {
    let mut c = w.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The model an agent's own settings name, from their text: Claude Code's
/// and Gemini CLI's `"model"` in JSON, Codex's `model =` in TOML.
pub fn settings_model(text: &str) -> Option<String> {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
        let m = v.get("model")?;
        return m
            .as_str()
            .or_else(|| m.get("name").and_then(|n| n.as_str()))
            .map(str::to_string)
            .filter(|m| !m.trim().is_empty());
    }
    text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "model")
            .then(|| {
                value
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'')
                    .to_string()
            })
            .filter(|m| !m.is_empty())
    })
}

/// Every way to pay, with the models each pays for: the person's own
/// agent's model first, then as the offer has them, each once, with the
/// agents it runs in, the first the one it runs in unless changed.
pub fn payers(
    agents: &[AgentChoice],
    your_model: Option<&str>,
    kept: &[Payer],
) -> Vec<PayerChoice> {
    Payer::ALL
        .into_iter()
        .map(|payer| {
            let mut models: Vec<ModelPick> = Vec::new();
            for a in agents {
                for m in a.models.iter().filter(|m| payer.pays(a, m)) {
                    let runs_in = AgentPick {
                        agent: a.agent.clone(),
                        name: a.name.clone(),
                    };
                    match models.iter_mut().find(|p| p.model == m.model) {
                        Some(p) => p.agents.push(runs_in),
                        None => models.push(ModelPick {
                            model: m.model.clone(),
                            name: m.name.clone(),
                            family: family(m).into(),
                            agents: vec![runs_in],
                            yours: your_model == Some(m.model.as_str()),
                        }),
                    }
                }
            }
            models.sort_by_key(|m| !m.yours);
            PayerChoice {
                payer,
                kept: kept.contains(&payer),
                models,
            }
        })
        .collect()
}

/// A way to pay, as the run's step offers it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PayerChoice {
    pub payer: Payer,
    /// Whether kelve keeps its key or token already, sealed.
    pub kept: bool,
    /// What it pays for: none when kelve.ai can't run anything on it yet.
    pub models: Vec<ModelPick>,
}

/// A model to choose, with the agents it runs in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelPick {
    pub model: String,
    /// "Opus 5.5".
    pub name: String,
    /// "Claude", "GPT", "Gemini" or "Open models".
    pub family: String,
    /// The agents it runs in: the first unless the person changes it.
    pub agents: Vec<AgentPick>,
    /// Whether the person's own agent runs on it.
    pub yours: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentPick {
    pub agent: String,
    /// "Claude Code".
    pub name: String,
}

/// One part that held, as it goes in a verified run's skill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldPart {
    pub section: crate::skills::SectionKind,
    pub heading: String,
    /// What's under its heading.
    pub body: String,
}

/// The one skill a verified run takes for a kind of work: only the parts
/// that held on that kind, from whichever of the person's skills they're
/// in, under the sections they came from, named for the kind so the run's
/// agent is handed it as it works on that kind of file
/// (`core::hook::bench`). Its path in the run's tar, and its text, secrets
/// and paths out.
pub fn run_skill(kind: crate::skills::work::WorkKind, parts: &[HeldPart]) -> (String, String) {
    use crate::skills::SectionKind;
    let label = kind.label();
    let description = format!(
        "How its person likes {label} done: what held in their own work. {}",
        kind.when()
    );
    let mut text = format!(
        "---\nname: {}\ndescription: {}\n---\n\n# {label}\n",
        kind.name(),
        crate::md::quote(&description)
    );
    let mut seen: Vec<String> = Vec::new();
    for section in SectionKind::ALL {
        let mut first = true;
        for p in parts.iter().filter(|p| p.section == section) {
            let key = crate::skills::normalise(&p.heading);
            if key.is_empty() || seen.contains(&key) {
                continue;
            }
            seen.push(key);
            if first {
                text.push_str(&format!("\n## {}\n", section.title()));
                first = false;
            }
            text.push_str(&format!("\n### {}\n", p.heading.trim()));
            if !p.body.trim().is_empty() {
                text.push_str(&format!("\n{}\n", p.body.trim()));
            }
        }
    }
    (format!("{}/SKILL.md", kind.name()), for_sending(&text))
}

/// The task bank a score ran on, as people read it: "kelve Rust tasks v3"
/// for `rust-3`.
pub fn bank_said(kind_name: &str, bank: &str) -> String {
    match bank.rsplit_once('-').map(|(_, v)| v) {
        Some(v) if !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()) => {
            format!("kelve {kind_name} tasks v{v}")
        }
        _ if bank.is_empty() => format!("kelve {kind_name} tasks"),
        _ => format!("kelve {kind_name} tasks, version {bank}"),
    }
}

/// The most of one file that goes, in bytes: a skill's file is short.
pub const MOST_FILE: usize = 64 * 1024;

// ---------------------------------------------------------------- the account

/// Your account on kelve.ai, as settings and Your agent show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HostedView {
    /// Whether this kelve has kelve.ai to sign in to at all.
    pub available: bool,
    pub signed_in: bool,
    /// A sign-in is under way: kelve waits for the browser to come back.
    pub waiting: bool,
    /// The page's address, `sam`, once it's chosen.
    pub handle: Option<String>,
    /// The page in full, `https://kelve.ai/@sam`.
    pub page: Option<String>,
    /// Whether the page is published.
    pub public: bool,
    /// The verified runs left today, when kelve.ai could be asked.
    pub runs: Option<RunsLeft>,
    /// A run under way, by its ID, to go back to.
    pub going: Option<String>,
    /// The model providers' keys kept for runs.
    pub keys: Vec<ProviderKey>,
    /// Why kelve.ai couldn't be asked, in a sentence.
    pub problem: Option<String>,
}

/// How many verified runs are left today.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunsLeft {
    pub left: u32,
    pub a_day: u32,
    /// When more come.
    pub more: Timestamp,
}

/// A model provider's key, kept sealed for verified runs. Never the key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProviderKey {
    /// `anthropic`.
    pub provider: String,
    /// "Anthropic".
    pub name: String,
    pub kind: CredentialKind,
}

/// Whether a page's address can be had, as it's typed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HandleView {
    /// The address as it would be kept.
    pub handle: String,
    pub available: bool,
    /// What it means, in a sentence: "Someone has that one."
    pub why: Option<String>,
    /// Others like it that can be had.
    pub instead: Vec<String>,
}

// ---------------------------------------------------------------- a verified run

/// What a verified run can be, and what of yours would go.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OfferView {
    pub kinds: Vec<KindChoice>,
    pub agents: Vec<AgentChoice>,
    /// Every way to pay, with what each pays for, in the order offered.
    pub payers: Vec<PayerChoice>,
    pub runs: RunsLeft,
    /// What can pay for a run: an API key always; your subscription only
    /// where the service allows it.
    pub accepts: Vec<CredentialKind>,
}

/// A kind of work a run's tasks are set in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KindChoice {
    pub kind: String,
    /// "Rust".
    pub name: String,
    /// What the tasks are like.
    pub about: String,
    pub tasks: u32,
    /// Retired tasks, as examples of what the live ones are like.
    pub examples: Vec<ExampleTaskView>,
    /// What of yours would go for it: one skill, of the parts that held on
    /// this kind of work, secrets and paths taken out.
    pub skills: Vec<SkillFileView>,
    /// How many parts that held go.
    pub parts: u32,
    /// Exactly what goes, as it goes: the skill's text.
    pub preview: String,
    /// A digest of those files: starting a run gives it back, so what goes
    /// is what was shown here.
    pub digest: String,
}

/// A retired task, shown as an example: what the agent was asked, the files
/// it started with, and how it was checked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExampleTaskView {
    pub name: String,
    /// The request, as the agent got it.
    pub request: String,
    /// The starting files' paths: its hidden tests aren't among them.
    pub files: Vec<String>,
    /// Its hidden checks, each by its kind and what it looks for.
    pub checks: Vec<ExampleCheckView>,
}

/// One of an example task's hidden checks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExampleCheckView {
    /// `test`, `static` or `judge`.
    pub kind: String,
    pub about: String,
}

/// An agent both runs can be, and the models it runs on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentChoice {
    pub agent: String,
    pub name: String,
    pub models: Vec<ModelChoice>,
    /// What can pay for its runs: an API key, and for Claude Code a
    /// Claude subscription where the service allows it.
    pub credentials: Vec<CredentialKind>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelChoice {
    pub model: String,
    /// "Sonnet 5.6".
    pub name: String,
    /// Whose key pays for it: `anthropic`.
    pub provider: String,
    pub provider_name: String,
    /// Whose keys pay for it besides its provider's: `openrouter`.
    pub also_paid_by: Vec<String>,
}

/// What a run would take, before anything of yours goes: what the run's
/// step shows as the cost.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuoteView {
    pub kind_name: String,
    pub agent_name: String,
    pub model_name: String,
    pub tasks: u32,
    pub runs_per_task: u32,
    pub minutes: u32,
    pub payer: Payer,
    /// Whose key pays: "OpenRouter".
    pub provider_name: String,
    /// About what it costs on that key, in US dollars.
    pub dollars: f64,
    /// How many times your agent runs with your parts: what a run uses of a
    /// subscription's plan.
    pub agent_runs: u32,
    pub runs_left: u32,
}

/// Starting a verified run from the run's step, in one go: what's shown is
/// what goes (`digest`), estimated and confirmed at once.
#[derive(Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StartIn {
    pub kind: String,
    pub agent: String,
    pub model: String,
    pub payer: Payer,
    /// The key or token, when kelve doesn't keep one for this payer, or
    /// the person pastes another.
    #[ts(optional)]
    #[serde(default)]
    pub key: Option<String>,
    pub digest: String,
}

// Never the key.
impl std::fmt::Debug for StartIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StartIn")
            .field("kind", &self.kind)
            .field("agent", &self.agent)
            .field("model", &self.model)
            .field("payer", &self.payer)
            .finish_non_exhaustive()
    }
}

/// Asking what a run would cost.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuoteIn {
    pub kind: String,
    pub agent: String,
    pub model: String,
    pub payer: Payer,
}

/// A file of your skills, as it goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillFileView {
    /// `rust/SKILL.md`.
    pub path: String,
    pub bytes: u32,
}

/// What a run will take, before anything runs: kelve.ai has your skills,
/// and waits for you to confirm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EstimateView {
    pub run: String,
    pub kind_name: String,
    pub agent_name: String,
    pub model_name: String,
    pub tasks: u32,
    pub runs_per_task: u32,
    /// About how long it takes.
    pub minutes: u32,
    pub provider: String,
    pub provider_name: String,
    /// About what it costs on your own key, in US dollars.
    pub dollars: f64,
    /// How many times the agent runs with your skills: what a run uses of
    /// a subscription's plan.
    pub agent_runs: u32,
    /// The runs left today after this one.
    pub runs_left: u32,
    /// What can pay for it.
    pub accepts: Vec<CredentialKind>,
    /// What kelve keeps already for this provider.
    pub kept: Vec<CredentialKind>,
    /// What it was estimated for: what pays when it's confirmed.
    pub paying: CredentialKind,
    pub skills: Vec<SkillFileView>,
}

/// How a run stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RunState {
    Estimated,
    Queued,
    Running,
    Finished,
    Cancelled,
    Failed,
}

/// One task's square, as a run goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TaskSquare {
    Waiting,
    Running,
    Better,
    Same,
    Worse,
}

/// A run, as its page shows it: how it stands, task by task, and its score
/// once it's finished.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunView {
    pub run: String,
    pub state: RunState,
    pub kind_name: String,
    pub agent_name: String,
    pub model_name: String,
    pub squares: Vec<TaskSquare>,
    /// About how long is left, while it runs.
    pub minutes_left: Option<u32>,
    /// Paused until then: the subscription's plan reached its limit. It
    /// goes on by itself.
    pub paused_until: Option<Timestamp>,
    /// Why it stopped, in a sentence, when kelve.ai stopped it.
    pub why: Option<String>,
    pub score: Option<ScoreView>,
}

/// A verified score.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScoreView {
    pub id: String,
    /// The run it came from: its page.
    pub run: String,
    /// The kind of work, the agent and the model it ran, by ID: `rust`,
    /// `claude-code`, `claude-opus-5-5`. A skill has a score for each model.
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub agent: String,
    #[serde(default)]
    pub model: String,
    /// The gain, as the score says it: "+18%" is 18, the mean gain in
    /// hidden checks passed, rounded.
    #[serde(default)]
    pub percent: i32,
    /// The bank, as people read it: "kelve Rust tasks v3".
    #[serde(default)]
    pub bank_said: String,
    /// Its own link, `kelve.ai/s/<id>`.
    pub link: String,
    /// Whether it's shared: its link opens for anyone, and it shows on
    /// your page while that's published. Until then, and once it's taken
    /// down, the link finds nothing.
    pub shown: bool,
    pub kind_name: String,
    pub agent_name: String,
    pub model_name: String,
    /// The version of the task bank it ran on.
    pub bank: String,
    /// A square for each task. Never which task it was.
    pub squares: Vec<ScoreSquare>,
    /// How many came out better: the "10" of "10 of 12".
    pub better: u32,
    /// How many came out worse.
    pub worse: u32,
    pub of: u32,
    /// The mean gain in expert points passed, in points, and its 95% interval.
    pub gain: f64,
    pub gain_low: f64,
    pub gain_high: f64,
    /// How often one run of your agent did better than one run of the
    /// standard agent on a task: 0.5 is no difference, 0.75 is "about 3
    /// times in 4".
    pub superiority: f64,
    /// The bank-level test's p: how often a gain this large comes from luck.
    pub p: f64,
    /// How many tasks chance alone calls better, on average.
    pub by_chance: f64,
    /// What a placebo skill gains on these tasks, in points, when known:
    /// what having any skill at all is worth.
    pub placebo_gain: Option<f64>,
    /// Whether the gain's low end clears the placebo's gain, when known.
    pub clears_placebo: Option<bool>,
    /// What your runs cost against the standard agent's: 1.2 is a fifth
    /// more. None when it isn't known.
    pub cost_ratio: Option<f64>,
    /// The basics, the obvious job, passed of how many there were.
    pub basics_passed: u32,
    pub basics_possible: u32,
    /// What the task scores counted.
    pub scored_on: ScoreBasis,
    /// Whether the judge counted throughout: when it didn't, the score can't
    /// be verified, and it isn't that your skills made no difference.
    pub judge_counted: bool,
    /// Whether the difference is clear enough to call verified; otherwise
    /// there's no clear difference.
    pub verified: bool,
    /// Whether a later score on the same kind didn't beat it by more than
    /// its uncertainty: your page shows this one with "no meaningful change".
    pub superseded: bool,
    pub at: Timestamp,
}

/// What a task's score counts: every hidden check, or only the blind spots,
/// the checks a standard agent gets wrong at least four times in ten.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ScoreBasis {
    #[default]
    AllChecks,
    BlindSpots,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_said_as_people_name_them() {
        assert_eq!(model_said("claude-opus-5-5"), "Opus 5.5");
        assert_eq!(model_said("claude-sonnet-4-5-20250929"), "Sonnet 4.5");
        assert_eq!(model_said("opus[1m]"), "Opus");
        assert_eq!(model_said("gpt-5.5"), "GPT-5.5");
        assert_eq!(model_said("gemini-2.5-pro"), "Gemini 2.5 Pro");
        assert_eq!(model_said("qwen3-coder"), "qwen3-coder");
    }

    #[test]
    fn secrets_and_paths_never_leave_but_a_projects_paths_do() {
        let text = "Read /Users/sam/acme/notes.md and ~/keys.txt, then src/main.rs.\nUse token ghp_abcdefghijklmnopqrstuvwxyz0123456789 there.\n(C:\\Users\\sam\\x)";
        let sent = for_sending(text);
        assert!(!sent.contains("/Users/sam"), "{sent}");
        assert!(!sent.contains("~/keys"), "{sent}");
        assert!(!sent.contains("C:\\Users"), "{sent}");
        assert!(!sent.contains("ghp_abcdefghij"), "{sent}");
        assert!(
            sent.contains("Read [path] and [path], then src/main.rs."),
            "{sent}"
        );
        assert!(sent.contains("([path])"), "{sent}");
    }

    #[test]
    fn a_credential_of_the_other_kind_is_caught_before_it_goes() {
        use CredentialKind::*;
        assert!(credential_problem(ApiKey, "sk-ant-api03-x").is_none());
        assert!(credential_problem(Subscription, "sk-ant-oat01-x").is_none());
        assert!(credential_problem(ApiKey, "sk-ant-oat01-x").is_some());
        assert!(credential_problem(Subscription, "sk-ant-api03-x").is_some());
        assert!(credential_problem(Subscription, "sk-test-1").is_none());
        assert!(credential_problem(ApiKey, " ").is_some());
    }

    #[test]
    fn a_run_takes_one_skill_of_the_parts_that_held_named_for_its_kind() {
        use crate::skills::SectionKind;
        use crate::skills::work::WorkKind;
        let part = |section, heading: &str, body: &str| HeldPart {
            section,
            heading: heading.into(),
            body: body.into(),
        };
        let (path, text) = run_skill(
            WorkKind::Rust,
            &[
                part(
                    SectionKind::WatchOutFor,
                    "Never unwrap in a library",
                    "Return the error.",
                ),
                part(
                    SectionKind::HowYouLikeIt,
                    "Errors are one enum",
                    "See /Users/sam/x.rs.",
                ),
                part(
                    SectionKind::HowYouLikeIt,
                    "Errors are one enum",
                    "Again, from another skill.",
                ),
            ],
        );
        assert_eq!(path, "rust/SKILL.md");
        assert!(
            crate::skills::check(&text).is_empty(),
            "{:?}\n{text}",
            crate::skills::check(&text)
        );
        let skill = crate::hook::skill("rust", &text);
        assert_eq!(skill.name, "rust");
        assert!(
            skill.description.contains("Use when"),
            "{}",
            skill.description
        );
        // How you like it before Watch out for, each part once, paths out.
        let like = text.find("## How you like it").unwrap();
        let watch = text.find("## Watch out for").unwrap();
        assert!(like < watch);
        assert_eq!(text.matches("### Errors are one enum").count(), 1);
        assert!(text.contains("[path]") && !text.contains("/Users/sam"));
    }

    #[test]
    fn every_way_to_pay_has_the_models_it_pays_for_yours_first() {
        let m = |model: &str, provider: &str, also: &[&str]| ModelChoice {
            model: model.into(),
            name: model.into(),
            provider: provider.into(),
            provider_name: provider_name(provider),
            also_paid_by: also.iter().map(|s| s.to_string()).collect(),
        };
        let agents = vec![
            AgentChoice {
                agent: "claude-code".into(),
                name: "Claude Code".into(),
                models: vec![
                    m("claude-sonnet-5-6", "anthropic", &["openrouter"]),
                    m("claude-opus-5-5", "anthropic", &["openrouter"]),
                ],
                credentials: vec![CredentialKind::ApiKey, CredentialKind::Subscription],
            },
            AgentChoice {
                agent: "codex".into(),
                name: "Codex".into(),
                models: vec![m("gpt-5.5", "openai", &["openrouter"])],
                credentials: vec![CredentialKind::ApiKey],
            },
            AgentChoice {
                agent: "opencode".into(),
                name: "OpenCode".into(),
                models: vec![
                    m("qwen/qwen4-coder", "openrouter", &[]),
                    m("claude-opus-5-5", "anthropic", &["openrouter"]),
                ],
                credentials: vec![CredentialKind::ApiKey],
            },
        ];
        let yours = yours("opus", agents.iter().flat_map(|a| a.models.iter()));
        assert_eq!(yours.as_deref(), Some("claude-opus-5-5"));
        let all = payers(&agents, yours.as_deref(), &[Payer::OpenAi]);
        let of = |p: Payer| all.iter().find(|c| c.payer == p).unwrap();
        let names = |p: Payer| {
            of(p)
                .models
                .iter()
                .map(|m| m.model.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(Payer::Subscription),
            ["claude-opus-5-5", "claude-sonnet-5-6"]
        );
        assert!(of(Payer::Subscription).models[0].yours);
        assert_eq!(names(Payer::OpenAi), ["gpt-5.5"]);
        assert!(of(Payer::OpenAi).kept && !of(Payer::Anthropic).kept);
        assert!(names(Payer::Google).is_empty());
        assert_eq!(names(Payer::OpenRouter).len(), 4);
        // Opus runs in Claude Code, unless that's changed to OpenCode.
        let opus = &of(Payer::OpenRouter).models[0];
        assert_eq!(
            opus.agents
                .iter()
                .map(|a| a.agent.as_str())
                .collect::<Vec<_>>(),
            ["claude-code", "opencode"]
        );
        assert_eq!(
            of(Payer::OpenRouter).models.last().unwrap().family,
            "Open models"
        );
    }

    #[test]
    fn an_agents_model_is_read_from_its_own_settings() {
        assert_eq!(
            settings_model(r#"{"model": "opus", "hooks": {}}"#).as_deref(),
            Some("opus")
        );
        assert_eq!(
            settings_model(r#"{"model": {"name": "gemini-3-pro"}}"#).as_deref(),
            Some("gemini-3-pro")
        );
        assert_eq!(settings_model("{}"), None);
        assert_eq!(
            settings_model("model = \"gpt-5.5\"\napproval = 1\n").as_deref(),
            Some("gpt-5.5")
        );
        assert_eq!(settings_model("[x]\nother = 1\n"), None);
    }

    #[test]
    fn a_bank_is_said_by_its_version() {
        assert_eq!(bank_said("Rust", "rust-3"), "kelve Rust tasks v3");
        assert_eq!(bank_said("Rust", "dev-rust-0"), "kelve Rust tasks v0");
        assert_eq!(bank_said("Rust", "beta"), "kelve Rust tasks, version beta");
    }

    #[test]
    fn plain_text_goes_as_it_is() {
        let text = "# Rust\n\n## How you like it\n\n### Errors are one enum\n\nSee https://doc.rust-lang.org/book/.\n";
        assert_eq!(for_sending(text), text);
    }
}
