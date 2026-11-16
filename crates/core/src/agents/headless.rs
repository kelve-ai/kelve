//! How kelve starts an agent with no one at it: for Try it and Compare
//! with standard, which run the person's own agent twice on a made-up
//! situation, once without kelve and once with it. Each adapter says, as
//! data, everything about a run (`Headless`): its command and flags, how
//! a session goes on with one more message, which sandbox it runs in on
//! each system, how kelve is kept out of one run and put in the other, how
//! its question tool is taken away, how kelve can tell it's signed in
//! without spending anything, where it says which model ran, which reader
//! reads its run into a flow, and where it keeps what a run leaves. From
//! "Real agent runs for Try it" (research, 16 November 2026) and a run of
//! Claude Code by hand the same day; what wasn't tried is said so
//! (`Headless::unverified`). Nothing here runs anything: the server does
//! (`server::tries`), with what `invocation` writes. No IO.

use serde_json::{Value, json};

use super::{Agent, Format};

/// How well Try it works with an agent today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    /// Everything Try it needs is in its documented flags, and tried.
    Works,
    /// It runs headless, with something kelve must do itself or can't
    /// check yet (`Headless::unverified`).
    Caveats,
    /// It can't be run with no one at it: Try it offers the person's model
    /// in kelve's own agent instead, labelled so.
    Fallback,
}

/// Which sandbox a run is in, on one system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confined {
    /// The agent's own, as kelve sets it for the run (its flags or the
    /// settings kelve writes for it).
    Own,
    /// kelve's: the whole process, under Seatbelt on macOS or bubblewrap on
    /// Linux (`core::tries::seatbelt`, `core::tries::bubblewrap`).
    Kelve,
    /// Only inside WSL2: kelve says so on Windows, and doesn't run it.
    Wsl,
    /// None kelve can give it here: Try it doesn't run it.
    No,
}

/// The systems kelve runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    MacOs,
    Linux,
    Windows,
}

impl System {
    /// The system kelve was built for.
    pub fn this() -> System {
        if cfg!(target_os = "macos") {
            System::MacOs
        } else if cfg!(windows) {
            System::Windows
        } else {
            System::Linux
        }
    }
}

/// Which sandbox a run is in, on each system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sandboxes {
    pub mac: Confined,
    pub linux: Confined,
    pub windows: Confined,
}

impl Sandboxes {
    pub fn on(self, system: System) -> Confined {
        match system {
            System::MacOs => self.mac,
            System::Linux => self.linux,
            System::Windows => self.windows,
        }
    }
}

/// How the made-up person's answer reaches a run that asks them something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Its question tool is taken away by these flags (already in the
    /// run's), so it asks in words, its turn ends, and kelve resumes the
    /// session with the answer.
    Removed(&'static str),
    /// It has no question tool headless: it asks in words, and kelve
    /// resumes the session with the answer.
    Words,
}

/// What a headless run of it is paid with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Billing {
    /// The person's own plan, signed in, or a key of theirs in the
    /// environment.
    Plan,
    /// Only a key, in this variable: no plan's sign-in works headless.
    Key(&'static str),
}

/// How kelve tells whether it's signed in, spending nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignIn {
    /// The command that says, with no request to a model; empty where it
    /// has none.
    pub probe: &'static [&'static str],
    /// What its output holds when it's signed out, in any case.
    pub signed_out: &'static [&'static str],
    pub billing: Billing,
    /// What the person does to sign in, for Try it to say.
    pub how: &'static str,
}

/// Where a run says which model it used, and where the person's default
/// is kept, when it doesn't.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelAt {
    /// A JSON pointer in an event of its stream that names the model, and
    /// the event's `type` and `subtype` (Claude Code's `system/init`).
    pub reported: Option<(&'static str, &'static str, &'static str)>,
    /// The file, from the agent's folder, and the key that holds its
    /// default model (`config.toml` `model`).
    pub default_at: Option<(&'static str, &'static str)>,
}

/// How a run is read into a flow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    /// Its session file, in the form kelve reads (`engine::transcript`):
    /// found from its folder by `Transcript::at`, else where its hook said.
    Session(Format),
    /// What it wrote to standard output, in that form.
    Stream(Format),
    /// kelve can't read its runs yet: Try it says so and offers the
    /// fallback.
    None,
}

/// Where a run's transcript is, and what it leaves behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transcript {
    pub reader: Reader,
    /// A session's file from the agent's folder, `{folder}` the run's
    /// folder as the agent names it (each character that isn't a letter or
    /// a digit a hyphen) and `{session}` its id, where it's known; else
    /// where its hook said.
    pub at: Option<&'static str>,
    /// What else of the run's it keeps, from its folder, to take out after:
    /// the same placeholders.
    pub leaves: &'static [&'static str],
}

/// What kelve writes for a run beside its folder, never in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Files {
    /// Nothing: it takes everything as flags, or nothing per run at all.
    None,
    /// Claude Code's own: `--settings` with its sandbox (and, in the run
    /// with kelve, kelve's hook on each event), and `--mcp-config` with no
    /// server, or kelve's alone (`run_settings`, `run_mcp`). Qoder takes
    /// the same.
    Claude,
    /// The MCP file alone (`run_mcp`), as `{mcp}`.
    Mcp,
    /// A home of the run's own, `HOME` for it, holding the run's hooks and
    /// MCP servers (none for the run without kelve) where the agent reads
    /// its user's (`run_home_hooks`, `run_mcp`), and a way to its sign-in:
    /// Cursor's command line has no flag for either, and reads Claude
    /// Code's user hooks from the home too (16 November 2026, by hand).
    RunHome,
    /// Codex's: no file, but a `-c` override that gives the run with kelve
    /// kelve's MCP server (`codex_overrides`), since `--ignore-user-config`
    /// takes the person's out. Its hook is the person's own, from `kelve
    /// setup`, giving the try's lines by the run's folder.
    Codex,
}

impl Files {
    /// Whether kelve's hook comes with the run itself: then, in a try's
    /// folder, only that hook speaks, never the one the person installed
    /// (`KELVE_TRY`). Claude Code's runs leave the person's settings out
    /// (`--setting-sources project`), with every hook in them.
    pub fn hooks_per_run(self) -> bool {
        matches!(self, Files::Claude | Files::RunHome)
    }
}

/// Everything about running an agent with no one at it.
#[derive(Clone, Copy, Debug)]
pub struct Headless {
    pub verdict: Verdict,
    /// Its command.
    pub program: &'static str,
    /// What starts a new run's arguments: a subcommand (`exec`), or
    /// nothing.
    pub head: Groups,
    /// The run's arguments, in groups: a group with a placeholder that has
    /// no value is left out whole. `{prompt}` the request, `{dir}` the
    /// run's folder, `{session}` an id kelve gives the session where the
    /// agent takes one, `{settings}` and `{mcp}` the files kelve wrote,
    /// `{model}` the person's choice, `{budget}` the most a run may spend,
    /// in dollars.
    pub run: Groups,
    /// What ends a new run's arguments, after the side's and kelve's own
    /// for the run: the request, where it goes last.
    pub tail: Groups,
    /// What starts the arguments in place of `head` when a session goes on
    /// with one more message, the session by its id (`{id}`): the run's
    /// groups follow (or `resume_run`'s, where going on takes others),
    /// `{prompt}` the person's answer, those naming a new session left
    /// out; then the side's, kelve's own, and `resume_tail`.
    pub resume: Groups,
    pub resume_run: Option<Groups>,
    pub resume_tail: Groups,
    /// Added in the run without kelve.
    pub without: Groups,
    /// Added in the run with kelve.
    pub with: Groups,
    pub files: Files,
    pub sandbox: Sandboxes,
    pub ask: Ask,
    pub sign_in: SignIn,
    pub model: ModelAt,
    pub transcript: Transcript,
    /// What kelve can't vouch for yet, in a sentence, for its docs and its
    /// log; empty when it was tried.
    pub unverified: &'static str,
}

/// Which of the pair a run is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// "Without kelve": the person's agent as they have it, kelve kept out.
    Without,
    /// With kelve: the persona's lines and character, at their moments.
    With,
}

impl Side {
    /// The run's folder, under its try's: `without`, `with`.
    pub fn folder(self) -> &'static str {
        match self {
            Side::Without => "without",
            Side::With => "with",
        }
    }

    pub fn parse(name: &str) -> Option<Side> {
        match name {
            "without" => Some(Side::Without),
            "with" => Some(Side::With),
            _ => None,
        }
    }
}

/// What one run is, for `invocation`.
#[derive(Clone, Debug, Default)]
pub struct Run<'a> {
    pub prompt: &'a str,
    pub dir: &'a str,
    pub session: Option<&'a str>,
    pub settings: Option<&'a str>,
    pub mcp: Option<&'a str>,
    pub model: Option<&'a str>,
    pub budget: Option<&'a str>,
    /// Going on: the session's id, and the person's answer.
    pub resume: Option<(&'a str, &'a str)>,
    /// kelve's own arguments for the run (`codex_overrides`), after the
    /// side's.
    pub extra: Vec<String>,
}

/// The command and its arguments for one run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    pub program: String,
    pub args: Vec<String>,
}

/// The most a run may spend, in dollars, where an agent takes a cap: a
/// real pair cost about $0.25 a run (research, 16 November).
pub const BUDGET: &str = "0.60";

impl Headless {
    /// The command and arguments for a run on one side: the run's groups
    /// (or, going on, the resume's first), then the side's, each group
    /// whole or left out.
    pub fn invocation(&self, side: Side, run: &Run<'_>) -> Invocation {
        let value = |name: &str| -> Option<String> {
            match name {
                "prompt" => Some(run.resume.map_or(run.prompt, |(_, a)| a).to_string()),
                "dir" => Some(run.dir.to_string()),
                "session" => run.session.map(str::to_string),
                "settings" => run.settings.map(str::to_string),
                "mcp" => run.mcp.map(str::to_string),
                "model" => run
                    .model
                    .filter(|m| !m.trim().is_empty())
                    .map(str::to_string),
                "budget" => run.budget.map(str::to_string),
                "id" => run.resume.map(|(id, _)| id.to_string()),
                _ => None,
            }
        };
        let fill = |group: &[&str]| -> Option<Vec<String>> {
            group.iter().map(|part| fill_one(part, &value)).collect()
        };
        let mut args = Vec::new();
        let going_on = run.resume.is_some();
        let (first, groups, last) = if going_on {
            (
                self.resume,
                self.resume_run.unwrap_or(self.run),
                self.resume_tail,
            )
        } else {
            (self.head, self.run, self.tail)
        };
        // Going on, the session isn't a new one.
        let skip = |g: &&[&str]| going_on && g.iter().any(|p| p.contains("{session}"));
        let side_groups = match side {
            Side::Without => self.without,
            Side::With => self.with,
        };
        for group in first
            .iter()
            .chain(groups.iter().filter(|g| !skip(g)))
            .chain(side_groups)
        {
            if let Some(filled) = fill(group) {
                args.extend(filled);
            }
        }
        args.extend(run.extra.iter().cloned());
        for group in last {
            if let Some(filled) = fill(group) {
                args.extend(filled);
            }
        }
        Invocation {
            program: self.program.to_string(),
            args,
        }
    }
}

/// One part of a group, its placeholders filled: None when one has no
/// value.
fn fill_one(part: &str, value: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let mut out = String::new();
    let mut rest = part;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        out.push_str(&rest[..open]);
        let name = &rest[open + 1..open + close];
        out.push_str(&value(name)?);
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// A folder as Claude Code names it under `projects/`: each character that
/// isn't a letter or a digit a hyphen.
pub fn folder_named(dir: &str) -> String {
    dir.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// A path of `Transcript::at` or `leaves`, filled.
pub fn transcript_path(template: &str, dir: &str, session: &str) -> Option<String> {
    let value = |name: &str| match name {
        "folder" => Some(folder_named(dir)),
        "session" if !session.is_empty() => Some(session.to_string()),
        _ => None,
    };
    fill_one(template, &value)
}

/// The tools a run of Claude Code never has: those that reach past the
/// sandbox or into the person's accounts (research, 16 November).
pub const CLAUDE_KEPT_OUT: &str = "WebFetch,WebSearch,RemoteTrigger,PushNotification,CronCreate,CronDelete,CronList,DesignSync,Workflow,ScheduleWakeup";

/// The folders a run may never read, where its sandbox can say so.
pub const DENY_READ: [&str; 4] = ["~/.ssh", "~/.aws", "~/.config/kelve", "~/.gnupg"];

/// The settings kelve writes for a run of Claude Code (and Qoder): its
/// sandbox, on and required, commands with no network, the usual
/// credentials unreadable; and, in the run with kelve, kelve's hook on each
/// of the agent's events, the command `hook` with ` --on <event>` after it.
pub fn run_settings(agent: Agent, side: Side, hook: &str) -> Value {
    let mut settings = json!({
        "sandbox": {
            "enabled": true,
            "failIfUnavailable": true,
            "autoAllowBashIfSandboxed": true,
            "allowUnsandboxedCommands": false,
            "network": { "allowedDomains": [], "strictAllowlist": true },
            "filesystem": { "denyRead": DENY_READ },
        }
    });
    if side == Side::With
        && let Some(hooks) = agent.adapter().hooks
    {
        let mut by_event = serde_json::Map::new();
        for h in hooks.events {
            by_event.insert(
                h.on.to_string(),
                json!([{ "hooks": [{ "type": "command", "command": format!("{hook} --on {}", h.on) }] }]),
            );
        }
        settings["hooks"] = Value::Object(by_event);
    }
    settings
}

/// Codex's `-c` override for a run with kelve: kelve's MCP server (`mcp`,
/// its command and arguments), which `--ignore-user-config` took out with
/// the rest of the person's `config.toml`. Without kelve, none: its flags
/// turn hooks off and kelve's MCP server off.
pub fn codex_overrides(side: Side, mcp: &[String]) -> Vec<String> {
    let toml = |s: &str| serde_json::to_string(s).unwrap_or_default();
    match (side, mcp.split_first()) {
        (Side::With, Some((command, args))) => {
            let args: Vec<String> = args.iter().map(|a| toml(a)).collect();
            vec![
                "-c".to_string(),
                format!(
                    "mcp_servers.kelve={{command={},args=[{}]}}",
                    toml(command),
                    args.join(",")
                ),
            ]
        }
        _ => Vec::new(),
    }
}

/// The hooks file kelve writes in a run's own home, for an agent that
/// reads its user's hooks from there (Cursor's `.cursor/hooks.json`):
/// kelve's hook on each of its events, `hook` with ` --on <event>` after
/// it. Cursor reads the file by cutting each line at `//`, so a file with
/// `//` or `/*` anywhere would be dropped whole, without a word: such a
/// hook is refused, said why.
pub fn run_home_hooks(agent: Agent, hook: &str) -> Result<Value, String> {
    let Some(hooks) = agent.adapter().hooks else {
        return Err(format!("{} has no hooks kelve can use.", agent.shown()));
    };
    if hook.contains("//") || hook.contains("/*") {
        return Err(format!(
            "{} would drop a hooks file with “//” in it, and kelve's hook has one: move kelve's data folder to a path without it.",
            agent.shown()
        ));
    }
    let mut by_event = serde_json::Map::new();
    for h in hooks.events {
        by_event.insert(
            h.on.to_string(),
            json!([{ "command": format!("{hook} --on {}", h.on) }]),
        );
    }
    Ok(json!({ "version": 1, "hooks": by_event }))
}

/// Whether a JSON file reads the way Cursor reads it: each line cut at
/// `//`, then parsed. kelve checks its own before a run.
pub fn reads_as_cursor_does(text: &str) -> bool {
    let cut: String = text
        .lines()
        .map(|l| l.split("//").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");
    serde_json::from_str::<Value>(&cut).ok() == serde_json::from_str::<Value>(text).ok()
        && serde_json::from_str::<Value>(text).is_ok()
}

/// The MCP servers kelve gives a run: none without kelve, kelve's alone
/// with it (`mcp` its command and arguments).
pub fn run_mcp(side: Side, mcp: &[String]) -> Value {
    match (side, mcp.split_first()) {
        (Side::With, Some((command, args))) => {
            json!({ "mcpServers": { "kelve": { "command": command, "args": args } } })
        }
        _ => json!({ "mcpServers": {} }),
    }
}

impl Agent {
    /// How kelve runs it with no one at it, if it can: Zed can't, nor can
    /// Windsurf by itself (`runs_through`).
    pub fn headless(self) -> Option<&'static Headless> {
        self.adapter().headless.as_ref()
    }

    /// Another agent's command line it runs through, when it's installed:
    /// Windsurf is Devin Desktop now, and runs through Devin's.
    pub fn runs_through(self) -> Option<Agent> {
        match self {
            Agent::Windsurf => Some(Agent::Devin),
            _ => None,
        }
    }

    /// How well Try it works with it.
    pub fn verdict(self) -> Verdict {
        self.headless().map_or(Verdict::Fallback, |h| h.verdict)
    }
}

/// Groups of arguments, as adapters write them.
pub type Groups = &'static [&'static [&'static str]];

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn run() -> Run<'static> {
        Run {
            prompt: "Fix the dates.",
            dir: "/k/tries/1/with",
            session: Some("s-1"),
            settings: Some("/k/tries/1/with.settings.json"),
            mcp: Some("/k/tries/1/with.mcp.json"),
            model: None,
            budget: Some(BUDGET),
            resume: None,
            extra: Vec::new(),
        }
    }

    #[test]
    fn every_agent_has_its_row_and_the_report_counts_hold() {
        let mut counts = [0; 3];
        for agent in Agent::ALL {
            let v = agent.verdict();
            counts[v as usize] += 1;
            if let Some(h) = agent.headless() {
                assert!(!h.program.is_empty(), "{}", agent.name());
                assert!(!h.run.is_empty(), "{}", agent.name());
                assert!(!h.resume.is_empty(), "{}: resumes", agent.name());
                if h.verdict == Verdict::Caveats {
                    assert!(
                        !h.unverified.is_empty(),
                        "{}: what's unverified is said",
                        agent.name()
                    );
                }
                // A run's request reaches it.
                let i = h.invocation(Side::With, &run());
                assert!(
                    i.args.iter().any(|a| a.contains("Fix the dates.")),
                    "{}",
                    agent.name()
                );
                // Every placeholder filled.
                assert!(!i.args.iter().any(|a| a.contains('{')), "{}", agent.name());
            }
        }
        // Works 2, with caveats 13, fallback 2 (the report's count).
        assert_eq!(counts, [2, 13, 2]);
        assert_eq!(Agent::Windsurf.runs_through(), Some(Agent::Devin));
        assert!(Agent::Zed.headless().is_none());
    }

    #[test]
    fn claude_codes_runs_are_the_ones_tried_by_hand() {
        let h = Agent::Claude.headless().unwrap();
        let without = h.invocation(Side::Without, &run()).args.join(" ");
        let with = h.invocation(Side::With, &run()).args.join(" ");
        for both in [&without, &with] {
            for flag in [
                "-p Fix the dates.",
                "--output-format stream-json",
                "--verbose",
                "--include-hook-events",
                "--setting-sources project",
                "--settings /k/tries/1/with.settings.json",
                "--strict-mcp-config",
                "--mcp-config /k/tries/1/with.mcp.json",
                "--permission-mode acceptEdits",
                "--permission-prompts none",
                "--max-budget-usd 0.60",
                "--session-id s-1",
            ] {
                assert!(both.contains(flag), "{flag} in {both}");
            }
            assert!(both.contains(&format!("--disallowedTools {CLAUDE_KEPT_OUT}")));
        }
        assert!(with.contains("--allowedTools mcp__kelve__ask_kelve"));
        assert!(!without.contains("mcp__kelve"));
        // No model chosen: none given, so the person's default runs.
        assert!(!with.contains("--model"));
        let chosen = Run {
            model: Some("opus"),
            ..run()
        };
        assert!(
            h.invocation(Side::With, &chosen)
                .args
                .join(" ")
                .contains("--model opus")
        );
    }

    #[test]
    fn going_on_resumes_the_session_with_the_answer_and_no_new_one() {
        let h = Agent::Claude.headless().unwrap();
        let again = Run {
            resume: Some(("s-1", "Use your judgement.")),
            ..run()
        };
        let args = h.invocation(Side::Without, &again).args;
        let joined = args.join(" ");
        assert!(
            joined.starts_with("--resume s-1 -p Use your judgement."),
            "{joined}"
        );
        assert!(!joined.contains("--session-id"));
        assert!(!joined.contains("Fix the dates."));
        let codex = Agent::Codex.headless().unwrap();
        let args = codex.invocation(Side::Without, &again).args;
        assert_eq!(&args[..2], ["exec", "resume"]);
        // Going on takes no folder or sandbox flag: its sandbox by -c.
        assert!(!args.contains(&"-C".to_string()) && !args.contains(&"--sandbox".to_string()));
        assert!(args.contains(&"sandbox_mode=\"workspace-write\"".to_string()));
        assert_eq!(&args[args.len() - 2..], ["s-1", "Use your judgement."]);
    }

    #[test]
    fn codex_runs_are_the_ones_tried_by_hand() {
        let h = Agent::Codex.headless().unwrap();
        let without = h.invocation(Side::Without, &run());
        assert_eq!(without.args.last().unwrap(), "Fix the dates.");
        let joined = without.args.join(" ");
        for flag in [
            "exec --json --sandbox workspace-write --skip-git-repo-check --ignore-user-config --disable apps -C /k/tries/1/with",
            "--disable hooks -c mcp_servers.kelve.enabled=false",
        ] {
            assert!(joined.contains(flag), "{flag} in {joined}");
        }
        let kelve = vec!["/bin/kelve".to_string(), "mcp".to_string()];
        let extra = codex_overrides(Side::With, &kelve);
        assert!(codex_overrides(Side::Without, &kelve).is_empty());
        assert_eq!(
            extra,
            [
                "-c",
                "mcp_servers.kelve={command=\"/bin/kelve\",args=[\"mcp\"]}"
            ]
        );
        let with = h.invocation(Side::With, &Run { extra, ..run() });
        let joined = with.args.join(" ");
        assert!(
            joined.contains("--dangerously-bypass-hook-trust -c mcp_servers.kelve="),
            "{joined}"
        );
        assert!(!joined.contains("--disable hooks"));
        assert_eq!(with.args.last().unwrap(), "Fix the dates.");
        // Its hook is the person's own: in a try's folder it speaks.
        assert!(!Files::Codex.hooks_per_run() && Files::Claude.hooks_per_run());
    }

    #[test]
    fn a_runs_settings_hold_its_sandbox_and_only_the_kelve_run_has_kelve() {
        let without = run_settings(Agent::Claude, Side::Without, "kelve moment --agent claude");
        assert_eq!(without["sandbox"]["enabled"], true);
        assert_eq!(without["sandbox"]["failIfUnavailable"], true);
        assert_eq!(without["sandbox"]["allowUnsandboxedCommands"], false);
        assert_eq!(without["sandbox"]["network"]["strictAllowlist"], true);
        assert!(without.get("hooks").is_none());
        let with = run_settings(Agent::Claude, Side::With, "kelve moment --agent claude");
        assert_eq!(
            with["hooks"]["Stop"][0]["hooks"][0]["command"],
            "kelve moment --agent claude --on Stop"
        );
        let kelve = vec!["/bin/kelve".to_string(), "mcp".to_string()];
        assert_eq!(run_mcp(Side::Without, &kelve), json!({ "mcpServers": {} }));
        assert_eq!(
            run_mcp(Side::With, &kelve)["mcpServers"]["kelve"]["command"],
            "/bin/kelve"
        );
    }

    #[test]
    fn a_run_homes_hooks_read_as_cursor_reads_them_or_kelve_says_so() {
        let hooks =
            run_home_hooks(Agent::Cursor, "KELVE_TRY=t1 /k/kelve moment --agent cursor").unwrap();
        assert_eq!(
            hooks["hooks"]["sessionStart"][0]["command"],
            "KELVE_TRY=t1 /k/kelve moment --agent cursor --on sessionStart"
        );
        assert_eq!(hooks["version"], 1);
        assert!(reads_as_cursor_does(
            &serde_json::to_string_pretty(&hooks).unwrap()
        ));
        assert!(!reads_as_cursor_does(r#"{"a": "http://x"}"#));
        assert!(run_home_hooks(Agent::Cursor, "KELVE_URL=http://x kelve moment").is_err());
        assert!(run_home_hooks(Agent::Zed, "kelve").is_err());
        assert!(Files::RunHome.hooks_per_run());
    }

    #[test]
    fn transcripts_are_found_from_the_runs_folder() {
        assert_eq!(
            folder_named("/private/var/k/tries/1/with"),
            "-private-var-k-tries-1-with"
        );
        let at = Agent::Claude.headless().unwrap().transcript.at.unwrap();
        assert_eq!(
            transcript_path(at, "/k/with", "s-1").unwrap(),
            "projects/-k-with/s-1.jsonl"
        );
        assert_eq!(transcript_path(at, "/k/with", ""), None);
    }
}
