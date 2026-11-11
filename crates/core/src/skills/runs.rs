//! A check's runs, in any agent: the portable run spec kelve writes for
//! each, close to Harbor's task format (an instruction, an environment, and
//! what comes back), the script that starts each, and how kelve reads what
//! comes back.
//!
//! kelve starts the person's agent only for these runs, each inside the
//! agent's own sandbox, with the person's yes at setup (`server::check_runner`).
//! Both runs of a pair are the person's own agent as it is: their home,
//! sign-in, settings, other skills and instruction files, the same in both.
//! What makes them a pair is the part alone. While a part is checked it's
//! held back from everything sent to the agent
//! (`server::skill_checks::held`), so their own skills don't carry it in
//! either run; and only the run with it gets it, in its own copy of the
//! project, through the agent's project skills folder, or, for an agent with
//! none, as a section of the copy's `AGENTS.md` (`addition`). Each run is a
//! fresh copy of the commit the task started from, with no history, and the
//! request, cleaned, with one last step: building the change and running the
//! project's own tests, inside the same sandbox, by a script kelve writes in
//! the copy (`sandbox::guards_script`). kelve starts each run headless, as
//! its own agent, with the script here, and reads the folder, the transcript
//! and how the build and the tests went (research/checks-review-method.md,
//! §5 and §7).
//!
//! Only when the agent's own set-up would carry the part in both runs, as a
//! copy of it kelve can't hold back, does a check fall back to a temporary
//! home for the agent's settings, with the person's skills as they're sent
//! installed there and a sign-in from the environment, or, for Claude Code,
//! the token kelve keeps for it. Said plainly, as the check's `apart`.
//!
//! Every run starts inside its agent's own sandbox, set for that run alone
//! (`sandbox`), from a script kelve writes in the run's folder. An agent
//! with no sandbox runs only the project's own build and test commands; an
//! agent with no sandbox on the system kelve runs on doesn't run at all
//! (`runnable`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::hook::Agent;
use crate::skills::sandbox::{self, Cache};
use crate::skills::{MOST_NAME, Skill, normalise};

/// The spec's format.
pub const SPEC: &str = "kelve.run/1";
/// How long a run may take, in seconds: the job's hold covers it.
pub const TIMEOUT_S: u64 = 40 * 60;
/// The most turns a run takes, where the agent can be told.
pub const MOST_TURNS: u32 = 80;

/// How an agent is run headless for a check, and where it reads skills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub agent: Agent,
    /// The command the agent runs as.
    pub bin: &'static str,
    /// Its headless command for a check's run, inside its own sandbox, and
    /// for a blind judge, which only reads: as written, but for what kelve
    /// fills in for each run. `{model}` and `{effort}` are the run's model
    /// and effort, by the agent's own flags, when it's told them; `{ask}`
    /// the request, read from its file; `{settings}` its settings for the
    /// run, where it takes them as a file; `{work}` the run's copy;
    /// `{caches}` the caches it may also write, by `caches_flag`;
    /// `{allowed}` the project's own build and test commands, for an
    /// allow-list; `{turns}` the most turns it takes.
    pub run: &'static str,
    pub judge: &'static str,
    /// The flag its command takes a folder it may also write with: the
    /// run's caches. None where its sandbox is told another way.
    pub caches_flag: Option<&'static str>,
    /// The flag its command takes a model with, for that run alone.
    pub model_flag: &'static str,
    /// The flag its command takes its effort with, where it has one, and
    /// the effort a check's runs are told: none, for the agent's own.
    pub effort_flag: Option<&'static str>,
    pub effort: Option<&'static str>,
    /// Where it reads a project's own skills, in the project: the run with
    /// the part gets it there. None for an agent with no such folder, which
    /// gets it as a section of the copy's `AGENTS.md`.
    pub project: Option<&'static str>,
    /// Where it reads the person's own skills, from their home: a copy of
    /// the part kelve can't hold back there means a temporary home. The
    /// first is where a temporary home has them.
    pub personal: &'static [&'static str],
    /// Its own config folder variable, set inside a temporary home, with the
    /// folder from the home: `CLAUDE_CONFIG_DIR`, `.claude`.
    pub config: Option<(&'static str, &'static str)>,
    /// What it signs in with in a temporary home, from the person's own
    /// environment, as their login shell has it (`env`), which the run
    /// starts with. kelve never copies a sign-in.
    pub sign_in: &'static [&'static str],
    /// What the person runs in a terminal to sign its command line in.
    pub sign_in_with: &'static str,
    /// How kelve asks, spending nothing, whether its command line is signed
    /// in, before a check's first run: none for an agent with no such
    /// command, whose first run says so itself (`signed_out`).
    pub probe: Option<Probe>,
    /// The models kelve offers to check with, the agent's own, each by what
    /// its command takes for it and as people name it. None for an agent
    /// whose models kelve doesn't know.
    pub models: &'static [(&'static str, &'static str)],
    /// The one of those checks use unless the person chooses: the agent's
    /// own balanced model, where its maker's docs say which that is. None
    /// where they don't: then checks run on the model the agent uses.
    pub default_model: Option<&'static str>,
    /// Its own sandbox, as the run spec names it: none for an agent with
    /// none, which runs only the project's own build and tests.
    pub sandbox: Option<&'static str>,
    /// Whether its sandbox, as kelve sets it for a run, lets the network
    /// reach only the package registries; else it's open.
    pub registries: bool,
    /// Whether a run's shell is also held to the project's own build and
    /// test commands, by the agent's allow-list.
    pub allow_list: bool,
    /// Whether a run is pointed at the caches kelve keeps for its task, and
    /// a temporary folder of its own, which its sandbox can be told to let
    /// it write. Else it uses the shared ones, as its sandbox allows them.
    pub own_caches: bool,
    /// Whether its sandbox runs on Windows itself, not only in WSL. On macOS
    /// and Linux every sandbox here does.
    pub windows: bool,
    /// Where kelve's hook runs in a check's run, which says whether it can
    /// give the run with the part its part, as the person's sessions get
    /// their skills (`Route::Hook`), without reaching kelve.
    pub hook: HookIn,
}

/// Where an agent runs kelve's hook in a check's run, as its docs and source
/// say (10 November 2026).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookIn {
    /// Outside its sandbox, with the run's environment: Claude Code's docs
    /// say its hooks run unsandboxed and inherit the environment; Codex's
    /// source starts each hook itself, with the session's environment.
    Outside,
    /// Inside its sandbox, which is all of the agent: on macOS Seatbelt,
    /// which lets it read anywhere and write the run's temporary folder;
    /// elsewhere a container without kelve in it. Gemini CLI's and Qwen
    /// Code's `--sandbox`.
    WholeAgentSandboxed,
    /// Not documented, or inside a sandbox whose reads and writes for a
    /// hook kelve can't rely on: Copilot CLI's and Droid's hooks run in
    /// their sandboxes; Cursor and Auggie don't say.
    Unknown,
}

/// How a check's run with the part is given it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// By kelve's hook, with the same lead and fence as the person's own
    /// sessions, on the same moments: their message for How you work and a
    /// project's skills, the first file of its kind for a kind's skill.
    Hook,
    /// As a skill of its own in the agent's project skills folder, which it
    /// loads by its description, or a section of the copy's `AGENTS.md`.
    Folder,
}

impl Route {
    pub fn name(self) -> &'static str {
        match self {
            Route::Hook => "hook",
            Route::Folder => "folder",
        }
    }

    /// As a check keeps it: none, from before kelve chose, was the folder.
    pub fn of(name: Option<&str>) -> Route {
        match name {
            Some("hook") => Route::Hook,
            _ => Route::Folder,
        }
    }
}

/// Whether kelve's hook can give a check's run its part here: where it runs
/// with the run's folder readable and its temporary folder writable, so it
/// reads what to say from there and needs no network. Every agent with a
/// recipe can add text from its hook.
pub fn pushes(r: &Recipe, os: Os) -> bool {
    match r.hook {
        HookIn::Outside => true,
        HookIn::WholeAgentSandboxed => os == Os::MacOs,
        HookIn::Unknown => false,
    }
}

/// What kelve's hook gives in a check's run, read from the run's folder
/// (`Place::pushed`) by `kelve moment`: the same in both runs of a pair but
/// for the text, which only the run with the part has.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pushed {
    /// The kind of work whose first file it's given on, by name: none for a
    /// skill the session starts with, given on the person's message, or on
    /// the first file read or edited where the agent's hook doesn't see
    /// messages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// What's said: empty in the run without the part.
    pub text: String,
    /// A set of records the run is given instead, chosen and said at each
    /// moment as a person's own session is given their persona
    /// (`persona::stage`): none, the person's, or a placebo's, for
    /// comparing. Then `kind` and `text` say nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub records: Option<Vec<crate::persona::Record>>,
}

/// The variable a run's script sets to its folder, so kelve's hook knows it
/// works in a check's run, and where the run's own files are.
pub const RUN_VAR: &str = "KELVE_CHECK_RUN";

/// Whether kelve's hook gives what's pushed at this moment of a run, the
/// first time, as a session gets the person's skills: `what` is the
/// moment's kind, `file` the file it read or edited, from the copy's root.
pub fn gives_at(pushed: &Pushed, what: &str, file: Option<&str>) -> bool {
    match pushed.kind.as_deref() {
        None => matches!(what, "prompt" | "read" | "edit" | "compacted"),
        Some(kind) => {
            matches!(what, "read" | "edit")
                && file
                    .and_then(crate::skills::work::kind_of)
                    .is_some_and(|k| k.name() == kind)
        }
    }
}

/// The skill `text` holding only the part with this heading, as the skill
/// has it: its front matter, its title, the part's section and the part.
pub fn only_part(text: &str, heading: &str) -> Option<String> {
    let parsed = Skill::parse(text);
    let part = parsed.part(heading)?;
    let front = match (parsed.name(), parsed.description()) {
        (Some(n), Some(d)) => format!(
            "---\nname: {}\ndescription: {}\n---\n\n",
            crate::md::quote(&n),
            crate::md::quote(d.trim())
        ),
        _ => String::new(),
    };
    let title = parsed
        .title()
        .map(|t| format!("# {t}\n\n"))
        .unwrap_or_default();
    let under = part
        .section
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!("## {s}\n\n"))
        .unwrap_or_default();
    Some(format!("{front}{title}{under}{}\n", part.markdown))
}

/// The file in a run's folder holding the Claude Code token kelve keeps
/// sealed for check runs in a temporary home, when it keeps one: read into
/// the run's environment by its command, and gone with the folder.
pub const TOKEN_FILE: &str = "sign-in";

// How each is signed in and asked whether it is, from its docs and source
// (10 November 2026). Claude Code's
// `claude auth status` and Codex's `codex login status` answer without a
// request to a model; Gemini CLI, Qwen Code (whose `qwen auth` is gone),
// Copilot CLI and Droid have no such command, and Cursor's `status` and
// Auggie's `auth status` say nothing kelve can rely on of what they print or
// how they end, so those six say so in their first run instead.
//
// Its models, and the one checks use unless the person chooses, from each
// maker's own docs (10 November 2026): Claude Code's Sonnet, "for daily
// coding tasks", before Opus; Codex's GPT-6.1 Sol, its docs' own example,
// near its most capable at a lower cost, before GPT-6 Astra; Gemini CLI's
// `flash`, "fast, balanced", before `pro`, each by its alias, since its
// docs and its source name different models for them. Droid's docs list
// its models, of several makers, and name none as the one in the middle,
// so it offers two and uses the agent's own. Qwen Code's depend on the
// provider the person set up, Copilot CLI's docs list none for its flag,
// and Auggie's and Cursor's are found only by asking their command lines
// (`auggie model list`, `agent models`): their checks run on the model the
// agent uses. Every one of them takes a run's model as `--model`, with `=`
// (Copilot CLI's docs write it no other way). Effort: Claude Code's and
// Copilot CLI's `--effort` and Droid's `--reasoning-effort`; Codex takes it
// as a setting, Auggie in the model's name, and Gemini CLI, Qwen Code and
// Cursor have no flag. A check's runs are told none: each agent's own.
//
// Where each agent reads skills, from its docs (November 2026): its own
// project folder first, then the personal folders it reads, its own first.
// And its sandbox, from its docs and source (10 November 2026): Codex limits
// the network by domain only through a permissions profile, and Gemini CLI
// and Qwen Code only through a proxy of their own, so their runs have the
// network open; Copilot CLI takes its sandbox's hosts only from its own
// home, so its runs keep the network it allows and are held to the
// project's build and tests too; Auggie has no sandbox at all. On Windows
// itself (not WSL): Codex has its own sandbox, Gemini CLI and Qwen Code
// theirs in Docker or Podman, and Copilot CLI's runs on recent Windows 11;
// Claude Code's runs only in WSL, and neither Droid's nor Cursor's is
// documented to hold there, so kelve doesn't run those.
const RECIPES: [Recipe; 8] = [
    Recipe {
        agent: Agent::Claude,
        bin: "claude",
        run: "claude{model}{effort} -p {ask} --output-format stream-json --verbose --settings {settings} --permission-mode acceptEdits --permission-prompts none --allowedTools Read,Edit,Write,Glob,Grep,Skill --disallowedTools WebFetch,WebSearch --max-turns {turns}",
        judge: "claude{model}{effort} -p {ask} --output-format text --max-turns 3 --tools Read --allowedTools Read",
        caches_flag: None,
        model_flag: "--model",
        effort_flag: Some("--effort"),
        effort: None,
        project: Some(".claude/skills"),
        personal: &[".claude/skills"],
        config: Some(("CLAUDE_CONFIG_DIR", ".claude")),
        sign_in: &["CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY"],
        sign_in_with: "claude",
        probe: Some(Probe::Claude),
        models: &[
            ("claude-sonnet-5-5", "Sonnet 5.5"),
            ("claude-opus-5-5", "Opus 5.5"),
        ],
        default_model: Some("claude-sonnet-5-5"),
        sandbox: Some("Claude Code’s sandbox"),
        registries: true,
        allow_list: false,
        own_caches: true,
        windows: false,
        hook: HookIn::Outside,
    },
    Recipe {
        agent: Agent::Codex,
        bin: "codex",
        run: "codex exec{model}{effort} --json --sandbox workspace-write{caches} -c sandbox_workspace_write.network_access=true -c sandbox_workspace_write.exclude_slash_tmp=true --skip-git-repo-check --ephemeral {ask}",
        judge: "codex exec{model}{effort} --sandbox read-only --skip-git-repo-check --ephemeral {ask}",
        caches_flag: Some("--add-dir"),
        model_flag: "--model",
        effort_flag: None,
        effort: None,
        project: Some(".agents/skills"),
        personal: &[".agents/skills", ".codex/skills"],
        config: Some(("CODEX_HOME", ".codex")),
        sign_in: &["CODEX_API_KEY"],
        sign_in_with: "codex login",
        probe: Some(Probe::Codex),
        models: &[
            ("gpt-6.1-sol", "GPT-6.1 Sol"),
            ("gpt-6-astra", "GPT-6 Astra"),
        ],
        default_model: Some("gpt-6.1-sol"),
        sandbox: Some("Codex’s workspace-write sandbox"),
        registries: false,
        allow_list: false,
        own_caches: true,
        windows: true,
        hook: HookIn::Outside,
    },
    Recipe {
        agent: Agent::Gemini,
        bin: "gemini",
        run: "gemini{model}{effort} --sandbox -p {ask} -o stream-json --approval-mode yolo{caches}",
        judge: "gemini{model}{effort} --sandbox -p {ask}",
        caches_flag: Some("--include-directories"),
        model_flag: "--model",
        effort_flag: None,
        effort: None,
        project: Some(".gemini/skills"),
        personal: &[".gemini/skills", ".agents/skills"],
        config: Some(("GEMINI_CLI_HOME", "")),
        sign_in: &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
        sign_in_with: "gemini",
        probe: None,
        models: &[("flash", "Gemini Flash"), ("pro", "Gemini Pro")],
        default_model: Some("flash"),
        sandbox: Some("Gemini CLI’s sandbox"),
        registries: false,
        allow_list: false,
        own_caches: true,
        windows: true,
        hook: HookIn::WholeAgentSandboxed,
    },
    Recipe {
        agent: Agent::Qwen,
        bin: "qwen",
        run: "qwen{model}{effort} --sandbox -p {ask} -o stream-json --approval-mode yolo{caches}",
        judge: "qwen{model}{effort} --sandbox -p {ask}",
        caches_flag: Some("--include-directories"),
        model_flag: "--model",
        effort_flag: None,
        effort: None,
        project: Some(".qwen/skills"),
        personal: &[".qwen/skills", ".agents/skills"],
        config: None,
        sign_in: &["OPENAI_API_KEY", "DASHSCOPE_API_KEY"],
        sign_in_with: "qwen",
        probe: None,
        models: &[],
        default_model: None,
        sandbox: Some("Qwen Code’s sandbox"),
        registries: false,
        allow_list: false,
        own_caches: true,
        windows: true,
        hook: HookIn::WholeAgentSandboxed,
    },
    Recipe {
        agent: Agent::Copilot,
        bin: "copilot",
        run: "copilot{model}{effort} -p {ask} --sandbox --no-ask-user --output-format json --allow-tool {allowed}",
        judge: "copilot{model}{effort} -p {ask} --sandbox --no-ask-user",
        caches_flag: None,
        model_flag: "--model",
        effort_flag: Some("--effort"),
        effort: None,
        project: Some(".github/skills"),
        personal: &[".copilot/skills", ".agents/skills", ".claude/skills"],
        config: Some(("COPILOT_HOME", ".copilot")),
        sign_in: &["COPILOT_GITHUB_TOKEN", "GH_TOKEN"],
        sign_in_with: "copilot login",
        probe: None,
        models: &[],
        default_model: None,
        sandbox: Some("Copilot CLI’s sandbox"),
        registries: false,
        allow_list: true,
        own_caches: false,
        windows: true,
        hook: HookIn::Unknown,
    },
    Recipe {
        agent: Agent::Droid,
        bin: "droid",
        run: "droid exec{model}{effort} --auto medium --settings {settings} -o stream-json --cwd {work} {ask}",
        judge: "droid exec{model}{effort} --cwd {work} {ask}",
        caches_flag: None,
        model_flag: "--model",
        effort_flag: Some("--reasoning-effort"),
        effort: None,
        project: Some(".factory/skills"),
        personal: &[".factory/skills", ".agents/skills"],
        config: None,
        sign_in: &["FACTORY_API_KEY"],
        sign_in_with: "droid",
        probe: None,
        models: &[
            ("claude-sonnet-5-5", "Sonnet 5.5"),
            ("gpt-6.1-sol", "GPT-6.1 Sol"),
        ],
        default_model: None,
        sandbox: Some("Droid’s sandbox"),
        registries: true,
        allow_list: false,
        own_caches: true,
        windows: false,
        hook: HookIn::Unknown,
    },
    Recipe {
        agent: Agent::Augment,
        bin: "auggie",
        run: "auggie{model}{effort} --print --mode json --no-session -w {work} {ask}",
        judge: "auggie{model}{effort} --print --no-session -w {work} {ask}",
        caches_flag: None,
        model_flag: "--model",
        effort_flag: None,
        effort: None,
        project: Some(".augment/skills"),
        personal: &[".augment/skills", ".claude/skills", ".agents/skills"],
        config: None,
        sign_in: &["AUGMENT_SESSION_AUTH"],
        sign_in_with: "auggie auth login",
        probe: None,
        models: &[],
        default_model: None,
        sandbox: None,
        registries: false,
        allow_list: true,
        own_caches: true,
        windows: true,
        hook: HookIn::Unknown,
    },
    Recipe {
        agent: Agent::Cursor,
        bin: "cursor-agent",
        run: "cursor-agent{model}{effort} -p {ask} --force --trust --sandbox enabled --output-format stream-json --workspace {work}",
        judge: "cursor-agent{model}{effort} -p {ask} --trust --sandbox enabled --workspace {work}",
        caches_flag: None,
        model_flag: "--model",
        effort_flag: None,
        effort: None,
        project: Some(".cursor/skills"),
        personal: &[
            ".cursor/skills",
            ".agents/skills",
            ".claude/skills",
            ".codex/skills",
        ],
        config: Some(("CURSOR_CONFIG_DIR", ".cursor")),
        sign_in: &["CURSOR_API_KEY"],
        sign_in_with: "cursor-agent login",
        probe: None,
        models: &[],
        default_model: None,
        sandbox: Some("Cursor’s sandbox"),
        registries: true,
        allow_list: false,
        own_caches: true,
        windows: false,
        hook: HookIn::Unknown,
    },
];

/// What any of them signs in with, from the environment.
pub fn sign_ins() -> impl Iterator<Item = &'static str> {
    RECIPES.iter().flat_map(|r| r.sign_in.iter().copied())
}

/// How kelve asks an agent whether its command line is signed in, without
/// starting a run: a command of the agent's own that makes no request to a
/// model, so it spends nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    /// `claude auth status`: JSON with `loggedIn`, ending 0 signed in and 1
    /// not.
    Claude,
    /// `codex login status`: ends 0 signed in, and 1 saying "Not logged in".
    Codex,
}

impl Probe {
    /// What the agent's command is given.
    pub fn args(self) -> &'static [&'static str] {
        match self {
            Probe::Claude => &["auth", "status"],
            Probe::Codex => &["login", "status"],
        }
    }

    /// Whether the agent said it's signed in, from how its command ended
    /// and what it wrote: none when it said neither, as an older agent
    /// without the command would, and then its first run says.
    pub fn read(self, code: Option<i32>, said: &str) -> Option<bool> {
        match self {
            Probe::Claude => {
                let json = said
                    .find('{')
                    .and_then(|at| serde_json::from_str::<Value>(said[at..].trim()).ok());
                json.as_ref().and_then(|v| v["loggedIn"].as_bool())
            }
            Probe::Codex => match code {
                Some(0) => Some(true),
                Some(1) if said.to_lowercase().contains("not logged in") => Some(false),
                _ => None,
            },
        }
    }
}

/// What a check needs of the person before its runs can start: what's
/// wrong, in a sentence, and what to do, as a sentence with a command in it
/// to copy, by what leads up to the command, the command, and what follows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Needs {
    pub what: String,
    pub lead: String,
    pub command: String,
    pub after: String,
}

impl Needs {
    /// All of it, the command as code.
    pub fn said(&self) -> String {
        format!(
            "{} {} `{}` {}",
            self.what, self.lead, self.command, self.after
        )
    }
}

/// Said when an agent's command line isn't signed in, with how to sign it
/// in: the check waits till it is.
pub fn sign_in_first(r: &Recipe) -> Needs {
    Needs {
        what: format!(
            "{}’s command line isn’t signed in on this computer.",
            r.agent.shown()
        ),
        lead: "Run".into(),
        command: r.sign_in_with.to_string(),
        after: "in a terminal and sign in, then check again.".into(),
    }
}

/// Said when an agent's command isn't anywhere a run would find it.
pub fn install_first(r: &Recipe) -> Needs {
    Needs {
        what: format!("kelve can’t find {}’s command line.", r.agent.shown()),
        lead: "Install it, or put".into(),
        command: r.bin.to_string(),
        after: "on your PATH in your shell profile, then check again.".into(),
    }
}

/// What "the model my agent uses" is kept as, in the person's settings.
pub const OWN_MODEL: &str = "own";

/// The model an agent's check runs use, of those kelve offers for it, by
/// what its command takes and as people name it, as the person chose
/// (`chosen`: one of them, `OWN_MODEL`, or nothing yet, or another agent's):
/// the agent's own balanced one unless they chose. None for the model the
/// agent uses itself, which no run is told.
pub fn model(r: &Recipe, chosen: &str) -> Option<(&'static str, &'static str)> {
    if chosen == OWN_MODEL {
        return None;
    }
    let of = |id: &str| r.models.iter().find(|(m, _)| *m == id).copied();
    of(chosen).or_else(|| r.default_model.and_then(of))
}

/// A model as people name it, of any family: as kelve offers it for
/// checks, else as its ID reads ("Sonnet 5.6" for `claude-sonnet-5-6`,
/// "GPT-5.5" for `gpt-5.5`), or as the agent itself said it.
pub fn model_name(id: &str) -> String {
    // Already a name, as Cursor reports its model: said as it is.
    if id.contains(' ') || id.chars().any(char::is_uppercase) {
        return id.to_string();
    }
    RECIPES
        .iter()
        .flat_map(|r| r.models.iter())
        .find(|(m, _)| *m == id)
        .map_or_else(|| crate::hosted::model_said(id), |(_, n)| (*n).to_string())
}

/// What a verdict says of what it was checked with, quietly: the agent,
/// and the model when kelve chose it, by its ID.
pub fn checked_with(agent: Agent, model: Option<&str>) -> String {
    match model {
        Some(id) => format!("Checked with {} on {}", agent.shown(), model_name(id)),
        None => format!("Checked with {}", agent.shown()),
    }
}

/// How an agent is run for a check: none for one that can't be run
/// headless.
pub fn recipe(agent: Agent) -> Option<Recipe> {
    RECIPES.into_iter().find(|r| r.agent == agent)
}

/// The agents a check can run in, by name.
pub fn agents() -> Vec<&'static str> {
    RECIPES.iter().map(|r| r.agent.name()).collect()
}

/// The system kelve runs on, as far as a run's sandbox cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    MacOs,
    Linux,
    Windows,
}

impl Os {
    /// The one this kelve was built for.
    pub fn this() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else {
            Os::Linux
        }
    }
}

/// Whether kelve can start this agent's runs here, inside its own sandbox:
/// why not, in a sentence that says what to do, for one with no sandbox on
/// this system. An agent with no sandbox anywhere runs held to the
/// project's own build and tests (`confined_note`), never loose.
pub fn runnable(r: &Recipe, os: Os) -> Result<(), String> {
    if os == Os::Windows && r.sandbox.is_some() && !r.windows {
        return Err(format!(
            "{} has no sandbox on Windows, so kelve doesn’t start it for checks there: a run never goes without one. To check your skills, run kelve and {} in WSL.",
            r.agent.shown(),
            r.agent.shown()
        ));
    }
    Ok(())
}

/// A path, quoted for a POSIX shell.
pub fn quote(path: &str) -> String {
    format!("'{}'", path.replace('\'', "'\\''"))
}

/// Where a run lives: every path is in kelve's own folder for runs, named
/// at random, the same way for both runs of a pair, so nothing in a path
/// says which had the part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Place {
    /// The run's name: `r-` and random letters.
    pub run: String,
    /// kelve's folder for runs, that this one is in.
    pub runs: String,
    pub folder: String,
    /// The fresh copy the agent works in.
    pub work: String,
    /// A temporary home, made only when a check can't run on the agent as
    /// it is.
    pub home: String,
    /// The request, as a file.
    pub request: String,
}

impl Place {
    pub fn new(runs: &str, run: &str) -> Place {
        let runs = runs.trim_end_matches('/');
        let folder = format!("{runs}/{run}");
        Place {
            run: run.to_string(),
            runs: runs.to_string(),
            work: format!("{folder}/work"),
            home: format!("{folder}/home"),
            request: format!("{folder}/request.md"),
            folder,
        }
    }

    pub fn transcript(&self) -> String {
        format!("{}/transcript.jsonl", self.folder)
    }

    /// How the build and the tests went, as the run's last step wrote it in
    /// its copy (`sandbox::GUARDS`): read, then taken away before its change
    /// is.
    pub fn guards(&self) -> String {
        format!("{}/{}", self.work, sandbox::GUARDS)
    }

    /// For a judge: the question, as a file, and its answer.
    pub fn prompt(&self) -> String {
        format!("{}/prompt.md", self.folder)
    }

    /// The script that starts the run, inside its agent's sandbox.
    pub fn script(&self) -> String {
        format!("{}/{}", self.folder, sandbox::SCRIPT)
    }

    /// The agent's settings for the run alone, where it takes them as a
    /// file: Claude Code's and Droid's sandbox.
    pub fn settings(&self) -> String {
        format!("{}/sandbox.json", self.folder)
    }

    /// The run's own temporary folder.
    pub fn tmp(&self) -> String {
        format!("{}/tmp", self.folder)
    }

    /// For a judge: what it answered.
    pub fn answer(&self) -> String {
        format!("{}/answer.txt", self.folder)
    }

    /// What kelve's hook gives in the run, where it gives the part
    /// (`Pushed`).
    pub fn pushed(&self) -> String {
        format!("{}/{PUSHED}", self.folder)
    }

    /// The sessions kelve's hook gave the run's part to, in its temporary
    /// folder, which the run's sandbox lets it write: none, if it never did.
    pub fn gave(&self) -> String {
        format!("{}/{GAVE}", self.tmp())
    }

    /// The records kelve's hook gave each session of the run, in its
    /// temporary folder, when the run is given records.
    pub fn gave_records(&self) -> String {
        format!("{}/{GAVE_RECORDS}", self.tmp())
    }
}

/// The file in a run's folder kelve's hook reads (`Place::pushed`).
pub const PUSHED: &str = "kelve-hook.json";
/// The file in a run's temporary folder kelve's hook keeps what it gave in.
pub const GAVE: &str = "kelve-gave.json";
/// The file in a run's temporary folder kelve's hook keeps the records it
/// gave each session in, when the run is given records.
pub const GAVE_RECORDS: &str = "kelve-gave-records.json";

/// The name the part goes by, as a skill of its own in the run with it: the
/// skill's name and the part's heading, as the format allows a name. Never
/// the skill's own name: an agent reading the person's skill of that name
/// first (Claude Code's personal skills win over a project's) would never
/// read it.
pub fn part_name(skill: &str, heading: &str) -> String {
    let mut slug = String::new();
    for c in normalise(heading).chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    let slug = if slug.is_empty() { "part" } else { slug };
    let name: String = format!("{skill}-{slug}").chars().take(MOST_NAME).collect();
    name.trim_end_matches('-').to_string()
}

/// What the run with the part gets in its copy of the project, and the run
/// without it doesn't: the file, from the copy's root, and its text, added
/// to what's there when `append`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Addition {
    pub path: String,
    pub text: String,
    pub append: bool,
    /// The skill it's read as, when it's one: whether a run loaded it says
    /// whether the part reached it.
    pub name: Option<String>,
}

/// The part with this heading of the skill `text`, as the run with it gets
/// it: a skill of its own in the agent's project skills folder, with the
/// skill's description, so the agent reads it when it would read the
/// skill; or, for an agent with none, a section of `AGENTS.md`. None when
/// the skill has no such part.
pub fn addition(r: &Recipe, skill: &str, text: &str, heading: &str) -> Option<Addition> {
    let parsed = Skill::parse(text);
    let part = parsed.part(heading)?;
    let title = parsed.title().unwrap_or_else(|| skill.to_string());
    let section = part.section.as_deref().filter(|s| !s.trim().is_empty());
    Some(match r.project {
        Some(folder) => {
            let name = part_name(skill, heading);
            let description = parsed
                .description()
                .filter(|d| !d.trim().is_empty())
                .unwrap_or_else(|| format!("Use whenever the {skill} skill applies."));
            let under = section.map(|s| format!("## {s}\n\n")).unwrap_or_default();
            Addition {
                path: format!("{folder}/{name}/SKILL.md"),
                text: format!(
                    "---\nname: {}\ndescription: {}\n---\n\n# {title}\n\n{under}{}\n",
                    crate::md::quote(&name),
                    crate::md::quote(description.trim()),
                    part.markdown
                ),
                append: false,
                name: Some(name),
            }
        }
        None => {
            let lead = match section {
                Some(s) => format!("## {title}: {s}"),
                None => format!("## {title}"),
            };
            Addition {
                path: "AGENTS.md".into(),
                text: format!("{lead}\n\n{}\n", part.markdown),
                append: true,
                name: None,
            }
        }
    })
}

/// What a run is set up with, beside its copy: what kelve worked out of
/// the copy, and what it cloned in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setting {
    /// The project's own build and test commands, for an allow-list.
    pub commands: Vec<String>,
    /// The caches the run reads and fills, each a clone of the person's,
    /// in `cache`.
    pub caches: Vec<Cache>,
    /// Where those are: the task's base's, shared by the runs on it, so a
    /// build warm in the base stays warm in each run (Cargo knows a build by
    /// where its sources are), and the person's own are never written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<String>,
    /// The folders at the copy's root cloned in from the warm build.
    pub warm: Vec<String>,
    /// The model the run is told to use, by its ID, the same in both runs
    /// of a pair: none for the model the agent uses itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// The folders a run may write beside its copy, as its sandbox is told:
/// the caches it fills, and its own temporary folder.
fn writes(place: &Place, setting: &Setting) -> Vec<String> {
    setting.cache.iter().cloned().chain([place.tmp()]).collect()
}

/// The headless command that runs the agent in `place`, reading the prompt
/// from `input`, writing what it does to `out`: as its own agent, the
/// person's as it is, or in the temporary home when `apart`; inside its own
/// sandbox, as kelve sets it for this run.
fn command(
    r: &Recipe,
    place: &Place,
    input: &str,
    out: &str,
    judge: bool,
    apart: bool,
    setting: &Setting,
) -> String {
    let home = quote(&place.home);
    let mut env = Vec::new();
    if apart {
        env.push(format!("HOME={home}"));
        env.push(format!("XDG_CONFIG_HOME={home}/.config"));
        if let Some((var, dir)) = r.config {
            env.push(if dir.is_empty() {
                format!("{var}={home}")
            } else {
                format!("{var}={home}/{dir}")
            });
        }
    }
    if !judge {
        // So kelve's hook knows it's in this run, and reads what it gives
        // from the run's folder, never reaching kelve.
        env.push(format!("{RUN_VAR}={}", quote(&place.folder)));
    }
    if r.agent == Agent::Claude {
        // A run's memory would be of a folder that's gone once it's read.
        env.push("CLAUDE_CODE_DISABLE_AUTO_MEMORY=1".into());
    }
    let ask = format!("\"$(cat {})\"", quote(input));
    // The token kelve keeps for Claude Code's runs in a temporary home,
    // when it's there.
    let token = if r.agent == Agent::Claude && apart {
        let file = quote(&format!("{}/{TOKEN_FILE}", place.folder));
        format!("if [ -s {file} ]; then export CLAUDE_CODE_OAUTH_TOKEN=\"$(cat {file})\"; fi\n")
    } else {
        String::new()
    };
    // The model the run is told to use, the same in both runs of a pair and
    // for its judge, and its effort, each by the agent's own flag.
    let flag = |flag: &str, value: Option<&str>| {
        value
            .map(|v| format!(" {}", quote(&format!("{flag}={v}"))))
            .unwrap_or_default()
    };
    let model = flag(r.model_flag, setting.model.as_deref());
    let effort = match r.effort_flag {
        Some(f) => flag(f, r.effort),
        None => String::new(),
    };
    // The caches it fills, where its sandbox takes a folder to write.
    let caches = match (r.caches_flag, setting.cache.as_deref()) {
        (Some(flag), Some(cache)) => format!(" {flag} {}", quote(cache)),
        _ => String::new(),
    };
    // What an allow-list lets a run's shell do: the project's own build and
    // tests, and writing files.
    let mut tools = vec!["write".to_string()];
    tools.extend(setting.commands.iter().map(|c| format!("shell({c})")));
    let run = (if judge { r.judge } else { r.run })
        .replace("{model}", &model)
        .replace("{effort}", &effort)
        .replace("{caches}", &caches)
        .replace("{turns}", &MOST_TURNS.to_string())
        .replace("{settings}", &quote(&place.settings()))
        .replace("{work}", &quote(&place.work))
        .replace("{allowed}", &quote(&tools.join(", ")))
        .replace("{ask}", &ask);
    let work = quote(&place.work);
    // The run's own temporary folder and caches, which its sandbox lets it
    // write: the shared caches are only read.
    let mut own = String::new();
    if r.own_caches && !judge {
        let tmp = quote(&place.tmp());
        own.push_str(&format!("mkdir -p {tmp}\nexport TMPDIR={tmp}\n"));
        if let Some(cache) = &setting.cache {
            for c in &setting.caches {
                own.push_str(&format!(
                    "export {}={}\n",
                    c.var(),
                    quote(&format!("{cache}/{}", c.name()))
                ));
            }
        }
    }
    let env: String = env.iter().map(|e| format!("{e} ")).collect();
    format!(
        "cd {work} || exit 1\n{own}{token}env -u CLAUDECODE {env}{run} > {} 2> {}\n",
        quote(out),
        quote(&format!("{}/stderr.txt", place.folder)),
    )
}

/// The script in a run's folder that starts it: kelve starts it, as the
/// person, in a process group of its own.
pub fn script(r: &Recipe, place: &Place, apart: bool, setting: &Setting) -> String {
    let how = match r.sandbox {
        Some(s) => format!("{}, inside {s}", r.agent.shown()),
        None => format!(
            "{}, which has no sandbox: it may run only the project's own build and tests",
            r.agent.shown()
        ),
    };
    format!(
        "#!/bin/sh\n# kelve's check run {}: {how}. Written and started by kelve.\n{} > /dev/null 2>&1 || exit 1\n{}",
        place.run,
        setup(place, setting),
        command(
            r,
            place,
            &place.request,
            &place.transcript(),
            false,
            apart,
            setting
        )
    )
}

/// The script in a judge's folder: a fresh session of the person's agent,
/// in an empty folder, that only reads, inside its sandbox where it takes
/// one for reading (Claude Code's judge has only its Read tool), reading the
/// question and answering in a word.
pub fn judge_script(r: &Recipe, place: &Place, model: Option<&str>) -> String {
    let setting = Setting {
        model: model.map(str::to_string),
        ..Setting::default()
    };
    format!(
        "#!/bin/sh\n# kelve's blind judge {}: a fresh session of {}, that only reads. Written and started by kelve.\n{}",
        place.run,
        r.agent.shown(),
        command(
            r,
            place,
            &place.prompt(),
            &place.answer(),
            true,
            false,
            &setting
        )
    )
}

/// The files kelve writes for a run beside its copy, each with its text:
/// the agent's settings for the run, where it takes them as a file.
pub fn files(r: &Recipe, place: &Place, setting: &Setting) -> Vec<(String, String)> {
    let settings = match r.agent {
        Agent::Claude => sandbox::claude_settings(&writes(place, setting)),
        Agent::Droid => sandbox::droid_settings(&writes(place, setting)),
        _ => return Vec::new(),
    };
    vec![(
        place.settings(),
        serde_json::to_string_pretty(&settings).unwrap_or_default(),
    )]
}

/// The files kelve writes into a run's copy for its agent, the same in both
/// runs of a pair, by path from the copy's root: where an agent reads its
/// sandbox or its permissions only from the project.
pub fn in_copy(r: &Recipe, place: &Place, setting: &Setting) -> Vec<(String, String)> {
    let (path, value) = match r.agent {
        Agent::Cursor => (
            ".cursor/sandbox.json",
            sandbox::cursor_sandbox(&writes(place, setting)),
        ),
        Agent::Augment => (
            ".augment/settings.local.json",
            sandbox::augment_permissions(&setting.commands),
        ),
        _ => return Vec::new(),
    };
    vec![(
        path.to_string(),
        format!(
            "{}\n",
            serde_json::to_string_pretty(&value).unwrap_or_default()
        ),
    )]
}

/// How a run is confined, as its spec says it plainly: by the agent's own
/// sandbox, or by an allow-list; what it may write, reach and run.
pub fn confinement(r: &Recipe, place: &Place, setting: &Setting) -> Value {
    let commands = if r.allow_list {
        json!(setting.commands)
    } else {
        json!("any, inside the sandbox")
    };
    match r.sandbox {
        Some(by) => {
            let mut writes = vec![place.work.clone()];
            if r.own_caches {
                writes.extend(self::writes(place, setting));
            }
            json!({
                "by": by,
                "writes": writes,
                "network": if r.registries { json!(sandbox::REGISTRIES) } else { json!("open") },
                "commands": commands,
            })
        }
        None => json!({
            "by": "an allow-list",
            "why": format!("{} has no sandbox.", r.agent.shown()),
            "writes": "not limited",
            "network": "not limited",
            "commands": commands,
        }),
    }
}

/// What a check's verdict says of how its runs were confined, where it
/// matters: only for an agent with no sandbox, whose runs could run nothing
/// but the project's own build and tests.
pub fn confined_note(r: &Recipe) -> Option<String> {
    r.sandbox.is_none().then(|| {
        format!(
            "Its runs could run only the project’s own build and tests: {} has no sandbox.",
            r.agent.shown()
        )
    })
}

/// How a check's runs are kept apart, as a spec says it: on the person's
/// own agent, or, when `apart` says why, in a temporary home.
fn isolation(r: &Recipe, apart: Option<&str>) -> Value {
    match apart {
        None => json!({ "agent": "yours", "repo": "single-commit" }),
        Some(why) => json!({
            "agent": "a temporary home",
            "why": why,
            "repo": "single-commit",
            "signIn": r.sign_in,
        }),
    }
}

/// What makes a run's copy a repository of one commit, before its agent
/// starts: run by its script, with no hooks and no signing, so nothing the
/// person's git does runs in it. The warm build's output never goes into
/// that commit.
pub fn setup(place: &Place, setting: &Setting) -> String {
    let work = quote(&place.work);
    let exclude = if setting.warm.is_empty() {
        String::new()
    } else {
        let lines: Vec<String> = setting.warm.iter().map(|w| format!("/{w}")).collect();
        format!(
            " && printf '%s\\n' {} >> .git/info/exclude",
            lines.iter().map(|l| quote(l)).collect::<Vec<_>>().join(" ")
        )
    };
    format!(
        "cd {work} && git init -q{exclude} && git add -A && git -c core.hooksPath=/dev/null -c user.name=kelve -c user.email=check@kelve.invalid -c commit.gpgsign=false commit -qm start"
    )
}

/// A run's spec, as kelve writes it beside the run (`spec.json`), to say
/// plainly how it was set up and confined: the same for both runs of a
/// pair, but for their names and folders. `apart` says why the check runs
/// in a temporary home, when it does.
pub fn spec(
    r: &Recipe,
    place: &Place,
    start: &str,
    apart: Option<&str>,
    setting: &Setting,
) -> Value {
    let setup = vec![setup(place, setting)];
    let mut spec = json!({
        "spec": SPEC,
        "run": place.run,
        "agent": r.agent.name(),
        "folder": place.folder,
        "work": place.work,
        "task": { "request": place.request, "start": start },
        "isolation": isolation(r, apart),
        "sandbox": confinement(r, place, setting),
        "setup": setup,
        "command": place.script(),
        "limits": { "timeoutSeconds": TIMEOUT_S, "maxTurns": MOST_TURNS },
        "outputs": {
            "transcript": place.transcript(),
            "guards": place.guards(),
            "guardsShape": { "build": "passed | failed | none", "tests": "passed | failed | none" },
        },
    });
    if !setting.warm.is_empty() {
        spec["warm"] = json!(setting.warm);
    }
    if let Some(model) = &setting.model {
        spec["model"] = json!(model);
    }
    if apart.is_some() {
        spec["home"] = json!(place.home);
    }
    spec
}

/// What a run's transcript shows: whether it loaded the skill, the tokens
/// it used, and the commands it ran.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Transcript {
    pub loaded: Option<bool>,
    pub tokens: Option<u64>,
    pub commands: Vec<String>,
    /// It ended because the agent couldn't sign in from the run's home.
    pub signed_out: bool,
    /// The model the run used, as the agent itself reports it: the first
    /// event that names one (Claude Code's, Gemini CLI's and Cursor's
    /// `init`, Qwen Code's `session_start`), by its ID, or, from Cursor, as
    /// people name it. None from an agent that reports none, as Codex.
    pub model: Option<String>,
}

/// What an agent says when it can't sign in: Claude Code's "Invalid API
/// key · Please run /login", "Not logged in", a token that's turned away;
/// and, from their source and docs (10 November 2026), Gemini CLI's
/// (`validateNonInteractiveAuth`, `auth.ts`, `oauth2.ts`), Qwen Code's
/// (`validateNonInteractiveAuth`), Copilot CLI's and Cursor's, as their
/// troubleshooting pages name them. Codex is asked before a run
/// (`Probe::Codex`), and a run of it that isn't signed in is reported to
/// end on the API's "401 Unauthorized"; Droid and Auggie document none.
const SIGNED_OUT: [&str; 13] = [
    "please run /login",
    "not logged in",
    "invalid api key",
    "invalid bearer token",
    "oauth token has expired",
    "authentication_error",
    "please set an auth method",
    "you must specify the gemini_api_key",
    "manual authorization is required",
    "no auth type is selected",
    "no authentication information found",
    "not authenticated",
    "401 unauthorized",
];

/// Whether what an agent wrote says it couldn't sign in.
pub fn signed_out(text: &str) -> bool {
    let lower = text.to_lowercase();
    SIGNED_OUT.iter().any(|s| lower.contains(s))
}

/// Reads a transcript, one JSON event a line, as each agent writes its own
/// (§6 of research/checks-review-method.md): a skill loaded is a tool call
/// to `Skill` or `activate_skill` naming it, or a read of its `SKILL.md`;
/// tokens are the final result's usage, or the turns' added up; commands
/// are every `command` a tool was given. Lines that aren't JSON are passed
/// over.
pub fn read_transcript(text: &str, skill: &str) -> Transcript {
    let mut t = Transcript::default();
    let mut any = false;
    let mut loaded = false;
    let (mut summed, mut last): (u64, Option<u64>) = (0, None);
    let path = format!("skills/{skill}/SKILL.md");
    for line in text.lines() {
        let Ok(event) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        any = true;
        visit(&event, &mut |key, v| match (key, v) {
            ("command", Value::String(c)) => t.commands.push(c.chars().take(500).collect()),
            ("command", Value::Array(parts)) => t.commands.push(
                parts
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
            ("model", Value::String(m)) if t.model.is_none() && reported(m) => {
                t.model = Some(m.trim().to_string());
            }
            _ => {}
        });
        if names_skill(&event, skill) || line.contains(&path) {
            loaded = true;
        }
        let usage = |u: &Value| -> Option<u64> {
            let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
            let total = n("input_tokens") + n("output_tokens") + n("cache_creation_input_tokens");
            (total > 0)
                .then_some(total)
                .or_else(|| u.get("total_tokens").and_then(Value::as_u64))
        };
        if event["type"] == "result" {
            if event["is_error"] == true && signed_out(&event.to_string()) {
                t.signed_out = true;
            }
            if let Some(u) = event.get("usage").and_then(usage) {
                last = Some(u);
            } else if let Some(n) = event.pointer("/stats/total_tokens").and_then(Value::as_u64) {
                last = Some(n);
            }
        } else if let Some(u) = event.get("usage").and_then(usage) {
            summed += u;
        }
    }
    if any {
        t.loaded = Some(loaded);
        t.tokens = last.or((summed > 0).then_some(summed));
    }
    t
}

/// Whether a model's ID is one a run can be told, and kelve keeps: short,
/// and of the letters, digits and marks model IDs are written in.
pub fn model_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-:/[]".contains(c))
}

/// Whether what an agent reported as its model is something to keep and
/// show: a short line of plain text.
fn reported(model: &str) -> bool {
    let m = model.trim();
    !m.is_empty() && m.chars().count() <= 100 && !m.chars().any(char::is_control)
}

/// Calls `f` with every key and value in a JSON value, however deep.
fn visit(v: &Value, f: &mut impl FnMut(&str, &Value)) {
    match v {
        Value::Object(map) => {
            for (k, x) in map {
                f(k, x);
                visit(x, f);
            }
        }
        Value::Array(xs) => xs.iter().for_each(|x| visit(x, f)),
        _ => {}
    }
}

/// Whether an event holds a tool call that loads `skill`: an object naming
/// `Skill`, `skill` or `activate_skill`, with the skill's name in it.
fn names_skill(v: &Value, skill: &str) -> bool {
    match v {
        Value::Object(map) => {
            let tool = ["name", "tool_name", "toolName"].iter().any(|k| {
                map.get(*k)
                    .and_then(Value::as_str)
                    .is_some_and(|n| matches!(n, "Skill" | "skill" | "activate_skill"))
            });
            if tool && v.to_string().contains(&format!("\"{skill}\"")) {
                return true;
            }
            map.values().any(|x| names_skill(x, skill))
        }
        Value::Array(xs) => xs.iter().any(|x| names_skill(x, skill)),
        _ => false,
    }
}

/// What the agent says of a run's build and tests, as it ran them in the
/// run's copy: whether the change broke either. Anything but `failed` is
/// not broken: a project with no tests breaks none.
pub fn broke(guards: &Value) -> bool {
    ["build", "tests"]
        .iter()
        .any(|k| guards.get(*k).and_then(Value::as_str) == Some("failed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_headless_agent_has_a_recipe_and_a_project_skills_folder() {
        for name in [
            "claude", "codex", "gemini", "qwen", "copilot", "droid", "augment", "cursor",
        ] {
            let r = recipe(Agent::parse(name).unwrap()).unwrap();
            assert!(r.project.is_some(), "{name}");
            assert!(!r.personal.is_empty(), "{name}");
        }
        assert!(recipe(Agent::Kiro).is_none());
        assert_eq!(
            recipe(Agent::Copilot).unwrap().project,
            Some(".github/skills")
        );
    }

    fn rust_setting() -> Setting {
        Setting {
            commands: vec!["cargo check".into(), "cargo test".into()],
            caches: vec![Cache::Cargo],
            cache: Some("/k/runs/b-1/cache".into()),
            warm: vec!["target".into()],
            model: Some("claude-sonnet-5-5".into()),
        }
    }

    #[test]
    fn a_spec_runs_the_persons_own_agent_in_its_sandbox_in_its_copy_and_names_no_arm() {
        let place = Place::new("/k/runs", "r-ab12cd");
        let claude = recipe(Agent::Claude).unwrap();
        let setting = rust_setting();
        let spec = spec(&claude, &place, "8fff36a", None, &setting);
        // kelve starts the run's own script.
        assert_eq!(spec["command"], "/k/runs/r-ab12cd/run.sh");
        let script = script(&claude, &place, false, &setting);
        // Their own home, sign-in and settings, inside Claude Code's sandbox
        // as kelve sets it for this run alone, with caches of its own.
        assert_eq!(
            script,
            "#!/bin/sh\n# kelve's check run r-ab12cd: Claude Code, inside Claude Code’s sandbox. Written and started by kelve.\ncd '/k/runs/r-ab12cd/work' && git init -q && printf '%s\\n' '/target' >> .git/info/exclude && git add -A && git -c core.hooksPath=/dev/null -c user.name=kelve -c user.email=check@kelve.invalid -c commit.gpgsign=false commit -qm start > /dev/null 2>&1 || exit 1\ncd '/k/runs/r-ab12cd/work' || exit 1\nmkdir -p '/k/runs/r-ab12cd/tmp'\nexport TMPDIR='/k/runs/r-ab12cd/tmp'\nexport CARGO_HOME='/k/runs/b-1/cache/cargo'\nenv -u CLAUDECODE KELVE_CHECK_RUN='/k/runs/r-ab12cd' CLAUDE_CODE_DISABLE_AUTO_MEMORY=1 claude '--model=claude-sonnet-5-5' -p \"$(cat '/k/runs/r-ab12cd/request.md')\" --output-format stream-json --verbose --settings '/k/runs/r-ab12cd/sandbox.json' --permission-mode acceptEdits --permission-prompts none --allowedTools Read,Edit,Write,Glob,Grep,Skill --disallowedTools WebFetch,WebSearch --max-turns 80 > '/k/runs/r-ab12cd/transcript.jsonl' 2> '/k/runs/r-ab12cd/stderr.txt'\n"
        );
        // Bash is never allowed outright: only inside the sandbox.
        assert!(!script.contains("Bash,"));
        let files = files(&claude, &place, &setting);
        assert_eq!(files[0].0, "/k/runs/r-ab12cd/sandbox.json");
        let settings: Value = serde_json::from_str(&files[0].1).unwrap();
        assert_eq!(settings["sandbox"]["enabled"], true);
        assert_eq!(
            settings["sandbox"]["filesystem"]["allowWrite"],
            json!(["/k/runs/b-1/cache", "/k/runs/r-ab12cd/tmp"])
        );
        assert_eq!(spec["sandbox"]["by"], "Claude Code’s sandbox");
        assert_eq!(spec["sandbox"]["network"][0], "crates.io");
        assert_eq!(spec["sandbox"]["commands"], "any, inside the sandbox");
        assert_eq!(spec["isolation"]["agent"], "yours");
        assert_eq!(spec["warm"], json!(["target"]));
        assert_eq!(spec["model"], "claude-sonnet-5-5");
        assert!(spec.get("home").is_none());
        let setup = spec["setup"][0].as_str().unwrap();
        assert!(setup.contains(
            "git init -q && printf '%s\\n' '/target' >> .git/info/exclude && git add -A"
        ));
        let text = format!("{spec}{script}");
        for never in ["security", "keychain", "credentials", "auth.json", " HOME="] {
            assert!(!text.contains(never), "{never}");
        }
        for arm in ["with", "without", "part"] {
            assert!(!text.contains(&format!("\"{arm}\"")), "{arm}");
        }
        assert_eq!(confined_note(&claude), None);

        // Every agent's run is its own command, in the copy, as it is,
        // inside its sandbox, or held to the project's build and tests.
        for name in agents() {
            let r = recipe(Agent::parse(name).unwrap()).unwrap();
            let c = super::script(&r, &place, false, &setting);
            assert!(
                c.contains("\ncd '/k/runs/r-ab12cd/work' || exit 1\n"),
                "{c}"
            );
            assert!(c.contains(&format!(" {} ", r.bin)), "{c}");
            // Told its model, by the agent's own flag, before anything else
            // it's given; and told none when it's the agent's own.
            assert_eq!(c.matches(" '--model=claude-sonnet-5-5' ").count(), 1, "{c}");
            let own = Setting {
                model: None,
                ..setting.clone()
            };
            assert!(!super::script(&r, &place, false, &own).contains("--model"));
            let judge = judge_script(&r, &place, Some("claude-sonnet-5-5"));
            assert_eq!(judge.matches(" '--model=claude-sonnet-5-5' ").count(), 1);
            assert!(!judge_script(&r, &place, None).contains("--model"));
            assert!(!c.contains(" HOME="), "{c}");
            assert!(!c.contains("--allow-all-tools"), "{c}");
            assert!(!c.contains("dangerously"), "{c}");
            for off in [
                "--no-rules",
                "--no-extensions",
                "--disable-builtin-mcps",
                "--strict-mcp-config",
            ] {
                assert!(!c.contains(off), "{off} in {c}");
            }
            let s = super::spec(&r, &place, "8fff36a", None, &setting);
            assert_eq!(s["command"], "/k/runs/r-ab12cd/run.sh");
            assert!(s["sandbox"]["by"].is_string(), "{name}");
            // Its own caches only where its sandbox can let it write them.
            assert_eq!(c.contains("export CARGO_HOME="), r.own_caches, "{name}");
        }
        let flags = |a: Agent| super::script(&recipe(a).unwrap(), &place, false, &setting);
        assert!(flags(Agent::Codex).contains(
            "codex exec '--model=claude-sonnet-5-5' --json --sandbox workspace-write --add-dir '/k/runs/b-1/cache' -c sandbox_workspace_write.network_access=true"
        ));
        assert!(flags(Agent::Gemini).contains("gemini '--model=claude-sonnet-5-5' --sandbox -p "));
        assert!(flags(Agent::Qwen).contains("qwen '--model=claude-sonnet-5-5' --sandbox -p "));
        assert!(flags(Agent::Copilot).contains(
            "--sandbox --no-ask-user --output-format json --allow-tool 'write, shell(cargo check), shell(cargo test)'"
        ));
        assert!(
            flags(Agent::Droid).contains(
                "droid exec '--model=claude-sonnet-5-5' --auto medium --settings '/k/runs/r-ab12cd/sandbox.json'"
            )
        );
        assert!(flags(Agent::Cursor).contains("--sandbox enabled"));
        // Cursor's sandbox and Augment's allow-list go in the copy, the
        // same in both runs.
        let cursor = in_copy(&recipe(Agent::Cursor).unwrap(), &place, &setting);
        assert_eq!(cursor[0].0, ".cursor/sandbox.json");
        let augment = recipe(Agent::Augment).unwrap();
        let rules = in_copy(&augment, &place, &setting);
        assert_eq!(rules[0].0, ".augment/settings.local.json");
        assert!(rules[0].1.contains("^(cargo check|cargo test)(\\\\s|$)"));
        let s = super::spec(&augment, &place, "8fff36a", None, &setting);
        assert_eq!(s["sandbox"]["by"], "an allow-list");
        assert_eq!(
            s["sandbox"]["commands"],
            json!(["cargo check", "cargo test"])
        );
        assert_eq!(
            confined_note(&augment).as_deref(),
            Some(
                "Its runs could run only the project’s own build and tests: Augment has no sandbox."
            )
        );

        // Apart, in a temporary home, said plainly, with what it signs in
        // with, and the token kelve keeps for Claude Code when there's one.
        let apart = super::spec(&claude, &place, "8fff36a", Some("Its own copy."), &setting);
        let command = super::script(&claude, &place, true, &setting);
        assert!(command.contains(
            "\nif [ -s '/k/runs/r-ab12cd/sign-in' ]; then export CLAUDE_CODE_OAUTH_TOKEN="
        ));
        assert!(command.contains("HOME='/k/runs/r-ab12cd/home'"));
        assert!(command.contains("CLAUDE_CONFIG_DIR='/k/runs/r-ab12cd/home'/.claude"));
        assert_eq!(apart["home"], "/k/runs/r-ab12cd/home");
        assert_eq!(apart["isolation"]["agent"], "a temporary home");
        assert_eq!(apart["isolation"]["why"], "Its own copy.");
        assert_eq!(
            apart["isolation"]["signIn"],
            json!(["CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY"])
        );
        assert!(!apart.to_string().contains("security"));
        // A judge is a fresh session of the person's own agent, that only
        // reads, in an empty folder, inside its sandbox where it takes one.
        let j = judge_script(&claude, &place, None);
        assert!(j.contains("claude -p \"$(cat '/k/runs/r-ab12cd/prompt.md')\""));
        assert!(j.contains("--tools Read"));
        assert!(j.contains("> '/k/runs/r-ab12cd/answer.txt'"));
        assert!(!j.contains("HOME=") && !j.contains("TMPDIR"));
        for a in [Agent::Gemini, Agent::Qwen, Agent::Copilot, Agent::Cursor] {
            assert!(
                judge_script(&recipe(a).unwrap(), &place, None).contains(" --sandbox"),
                "{a:?}"
            );
        }
        assert!(
            judge_script(&recipe(Agent::Codex).unwrap(), &place, None)
                .contains("--sandbox read-only")
        );
        // A path with a quote in it stays one argument.
        assert_eq!(quote("/a'b"), "'/a'\\''b'");
    }

    #[test]
    fn an_agent_with_no_sandbox_on_windows_isnt_started_there_and_says_so() {
        for name in agents() {
            let r = recipe(Agent::parse(name).unwrap()).unwrap();
            assert_eq!(runnable(&r, Os::MacOs), Ok(()), "{name}");
            assert_eq!(runnable(&r, Os::Linux), Ok(()), "{name}");
        }
        let on_windows = |a: Agent| runnable(&recipe(a).unwrap(), Os::Windows);
        for a in [Agent::Codex, Agent::Gemini, Agent::Qwen, Agent::Copilot] {
            assert_eq!(on_windows(a), Ok(()), "{a:?}");
        }
        assert_eq!(
            on_windows(Agent::Claude).unwrap_err(),
            "Claude Code has no sandbox on Windows, so kelve doesn’t start it for checks there: a run never goes without one. To check your skills, run kelve and Claude Code in WSL."
        );
        assert!(on_windows(Agent::Droid).is_err());
        assert!(on_windows(Agent::Cursor).is_err());
        // An agent with no sandbox anywhere runs held to the project's own
        // build and tests, said plainly, on every system.
        assert_eq!(on_windows(Agent::Augment), Ok(()));
        assert!(confined_note(&recipe(Agent::Augment).unwrap()).is_some());
    }

    const RUST: &str = "---\nname: rust\ndescription: Use when writing Rust.\n---\n\n# Rust\n\n## How you like it\n\n### Walking directories\n`walkdir` with `max_depth`.\n\n### Never unwrap\nReturn the error.\n";

    #[test]
    fn the_run_with_the_part_gets_it_in_the_agents_project_skills_folder_or_agents_md() {
        let claude = recipe(Agent::Claude).unwrap();
        let add = addition(&claude, "rust", RUST, "walking directories").unwrap();
        // A skill of its own, never the skill's own name: Claude Code reads
        // the person's own skill of that name before a project's.
        assert_eq!(add.name.as_deref(), Some("rust-walking-directories"));
        assert_eq!(add.path, ".claude/skills/rust-walking-directories/SKILL.md");
        assert!(!add.append);
        assert_eq!(
            add.text,
            "---\nname: rust-walking-directories\ndescription: Use when writing Rust.\n---\n\n# Rust\n\n## How you like it\n\n### Walking directories\n`walkdir` with `max_depth`.\n"
        );
        assert!(
            crate::skills::check(&add.text).is_empty(),
            "{:?}",
            crate::skills::check(&add.text)
        );
        assert!(!add.text.contains("Never unwrap"), "the part alone");
        let codex = recipe(Agent::Codex).unwrap();
        assert!(
            addition(&codex, "rust", RUST, "Walking directories")
                .unwrap()
                .path
                .starts_with(".agents/skills/")
        );
        // An agent with no project skills folder reads it in AGENTS.md.
        let none = Recipe {
            project: None,
            ..claude
        };
        let add = addition(&none, "rust", RUST, "Walking directories").unwrap();
        assert_eq!(add.path, "AGENTS.md");
        assert!(add.append);
        assert_eq!(add.name, None);
        assert_eq!(
            add.text,
            "## Rust: How you like it\n\n### Walking directories\n`walkdir` with `max_depth`.\n"
        );
        assert_eq!(addition(&claude, "rust", RUST, "Not a part"), None);
        // Names keep to the format, however long the heading.
        let long = part_name("rust", &"A very long heading about walking ".repeat(5));
        assert!(long.chars().count() <= MOST_NAME);
        assert_eq!(crate::skills::name_problem(&long), None);
        assert_eq!(
            part_name("rust", "“Errors” are one enum!"),
            "rust-errors-are-one-enum"
        );
    }

    #[test]
    fn a_transcript_says_whether_the_skill_loaded_its_tokens_and_its_commands() {
        let claude = r#"{"type":"system","subtype":"init","tools":["Bash","Skill"]}
{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Skill","input":{"skill":"rust"}}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"cargo test"}}],"usage":{"input_tokens":5,"output_tokens":5}}}
not json
{"type":"result","usage":{"input_tokens":1200,"output_tokens":300}}"#;
        let t = read_transcript(claude, "rust");
        assert_eq!(t.loaded, Some(true));
        assert_eq!(t.tokens, Some(1500));
        assert_eq!(t.commands, ["cargo test"]);
        assert_eq!(read_transcript(claude, "python").loaded, Some(false));

        // Codex: the skill read as a file, tokens turn by turn.
        let codex = r#"{"type":"item.completed","item":{"type":"command_execution","command":"cat /h/.agents/skills/rust/SKILL.md"}}
{"type":"turn.completed","usage":{"input_tokens":100,"output_tokens":20}}
{"type":"turn.completed","usage":{"input_tokens":50,"output_tokens":10}}"#;
        let t = read_transcript(codex, "rust");
        assert_eq!(t.loaded, Some(true));
        assert_eq!(t.tokens, Some(180));
        // Gemini's activate_skill.
        let gemini =
            r#"{"type":"tool_use","tool_name":"activate_skill","parameters":{"name":"rust"}}"#;
        assert_eq!(read_transcript(gemini, "rust").loaded, Some(true));
        // Nothing to read says nothing.
        assert_eq!(read_transcript("", "rust"), Transcript::default());
        // The model a run used, as its agent reports it, of any family.
        assert_eq!(read_transcript(claude, "rust").model, None);
        let init = r#"{"type":"system","subtype":"init","model":"claude-fable-5-2","tools":[]}
{"type":"assistant","message":{"model":"claude-other","content":[]}}"#;
        assert_eq!(
            read_transcript(init, "rust").model.as_deref(),
            Some("claude-fable-5-2")
        );
        // Qwen Code's first event, Gemini CLI's, and Cursor's, which says it
        // as people name it; Codex reports none.
        let qwen = r#"{"type":"system","subtype":"session_start","model":"qwen3-coder-plus"}"#;
        assert_eq!(
            read_transcript(qwen, "rust").model.as_deref(),
            Some("qwen3-coder-plus")
        );
        let gemini = r#"{"type":"init","session_id":"s","model":"gemini-3.5-flash"}"#;
        assert_eq!(
            read_transcript(gemini, "rust").model.as_deref(),
            Some("gemini-3.5-flash")
        );
        let cursor = r#"{"type":"system","subtype":"init","model":"GPT-5.6 Sol"}"#;
        assert_eq!(
            read_transcript(cursor, "rust").model.as_deref(),
            Some("GPT-5.6 Sol")
        );
        assert_eq!(read_transcript(codex, "rust").model, None);
        // Said as people name it, whatever the family.
        assert_eq!(model_name("gpt-5.5"), "GPT-5.5");
        assert_eq!(model_name("gpt-6.1-sol"), "GPT-6.1 Sol");
        assert_eq!(model_name("flash"), "Gemini Flash");
        assert_eq!(model_name("GPT-5.6 Sol"), "GPT-5.6 Sol");
        assert_eq!(model_name("qwen3-coder-plus"), "qwen3-coder-plus");
        assert!(model_id("gpt-6.1-sol") && !model_id("not a model; rm -rf"));
        // A run that couldn't sign in says so.
        let out =
            r#"{"type":"result","is_error":true,"result":"Invalid API key · Please run /login"}"#;
        assert!(read_transcript(out, "rust").signed_out);
        assert!(!read_transcript(claude, "rust").signed_out);
    }

    #[test]
    fn an_agent_is_asked_whether_its_signed_in_where_it_has_a_command_that_spends_nothing() {
        let claude = recipe(Agent::Claude).unwrap();
        let probe = claude.probe.unwrap();
        assert_eq!(probe.args(), ["auth", "status"]);
        // As Claude Code says it, with the account it names passed over.
        let yes = "{\n  \"loggedIn\": true,\n  \"authMethod\": \"claude.ai\",\n  \"email\": \"sam@example.com\"\n}\n";
        assert_eq!(probe.read(Some(0), yes), Some(true));
        let no = "{\"loggedIn\": false, \"authMethod\": \"none\"}";
        assert_eq!(probe.read(Some(1), no), Some(false));
        // One that says neither, as an older Claude Code would: its first
        // run says.
        assert_eq!(probe.read(Some(1), "error: unknown command 'auth'"), None);
        let codex = recipe(Agent::Codex).unwrap().probe.unwrap();
        assert_eq!(codex.args(), ["login", "status"]);
        assert_eq!(codex.read(Some(0), "Logged in using ChatGPT"), Some(true));
        assert_eq!(codex.read(Some(1), "Not logged in"), Some(false));
        assert_eq!(codex.read(Some(1), "Error checking login status: x"), None);
        assert_eq!(codex.read(Some(2), "error: unrecognized subcommand"), None);
        // The rest have no such command: their first run says so itself.
        for a in [
            Agent::Gemini,
            Agent::Qwen,
            Agent::Copilot,
            Agent::Droid,
            Agent::Augment,
            Agent::Cursor,
        ] {
            assert_eq!(recipe(a).unwrap().probe, None, "{a:?}");
        }
        for said in [
            "Not logged in · Please run /login",
            "Please set an Auth method in your /h/.gemini/settings.json or specify one of the following environment variables before running: GEMINI_API_KEY",
            "No auth type is selected. Please configure an auth type (e.g. via settings or `--auth-type`) before running in non-interactive mode.",
            "Error: No authentication information found.",
        ] {
            assert!(signed_out(said), "{said}");
        }
        assert!(!signed_out("error[E0432]: unresolved import"));

        // What the person is told, with the command to copy.
        let needs = sign_in_first(&claude);
        assert_eq!(
            needs.said(),
            "Claude Code’s command line isn’t signed in on this computer. Run `claude` in a terminal and sign in, then check again."
        );
        assert_eq!(needs.command, "claude");
        assert_eq!(
            sign_in_first(&recipe(Agent::Codex).unwrap()).said(),
            "Codex’s command line isn’t signed in on this computer. Run `codex login` in a terminal and sign in, then check again."
        );
        assert_eq!(
            install_first(&claude).said(),
            "kelve can’t find Claude Code’s command line. Install it, or put `claude` on your PATH in your shell profile, then check again."
        );
        for name in agents() {
            let r = recipe(Agent::parse(name).unwrap()).unwrap();
            assert!(r.sign_in_with.starts_with(r.bin), "{name}");
        }
    }

    #[test]
    fn checks_use_the_model_the_person_chose_and_say_what_they_were_checked_with() {
        let claude = recipe(Agent::Claude).unwrap();
        // Sonnet unless they choose; Opus, or the model their agent uses,
        // when they do. One kelve doesn't offer is Sonnet again.
        assert_eq!(
            model(&claude, ""),
            Some(("claude-sonnet-5-5", "Sonnet 5.5"))
        );
        assert_eq!(
            model(&claude, "claude-opus-5-5"),
            Some(("claude-opus-5-5", "Opus 5.5"))
        );
        assert_eq!(model(&claude, OWN_MODEL), None);
        assert_eq!(
            model(&claude, "gpt-5.5").map(|(id, _)| id),
            Some("claude-sonnet-5-5")
        );
        // Each agent's own, never another's: Codex's and Gemini CLI's
        // balanced models, as their makers' docs name them.
        let of = |a: Agent, chosen: &str| model(&recipe(a).unwrap(), chosen);
        assert_eq!(of(Agent::Codex, ""), Some(("gpt-6.1-sol", "GPT-6.1 Sol")));
        assert_eq!(
            of(Agent::Codex, "gpt-6-astra"),
            Some(("gpt-6-astra", "GPT-6 Astra"))
        );
        // Set up with Claude Code before, and Sonnet chosen: Codex's own.
        assert_eq!(
            of(Agent::Codex, "claude-sonnet-5-5").map(|(id, _)| id),
            Some("gpt-6.1-sol")
        );
        assert_eq!(of(Agent::Codex, OWN_MODEL), None);
        assert_eq!(of(Agent::Gemini, ""), Some(("flash", "Gemini Flash")));
        // Droid's docs name no model as the one in the middle: its own,
        // unless the person chooses one of those kelve offers.
        assert_eq!(of(Agent::Droid, ""), None);
        assert_eq!(
            of(Agent::Droid, "gpt-6.1-sol"),
            Some(("gpt-6.1-sol", "GPT-6.1 Sol"))
        );
        // Where kelve doesn't know an agent's models, the model it uses.
        for a in [Agent::Qwen, Agent::Copilot, Agent::Augment, Agent::Cursor] {
            assert_eq!(of(a, ""), None, "{a:?}");
            assert_eq!(of(a, "claude-opus-5-5"), None, "{a:?}");
            assert!(recipe(a).unwrap().models.is_empty());
        }
        // Every row says how its agent takes a model, and no check is told
        // an effort: each agent's own.
        for name in agents() {
            let r = recipe(Agent::parse(name).unwrap()).unwrap();
            assert_eq!(r.model_flag, "--model", "{name}");
            assert_eq!(r.effort, None, "{name}");
            assert!(
                r.default_model
                    .is_none_or(|d| r.models.iter().any(|(m, _)| *m == d))
            );
        }
        assert_eq!(
            checked_with(Agent::Claude, Some("claude-sonnet-5-5")),
            "Checked with Claude Code on Sonnet 5.5"
        );
        assert_eq!(
            checked_with(Agent::Claude, Some("claude-opus-4-8")),
            "Checked with Claude Code on Opus 4.8"
        );
        assert_eq!(checked_with(Agent::Codex, None), "Checked with Codex");
        assert_eq!(
            checked_with(Agent::Codex, Some("gpt-6.1-sol")),
            "Checked with Codex on GPT-6.1 Sol"
        );
    }

    #[test]
    fn only_a_failed_build_or_test_run_is_broken() {
        assert!(broke(&json!({ "build": "passed", "tests": "failed" })));
        assert!(!broke(&json!({ "build": "passed", "tests": "none" })));
        assert!(!broke(&Value::Null));
    }

    #[test]
    fn kelves_hook_gives_a_runs_part_where_it_can_and_at_a_sessions_moments() {
        let on = |a| pushes(&recipe(a).unwrap(), Os::MacOs);
        assert!(on(Agent::Claude) && on(Agent::Codex) && on(Agent::Gemini) && on(Agent::Qwen));
        for a in [Agent::Copilot, Agent::Droid, Agent::Augment, Agent::Cursor] {
            assert!(!on(a), "{}", a.name());
        }
        // Gemini CLI's and Qwen Code's sandbox is a container off macOS.
        assert!(!pushes(&recipe(Agent::Gemini).unwrap(), Os::Linux));
        assert!(pushes(&recipe(Agent::Codex).unwrap(), Os::Linux));
        let kind = Pushed {
            kind: Some("rust".into()),
            text: "x".into(),
            records: None,
        };
        assert!(!gives_at(&kind, "prompt", None));
        assert!(!gives_at(&kind, "read", Some("README.md")));
        assert!(gives_at(&kind, "read", Some("src/lib.rs")));
        assert!(gives_at(&kind, "edit", Some("src/main.rs")));
        let start = Pushed {
            kind: None,
            text: "x".into(),
            records: None,
        };
        assert!(gives_at(&start, "prompt", None) && gives_at(&start, "read", Some("a.md")));
        assert!(!gives_at(&start, "ran", None));
        // The part alone, under its skill's title and section.
        let only = only_part(RUST, "Walking directories").unwrap();
        assert!(only.starts_with("---\nname: rust\n"), "{only}");
        assert!(
            only.contains("# Rust\n\n## How you like it\n\n### Walking directories"),
            "{only}"
        );
        assert!(!only.contains("Never unwrap"));
        assert_eq!(only_part(RUST, "Nothing like it"), None);
        assert_eq!(Route::of(None), Route::Folder);
        assert_eq!(Route::of(Some(Route::Hook.name())), Route::Hook);
        // A judge isn't a run kelve's hook knows.
        let judge = judge_script(
            &recipe(Agent::Claude).unwrap(),
            &Place::new("/k", "r-1"),
            None,
        );
        assert!(!judge.contains(RUN_VAR));
    }
}
