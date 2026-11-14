//! Connecting the person's agents to kelve, and taking kelve out again,
//! only with their yes (`core::agents::settings`): kelve's hook and MCP
//! server in each agent's own settings, and its reasoning summaries where
//! kelve can turn them on. The files are read and written here; where an
//! agent keeps its MCP servers itself, its own command is run. An agent's
//! command, and the variable that moves its folder, are the person's own:
//! kelve uses them only for the person's own home folder, so a test, with
//! a home of its own, never reaches anyone's real settings. For `kelve
//! setup` and Settings.

use std::path::{Path, PathBuf};
use std::process::Command;

use kelve_core::agents::settings::{self, McpCommand, Turned};
use kelve_core::agents::{Agent, Mcp};

/// Where the person's agents keep their settings: the home folder, and
/// Claude Code's own folder, which may be elsewhere.
#[derive(Clone, Debug)]
pub struct Places {
    pub home: PathBuf,
    pub claude: PathBuf,
}

impl Places {
    pub fn of(config: &crate::config::Config) -> Places {
        Places {
            home: config.agents_home.clone(),
            claude: config.claude_dir.clone(),
        }
    }

    /// Whether these are the person's own: their home folder as the system
    /// has it.
    fn own(&self) -> bool {
        std::env::home_dir().is_some_and(|h| h == self.home)
    }

    /// Whether an agent's command is on the PATH, for the person's own
    /// home folder.
    fn has(&self, command: &str) -> bool {
        self.own()
            && std::env::var_os("PATH").is_some_and(|p| {
                std::env::split_paths(&p).any(|d| {
                    d.join(command).is_file() || d.join(format!("{command}.exe")).is_file()
                })
            })
    }

    /// An agent's own folder. The variable an agent reads to move it is
    /// read only for the person's own home folder, never one kelve was
    /// given in its place.
    pub fn root(&self, agent: Agent) -> PathBuf {
        if agent == Agent::Claude {
            return self.claude.clone();
        }
        let root = agent.adapter().root;
        root.var
            .filter(|_| self.own())
            .and_then(|v| std::env::var(v).ok())
            .filter(|v| !v.is_empty())
            .map_or_else(|| self.home.join(root.home), PathBuf::from)
    }

    /// The file kelve's hook goes in, for an agent with hooks.
    pub fn hooks_file(&self, agent: Agent) -> Option<PathBuf> {
        Some(self.root(agent).join(agent.adapter().hooks?.file))
    }

    /// The file kelve's MCP server goes in, for an agent whose file kelve
    /// writes.
    pub fn mcp_file(&self, agent: Agent) -> Option<PathBuf> {
        match agent.adapter().mcp {
            Mcp::Json { file, .. } => Some(self.root(agent).join(file)),
            Mcp::Command { .. } => None,
        }
    }
}

/// A path as the person would write it: `~/.claude/settings.json`.
pub fn shown(path: &Path) -> String {
    let text = path.display().to_string();
    match std::env::home_dir().map(|h| h.display().to_string()) {
        Some(home) if !home.is_empty() && text.starts_with(&home) => {
            format!("~{}", &text[home.len()..])
        }
        _ => text,
    }
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// Writes a file, making its folder: or why it couldn't be, to say.
fn write(path: &Path, text: &str) -> Result<(), String> {
    let cant = |e: std::io::Error| {
        format!(
            "kelve couldn't change {}: {e}. Check you can write there, and try again.",
            shown(path)
        )
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(cant)?;
    }
    std::fs::write(path, text).map_err(cant)
}

/// The agents installed here: one of their folders is, or their command.
pub fn found(places: &Places) -> Vec<Agent> {
    Agent::ALL
        .into_iter()
        .filter(|a| {
            let ad = a.adapter();
            (*a == Agent::Claude && places.claude.is_dir())
                || ad.marks.iter().any(|m| places.home.join(m).exists())
                || ad.commands.iter().any(|c| places.has(c))
        })
        .collect()
}

/// Whether kelve is in an agent's settings: any of its hook, or, for an
/// agent kelve has no hook for, its MCP server.
pub fn connected(agent: Agent, places: &Places) -> bool {
    match places.hooks_file(agent) {
        Some(file) => settings::partly(agent, &read(&file)),
        None => places
            .mcp_file(agent)
            .is_some_and(|f| settings::mcp_in(agent, &read(&f))),
    }
}

/// Runs an agent's own MCP command, with its home and its folder those
/// kelve was given: whether it worked, and what it printed. None when the
/// agent's command isn't here.
fn run(agent: Agent, places: &Places, which: McpCommand, kelve: &str) -> Option<(bool, String)> {
    let args = settings::mcp_command(agent, which, kelve)?;
    let (first, rest) = args.split_first()?;
    if !places.has(first) {
        return None;
    }
    let mut command = Command::new(first);
    command.args(rest).env("HOME", &places.home);
    if let Some(var) = agent.adapter().root.var {
        command.env(var, places.root(agent));
    }
    let out = command.output().ok()?;
    Some((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).to_string(),
    ))
}

/// Whether kelve's MCP server, as an agent's own command shows it, should
/// be added again: kelve's own settings in its environment, such as
/// `KELVE_MODEL_URL` from developing kelve, or a command that isn't there
/// any more.
fn stale(shown: &str) -> bool {
    let mut env = false;
    for line in shown.lines().map(str::trim) {
        if line.starts_with("Environment:") {
            env = true;
        } else if env && line.starts_with("KELVE_") {
            return true;
        } else if let Some(command) = line.strip_prefix("Command:") {
            let command = Path::new(command.trim());
            if command.is_absolute() && !command.exists() {
                return true;
            }
        }
    }
    false
}

/// Puts kelve's MCP server in an agent: where, in a few words, when it
/// changed anything; or what to do instead.
fn put_mcp(agent: Agent, places: &Places, kelve: &str) -> Result<Option<String>, String> {
    if let Some(file) = places.mcp_file(agent) {
        let unreadable = |_| {
            format!(
                "{} isn't JSON kelve can read, so it's left as it is. Add kelve to it yourself: {}",
                shown(&file),
                settings::mcp_by_hand(agent, kelve)
            )
        };
        return match settings::put_mcp(agent, &read(&file), kelve).map_err(unreadable)? {
            Some(now) => write(&file, &now).map(|()| Some(format!("in {}", shown(&file)))),
            None => Ok(None),
        };
    }
    let add = settings::mcp_command(agent, McpCommand::Add, kelve).unwrap_or_default();
    let by_hand = add.join(" ");
    // Said in its first words, `claude mcp add`: the whole command, with
    // kelve's path, runs past a terminal's width.
    let ran = add.iter().take(3).cloned().collect::<Vec<_>>().join(" ");
    if let Some((true, said)) = run(agent, places, McpCommand::Get, kelve) {
        if !stale(&said) {
            return Ok(None);
        }
        run(agent, places, McpCommand::Remove, kelve);
    }
    match run(agent, places, McpCommand::Add, kelve) {
        Some((true, _)) => Ok(Some(format!("with `{ran}`"))),
        _ => Err(format!(
            "kelve couldn't add its MCP server to {} itself. Run this where you use it: {by_hand}",
            agent.shown()
        )),
    }
}

/// Connects an agent to kelve: kelve's hook in its settings, where it has
/// hooks, and kelve's MCP server, each merged into what's there. What was
/// done, in a sentence or two; or why it couldn't be, to say.
pub fn connect(agent: Agent, places: &Places, kelve: &Path) -> Result<String, String> {
    let kelve = kelve.display().to_string();
    let mut done = Vec::new();
    let mut hooked = false;
    if let Some(file) = places.hooks_file(agent) {
        let was = read(&file);
        let now = settings::put_hooks(agent, &was)
            .map_err(|e| format!("{e} Fix {}, and run `kelve setup` again.", shown(&file)))?;
        if now != was {
            write(&file, &now)?;
            done.push(format!("its hook in {}", shown(&file)));
            hooked = true;
        }
        left_behind(agent, places);
    }
    let mcp = put_mcp(agent, places, &kelve);
    match (&mcp, hooked) {
        // One file holds both.
        (Ok(Some(said)), true) if places.hooks_file(agent) == places.mcp_file(agent) => {
            done[0] = format!("its hook and kelve's MCP server {said}");
        }
        (Ok(Some(said)), _) => done.push(format!("kelve's MCP server {said}")),
        (Err(e), false) if places.hooks_file(agent).is_none() => return Err(e.clone()),
        _ => {}
    }
    let mut said = if done.is_empty() {
        format!("{} was connected already.", agent.shown())
    } else {
        format!("{}: {}.", agent.shown(), done.join(", and "))
    };
    if let Some(then) = agent.adapter().then.filter(|_| hooked) {
        said.push(' ');
        said.push_str(then);
    }
    if let Err(e) = mcp {
        said.push(' ');
        said.push_str(&e);
    }
    Ok(said)
}

/// Takes out files an older kelve put in beside its hook.
fn left_behind(agent: Agent, places: &Places) {
    for (a, file) in settings::LEFT_BEHIND {
        if a == agent {
            let _ = std::fs::remove_file(places.root(agent).join(file));
        }
    }
}

/// Takes kelve out of an agent: its hook and its MCP server, leaving the
/// rest of its settings as they were. What was done, in a sentence, when
/// there was anything to do; or why it couldn't be.
pub fn disconnect(agent: Agent, places: &Places) -> Result<Option<String>, String> {
    let mut done = Vec::new();
    if let Some(file) = places.hooks_file(agent) {
        let was = read(&file);
        if settings::partly(agent, &was) {
            match settings::take_hooks(agent, &was)? {
                Some(now) => write(&file, &now)?,
                None => std::fs::remove_file(&file).map_err(|e| {
                    format!(
                        "kelve couldn't take {} out: {e}. Delete it yourself.",
                        shown(&file)
                    )
                })?,
            }
            done.push(format!("its hook from {}", shown(&file)));
        }
        left_behind(agent, places);
    }
    if let Some(file) = places.mcp_file(agent) {
        if let Some(now) = settings::take_mcp(agent, &read(&file))? {
            write(&file, &now)?;
            done.push(format!("its MCP server from {}", shown(&file)));
        }
    } else if let Some((true, _)) = run(agent, places, McpCommand::Get, "kelve") {
        match run(agent, places, McpCommand::Remove, "kelve") {
            Some((true, _)) => done.push("its MCP server".into()),
            _ => {
                let line = settings::mcp_command(agent, McpCommand::Remove, "kelve")
                    .unwrap_or_default()
                    .join(" ");
                return Err(format!(
                    "kelve couldn't take its MCP server out of {} itself. Run this where you use it: {line}",
                    agent.shown()
                ));
            }
        }
    }
    Ok((!done.is_empty()).then(|| {
        format!(
            "Took kelve out of {}: {}.",
            agent.shown(),
            done.join(", and ")
        )
    }))
}

/// Brings kelve's hook up to date in each agent's settings that hold it:
/// the person said yes to it, and a newer kelve may run on other events.
/// Only kelve's own entries change; what it can't change is logged.
pub fn up_to_date(places: &Places) {
    for agent in Agent::ALL {
        let Some(file) = places.hooks_file(agent) else {
            continue;
        };
        let text = read(&file);
        if !settings::partly(agent, &text) || settings::installed(agent, &text) {
            continue;
        }
        let done = settings::put_hooks(agent, &text).and_then(|now| write(&file, &now));
        left_behind(agent, places);
        match done {
            Ok(()) => tracing::info!(agent = agent.name(), "brought kelve's hook up to date"),
            Err(e) => {
                tracing::warn!(agent = agent.name(), error = %e, "couldn't bring kelve's hook up to date")
            }
        }
    }
}

/// The file in kelve's data folder that names the agents kelve turned
/// reasoning summaries on in, so `kelve setup --undo` takes out only what
/// kelve put in.
const SUMMARIES_FILE: &str = "reasoning-summaries.json";

fn summaries_set(data: &Path) -> serde_json::Map<String, serde_json::Value> {
    serde_json::from_str(&read(&data.join(SUMMARIES_FILE))).unwrap_or_default()
}

/// Whether kelve turned an agent's reasoning summaries on.
pub fn asked_for_summaries(agent: Agent, data: &Path) -> bool {
    summaries_set(data).get(agent.name()) == Some(&serde_json::Value::Bool(true))
}

/// Turns on an agent's reasoning summaries in its user settings, with the
/// person's yes, merging into what's there, and keeps that kelve did. What
/// was done, in a sentence; or why it couldn't be.
pub fn summaries_on(agent: Agent, places: &Places, data: &Path) -> Result<String, String> {
    let Some(s) = agent.adapter().summaries else {
        return Ok(format!("{} keeps its reasoning already.", agent.shown()));
    };
    let path = places.root(agent).join(s.file);
    match settings::summaries_on(agent, &read(&path))? {
        Turned::On(now) => {
            let mut set = summaries_set(data);
            set.insert(agent.name().into(), true.into());
            write(
                &data.join(SUMMARIES_FILE),
                &serde_json::to_string(&set).unwrap_or_default(),
            )?;
            write(&path, &now)?;
            Ok(format!(
                "{} keeps summaries of its reasoning: `{}` in {}.",
                agent.shown(),
                s.key,
                shown(&path)
            ))
        }
        Turned::Already => Ok(format!(
            "{} keeps summaries of its reasoning already.",
            agent.shown()
        )),
        Turned::Off => Ok(format!(
            "Your {} settings turn summaries of its reasoning off, so kelve left them as they are, in {}.",
            agent.shown(),
            shown(&path)
        )),
    }
}

/// Takes the reasoning summaries kelve turned on out of an agent's
/// settings, and only those: a value the person had is left. What was
/// done, in a sentence, when there was anything to do.
pub fn summaries_off(agent: Agent, places: &Places, data: &Path) -> Result<Option<String>, String> {
    let Some(s) = agent.adapter().summaries else {
        return Ok(None);
    };
    if !asked_for_summaries(agent, data) {
        return Ok(None);
    }
    let path = places.root(agent).join(s.file);
    let was = read(&path);
    let now = settings::summaries_off(agent, &was)?;
    if now != was {
        write(&path, &now)?;
    }
    let mut set = summaries_set(data);
    set.remove(agent.name());
    if set.is_empty() {
        let _ = std::fs::remove_file(data.join(SUMMARIES_FILE));
    } else {
        write(
            &data.join(SUMMARIES_FILE),
            &serde_json::to_string(&set).unwrap_or_default(),
        )?;
    }
    Ok(Some(format!(
        "Took `{}` out of {}: {} no longer keeps summaries of its reasoning for kelve.",
        s.key,
        shown(&path),
        agent.shown()
    )))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// A home folder of its own, never the person's.
    fn places() -> Places {
        let home =
            std::env::temp_dir().join(format!("kelve-hooks-{}", uuid::Uuid::now_v7().simple()));
        std::fs::create_dir_all(&home).unwrap();
        Places {
            claude: home.join(".claude"),
            home,
        }
    }

    const KELVE: &str = "/opt/kelve/bin/kelve";

    #[test]
    fn every_agent_is_connected_once_and_taken_out_leaving_theirs() {
        let p = places();
        std::fs::create_dir_all(p.home.join(".cursor")).unwrap();
        std::fs::write(
            p.home.join(".cursor/hooks.json"),
            r#"{"version":1,"hooks":{"stop":[{"command":"say done"}]}}"#,
        )
        .unwrap();
        std::fs::write(
            p.home.join(".cursor/mcp.json"),
            r#"{"mcpServers":{"other":{"command":"x"}}}"#,
        )
        .unwrap();
        for agent in Agent::ALL {
            let said = connect(agent, &p, Path::new(KELVE)).unwrap();
            assert!(said.starts_with(agent.shown()), "{said}");
            assert!(connected(agent, &p), "{}", agent.name());
            if let Some(file) = p.hooks_file(agent) {
                assert!(settings::installed(agent, &read(&file)), "{}", agent.name());
            }
            if let Some(file) = p.mcp_file(agent) {
                assert!(read(&file).contains(KELVE), "{}", agent.name());
            }
            let again = connect(agent, &p, Path::new(KELVE)).unwrap();
            assert!(
                again.starts_with(&format!("{} was connected already.", agent.shown())),
                "{again}"
            );
            assert!(disconnect(agent, &p).unwrap().is_some(), "{}", agent.name());
            assert!(!connected(agent, &p), "{}", agent.name());
            assert_eq!(disconnect(agent, &p).unwrap(), None, "{}", agent.name());
        }
        assert!(
            !p.home.join(".copilot/hooks/kelve.json").exists(),
            "kelve's own file goes"
        );
        assert!(!p.home.join(".config/opencode/plugins/kelve.ts").exists());
        let hooks = read(&p.home.join(".cursor/hooks.json"));
        assert!(hooks.contains("say done") && !hooks.contains("kelve moment"));
        let mcp = read(&p.home.join(".cursor/mcp.json"));
        assert!(mcp.contains("other") && !mcp.contains("kelve"), "{mcp}");
        std::fs::remove_dir_all(&p.home).unwrap();
    }

    #[test]
    fn an_older_hook_is_brought_up_to_date_and_no_one_elses_is_touched() {
        let p = places();
        std::fs::create_dir_all(&p.claude).unwrap();
        std::fs::create_dir_all(p.home.join(".codex")).unwrap();
        let older = r#"{"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"kelve moment --agent claude --on UserPromptSubmit"}]}],"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"kelve moment --agent claude --on PreToolUse"}]}],"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}}"#;
        std::fs::write(p.claude.join("settings.json"), older).unwrap();
        let theirs = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}}"#;
        std::fs::write(p.home.join(".codex/hooks.json"), theirs).unwrap();
        // Augment's, with the script an older kelve ran.
        std::fs::create_dir_all(p.home.join(".augment/hooks")).unwrap();
        std::fs::write(p.home.join(".augment/hooks/kelve-moment.sh"), "#!/bin/sh\n").unwrap();
        std::fs::write(
            p.home.join(".augment/settings.json"),
            r#"{"hooks":{"PostToolUse":[{"hooks":[{"type":"command","command":"/h/.augment/hooks/kelve-moment.sh PostToolUse"}]}]}}"#,
        )
        .unwrap();
        up_to_date(&p);
        let now = read(&p.claude.join("settings.json"));
        assert!(settings::installed(Agent::Claude, &now), "{now}");
        assert!(now.contains("say done"));
        assert_eq!(read(&p.home.join(".codex/hooks.json")), theirs);
        assert!(settings::installed(
            Agent::Augment,
            &read(&p.home.join(".augment/settings.json"))
        ));
        assert!(!p.home.join(".augment/hooks/kelve-moment.sh").exists());
        std::fs::remove_dir_all(&p.home).ok();
    }

    #[test]
    fn what_kelve_cant_read_it_leaves_and_says_what_to_add() {
        let p = places();
        std::fs::create_dir_all(p.home.join(".config/zed")).unwrap();
        let theirs = "// mine\n{ \"theme\": \"One Dark\" }\n";
        std::fs::write(p.home.join(".config/zed/settings.json"), theirs).unwrap();
        let said = connect(Agent::Zed, &p, Path::new(KELVE)).unwrap_err();
        assert!(
            said.contains("context_servers") && said.contains(KELVE),
            "{said}"
        );
        assert_eq!(read(&p.home.join(".config/zed/settings.json")), theirs);
        std::fs::create_dir_all(p.home.join(".codex")).unwrap();
        std::fs::write(p.home.join(".codex/hooks.json"), "{ not json").unwrap();
        assert!(connect(Agent::Codex, &p, Path::new(KELVE)).is_err());
        std::fs::remove_dir_all(&p.home).ok();
    }

    #[test]
    fn agents_are_found_by_their_folders() {
        let p = places();
        for dir in [".codex", ".gemini/antigravity-cli", ".config/amp"] {
            std::fs::create_dir_all(p.home.join(dir)).unwrap();
        }
        let found = found(&p);
        for agent in [Agent::Codex, Agent::Antigravity, Agent::Amp] {
            assert!(found.contains(&agent), "{}", agent.name());
        }
        // Antigravity's folder isn't Gemini CLI's.
        assert!(!found.contains(&Agent::Gemini));
        std::fs::remove_dir_all(&p.home).ok();
    }

    #[test]
    fn a_connection_that_sets_kelves_own_settings_is_made_again() {
        let dev = "kelve:\n  Scope: User config\n  Command: kelve\n  Args: mcp\n  Environment:\n    KELVE_MODEL_URL=http://localhost:4697\n";
        assert!(stale(dev));
        let missing = std::env::temp_dir().join("kelve-that-was-taken-out");
        assert!(stale(&format!(
            "kelve:\n  Command: {}\n  Args: mcp\n",
            missing.display()
        )));
        assert!(!stale(
            "kelve:\n  Command: kelve\n  Args: mcp\n  Environment:\n"
        ));
    }

    #[test]
    fn reasoning_summaries_go_in_with_a_yes_and_only_kelves_come_out() {
        let p = places();
        let data = p.home.join("data");
        let file = p.claude.join("settings.json");
        write(&file, "{\"model\": \"opus\"}").unwrap();
        summaries_on(Agent::Claude, &p, &data).unwrap();
        let v: serde_json::Value = serde_json::from_str(&read(&file)).unwrap();
        assert_eq!(
            (v["showThinkingSummaries"].clone(), v["model"].clone()),
            (true.into(), "opus".into())
        );
        assert!(asked_for_summaries(Agent::Claude, &data));
        assert!(summaries_off(Agent::Claude, &p, &data).unwrap().is_some());
        let v: serde_json::Value = serde_json::from_str(&read(&file)).unwrap();
        assert!(v.get("showThinkingSummaries").is_none());
        assert!(!asked_for_summaries(Agent::Claude, &data));
        assert_eq!(summaries_off(Agent::Claude, &p, &data).unwrap(), None);
        // The person's own: theirs, and stays.
        let theirs = "{\"showThinkingSummaries\": true}";
        std::fs::write(&file, theirs).unwrap();
        assert!(
            summaries_on(Agent::Claude, &p, &data)
                .unwrap()
                .contains("already")
        );
        assert_eq!(summaries_off(Agent::Claude, &p, &data).unwrap(), None);
        assert_eq!(read(&file), theirs);
        std::fs::write(&file, "{\"showThinkingSummaries\": false}").unwrap();
        assert!(
            summaries_on(Agent::Claude, &p, &data)
                .unwrap()
                .contains("left them")
        );
        std::fs::remove_dir_all(&p.home).ok();
    }
}
