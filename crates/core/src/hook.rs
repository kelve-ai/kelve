//! The hook that keeps a log of each of the person's agent's sessions, and
//! tells the agent what kelve has for it at the moment it helps: the
//! person's rules, as its session starts, as they send a message, and
//! before or after a tool, as each applies. One command, `kelve moment`,
//! naming the agent and the event, on each agent's own events: installed
//! and taken out together, only with the person's yes. kelve adds only its
//! own entries, and takes out only those, leaving everything else in the
//! file as it was.
//!
//! Each agent writes its hooks, and its events, its own way. Here, for each:
//! where its hooks go, kelve's entries, how its event reads as one of kelve's
//! moments, and how kelve answers it. No IO: the caller reads and writes the
//! files, and runs the command.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// The command every entry runs, before its agent and event.
pub const COMMAND: &str = "kelve moment";

/// What the hook ran before `kelve moment`, taken out as kelve's own.
const BEFORE: &str = "kelve notes --waiting";

/// An agent with hooks kelve can add to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Agent {
    Claude,
    Codex,
    Cursor,
    Copilot,
    Gemini,
    Antigravity,
    Kiro,
    Droid,
    Qwen,
    Qoder,
    Augment,
}

/// How an agent keeps its hooks.
enum Layout {
    /// Under `hooks` in a shared file, or at its top, by event: entries of
    /// a matcher and a list of commands.
    Nested { under: Option<&'static str> },
    /// Cursor's: under `hooks`, by event, each entry a command itself.
    Flat,
    /// A file of kelve's own.
    Owned,
    /// Antigravity's: hook sets by name, kelve's under `kelve`.
    Named,
}

impl Agent {
    pub const ALL: [Agent; 11] = [
        Agent::Claude,
        Agent::Codex,
        Agent::Cursor,
        Agent::Copilot,
        Agent::Gemini,
        Agent::Antigravity,
        Agent::Kiro,
        Agent::Droid,
        Agent::Qwen,
        Agent::Qoder,
        Agent::Augment,
    ];

    /// How the command line names it: `kelve hook install codex`.
    pub fn name(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
            Agent::Cursor => "cursor",
            Agent::Copilot => "copilot",
            Agent::Gemini => "gemini",
            Agent::Antigravity => "antigravity",
            Agent::Kiro => "kiro",
            Agent::Droid => "droid",
            Agent::Qwen => "qwen",
            Agent::Qoder => "qoder",
            Agent::Augment => "augment",
        }
    }

    /// As people call it.
    pub fn shown(self) -> &'static str {
        match self {
            Agent::Claude => "Claude Code",
            Agent::Codex => "Codex",
            Agent::Cursor => "Cursor",
            Agent::Copilot => "GitHub Copilot",
            Agent::Gemini => "Gemini CLI",
            Agent::Antigravity => "Antigravity",
            Agent::Kiro => "Kiro",
            Agent::Droid => "Factory Droid",
            Agent::Qwen => "Qwen Code",
            Agent::Qoder => "Qoder",
            Agent::Augment => "Augment",
        }
    }

    pub fn parse(name: &str) -> Option<Agent> {
        let name = name.trim().to_lowercase();
        let name = match name.as_str() {
            "claude-code" | "claude code" | "claudecode" => "claude",
            "factory" => "droid",
            "gemini-cli" => "gemini",
            "agy" => "antigravity",
            "auggie" => "augment",
            other => other,
        };
        Agent::ALL.into_iter().find(|a| a.name() == name)
    }

    /// Where its hooks go, from the home folder. Claude Code's folder may be
    /// elsewhere: the caller knows it.
    pub fn file(self) -> &'static str {
        match self {
            Agent::Claude => ".claude/settings.json",
            Agent::Codex => ".codex/hooks.json",
            Agent::Cursor => ".cursor/hooks.json",
            Agent::Copilot => ".copilot/hooks/kelve.json",
            Agent::Gemini => ".gemini/settings.json",
            Agent::Antigravity => ".gemini/config/hooks.json",
            Agent::Kiro => ".kiro/hooks/kelve.json",
            Agent::Droid => ".factory/hooks.json",
            Agent::Qwen => ".qwen/settings.json",
            Agent::Qoder => ".qoder/settings.json",
            Agent::Augment => ".augment/settings.json",
        }
    }

    /// A script the hook runs, for an agent that runs only scripts: its path
    /// from the home folder, and what it says.
    pub fn script(self) -> Option<(&'static str, String)> {
        match self {
            Agent::Augment => Some((
                ".augment/hooks/kelve-moment.sh",
                format!("#!/bin/sh\nexec {COMMAND} --agent augment --on \"$1\"\n"),
            )),
            _ => None,
        }
    }

    /// What the person does once it's in, if anything: a sentence.
    pub fn then(self) -> Option<&'static str> {
        match self {
            Agent::Codex => Some(
                "In Codex, trust kelve's hooks in /hooks: Codex runs a hook only once you have.",
            ),
            Agent::Droid => {
                Some("In Factory Droid, look over kelve's hooks in /hooks, or restart it.")
            }
            Agent::Qwen => Some("Restart Qwen Code, or open /hooks, so it reads kelve's hooks."),
            Agent::Gemini | Agent::Antigravity => Some("Restart it, so it reads kelve's hooks."),
            _ => None,
        }
    }

    fn layout(self) -> Layout {
        match self {
            Agent::Claude
            | Agent::Codex
            | Agent::Gemini
            | Agent::Qwen
            | Agent::Qoder
            | Agent::Augment => Layout::Nested {
                under: Some("hooks"),
            },
            Agent::Droid => Layout::Nested { under: None },
            Agent::Cursor => Layout::Flat,
            Agent::Copilot | Agent::Kiro => Layout::Owned,
            Agent::Antigravity => Layout::Named,
        }
    }

    /// The most kelve says at one moment, in characters: what the agent's
    /// own docs say a hook may add to its context, less a little, where
    /// they say more than `MOST`; else `MOST`. From each agent's docs and
    /// source (10 November 2026):
    ///
    /// | Agent | Documented limit on what a hook adds | kelve's |
    /// |---|---|---|
    /// | Claude Code | 10,000 characters a field, past which it's saved to a file (code.claude.com/docs/en/hooks) | 10,000 |
    /// | Codex | about 2,500 tokens a message (learn.chatgpt.com/docs/hooks): no higher in characters for certain | 6,000 |
    /// | GitHub Copilot CLI | 10 KB for postToolUse's `additionalContext`, shared by all its hooks (docs.github.com, cli-hooks-reference) | 6,000 |
    /// | Kiro | 3,000 characters on PreCompact only, which kelve isn't on; none for the rest (kiro.dev/docs/hooks/types) | 6,000 |
    /// | Qwen Code | 10,000 on UserPromptExpansion only, which kelve isn't on (its docs/users/features/hooks.md) | 6,000 |
    /// | Gemini CLI, Cursor, Factory Droid, Qoder, Augment, Antigravity | none documented | 6,000 |
    ///
    /// Copilot's is shared with the person's other hooks, so kelve keeps to
    /// its own; Codex's is in tokens, which code can use up in fewer
    /// characters than 10,000.
    pub fn most(self) -> usize {
        match self {
            Agent::Claude => 10_000,
            _ => MOST,
        }
    }

    /// The event kelve's hook runs on after the agent compacts its
    /// conversation, where its docs name one whose text it adds to the
    /// conversation, with what it's matched on: on it kelve forgets what the
    /// session was given, and gives it again (10 November 2026). Claude
    /// Code's and Qoder's `SessionStart` matched on `compact`; Codex's, Qwen
    /// Code's and Droid's `SessionStart`, whose `source` says `compact`
    /// (each says what follows a compaction no other way kelve can rely
    /// on, so kelve reads the source itself); Kiro's `PostCompact`, whose
    /// output it adds. Claude Code's, Codex's and Qwen Code's own
    /// `PostCompact` don't add what a hook says. Gemini CLI, Cursor and
    /// Copilot CLI have an event only before compacting; Augment and
    /// Antigravity none: none documented, so nothing changes for them.
    pub fn after_compacting(self) -> Option<(&'static str, Option<&'static str>)> {
        match self {
            Agent::Claude | Agent::Qoder => Some(("SessionStart", Some("compact"))),
            Agent::Codex | Agent::Qwen | Agent::Droid => Some(("SessionStart", None)),
            Agent::Kiro => Some(("PostCompact", None)),
            Agent::Gemini
            | Agent::Cursor
            | Agent::Copilot
            | Agent::Augment
            | Agent::Antigravity => None,
        }
    }

    /// The event kelve's hook runs on as a session starts, where the
    /// agent's docs say what a hook says then reaches the model (11
    /// November 2026): Claude Code's, Codex's, Qwen Code's, Qoder's,
    /// Droid's and Gemini CLI's `SessionStart` (`additionalContext`),
    /// Cursor's `sessionStart` (`additional_context`, "the conversation's
    /// initial system context") and Copilot CLI's (`additionalContext`, the
    /// only output it reads there). Kiro, Augment and Antigravity: none
    /// kelve could confirm. kelve gives the person's persona there, when
    /// it's on (`persona`); its source says a compaction where it's one.
    pub fn on_start(self) -> Option<&'static str> {
        match self {
            Agent::Claude
            | Agent::Codex
            | Agent::Qwen
            | Agent::Qoder
            | Agent::Droid
            | Agent::Gemini => Some("SessionStart"),
            Agent::Cursor | Agent::Copilot => Some("sessionStart"),
            Agent::Kiro | Agent::Augment | Agent::Antigravity => None,
        }
    }

    /// The event kelve's hook runs on before a tool call, where the agent
    /// adds what a hook says there to what its model reads, with the tools
    /// it's for: Claude Code's `PreToolUse` (`additionalContext`, a system
    /// reminder beside the call), Codex's (`additionalContext`, "extra
    /// developer context"; `Edit` and `Write` match its apply_patch), and
    /// Qwen Code's and Qoder's, shaped as Claude Code's (11 November 2026).
    /// Gemini CLI, Cursor, Copilot CLI, Droid and Augment take only a
    /// refusal's reason there; kelve gives no text before their tools, and
    /// gives after a read or edit instead.
    pub fn before_tool(self) -> Option<(&'static str, &'static str)> {
        match self {
            Agent::Claude | Agent::Qoder => {
                Some(("PreToolUse", "Read|Edit|Write|MultiEdit|NotebookEdit|Bash"))
            }
            Agent::Codex => Some(("PreToolUse", "Bash|Edit|Write")),
            Agent::Qwen => Some(("PreToolUse", "read_file|write_file|edit|run_shell_command")),
            _ => None,
        }
    }

    /// The events kelve's hook runs on, each with the tools it's for, if
    /// only some: its own, the one after compacting, where there is one,
    /// as a session starts and before a tool. Where the agent says a
    /// compaction as a session start, one entry runs on every start.
    fn events(self) -> Vec<(&'static str, Option<&'static str>)> {
        let mut events: Vec<_> = self
            .own_events()
            .into_iter()
            .map(|(event, tools)| match tools {
                Some(_) if self.logs_every_tool() && is_after_tool(event) => (event, None),
                _ => (event, tools),
            })
            .collect();
        events.extend(self.logged_events());
        match (self.on_start(), self.after_compacting()) {
            (Some(start), Some((compact, _))) if start == compact => events.push((start, None)),
            (start, compact) => {
                events.extend(compact);
                events.extend(start.map(|s| (s, None)));
            }
        }
        events.extend(self.before_tool().map(|(e, tools)| (e, Some(tools))));
        events
    }

    /// Whether kelve's hook runs after every tool call, for the session
    /// log, where the agent's docs say a hook with no matcher matches every
    /// tool: Claude Code's and Codex's (11 November 2026). kelve acts only
    /// on the tools it did before (`acts_on`); the rest are only logged.
    /// The other agents' hooks run on the tools kelve acts on, so their log
    /// has only those.
    fn logs_every_tool(self) -> bool {
        matches!(self, Agent::Claude | Agent::Codex)
    }

    /// Events kelve's hook runs on only to log the session (`step`): the
    /// person's message, and the agent's last message as its turn ends,
    /// where kelve has no other event for them. From each agent's hooks
    /// reference (11 November 2026): Codex's `Stop`
    /// (`last_assistant_message`), Gemini CLI's `AfterAgent`
    /// (`prompt_response`), Cursor's `beforeSubmitPrompt` (`prompt`) and
    /// `afterAgentResponse` (`text`). kelve says nothing on them.
    fn logged_events(self) -> Vec<(&'static str, Option<&'static str>)> {
        match self {
            Agent::Codex => vec![("Stop", None)],
            Agent::Gemini => vec![("AfterAgent", None)],
            Agent::Cursor => vec![("beforeSubmitPrompt", None), ("afterAgentResponse", None)],
            _ => Vec::new(),
        }
    }

    /// Whether kelve acts on a tool at an event, beyond logging it: the
    /// tools its hook ran on before it ran on every one.
    fn acts_on(self, on: &str, tool: &str) -> bool {
        let Some((_, Some(tools))) = self.own_events().into_iter().find(|(e, _)| *e == on) else {
            return true;
        };
        if self == Agent::Codex {
            // Codex matches `Bash`, `Edit` and `Write` to its shell and
            // apply_patch.
            let t = tool.to_lowercase();
            return SHELLS.contains(&t.as_str()) || EDITS.contains(&t.as_str());
        }
        regex::Regex::new(&format!("^(?:{tools})$")).is_ok_and(|r| r.is_match(tool))
    }

    fn own_events(self) -> Vec<(&'static str, Option<&'static str>)> {
        match self {
            Agent::Claude | Agent::Qoder => vec![
                ("UserPromptSubmit", None),
                (
                    "PostToolUse",
                    Some("Read|Edit|Write|MultiEdit|NotebookEdit|Bash"),
                ),
                ("PostToolUseFailure", None),
                // A turn ends: logged, with the agent's last message.
                ("Stop", None),
            ],
            Agent::Qwen => vec![
                ("UserPromptSubmit", None),
                (
                    "PostToolUse",
                    Some("read_file|write_file|edit|run_shell_command"),
                ),
                ("PostToolUseFailure", None),
            ],
            // Codex reads with shell commands, and edits with apply_patch,
            // which matches Edit and Write.
            Agent::Codex => vec![
                ("UserPromptSubmit", None),
                ("PostToolUse", Some("Bash|Edit|Write")),
            ],
            Agent::Droid => vec![
                ("UserPromptSubmit", None),
                ("PostToolUse", Some("Read|Edit|Create|ApplyPatch|Execute")),
            ],
            Agent::Gemini => vec![
                ("BeforeAgent", None),
                (
                    "AfterTool",
                    Some("read_file|write_file|replace|run_shell_command"),
                ),
            ],
            Agent::Augment => vec![(
                "PostToolUse",
                Some("view|str-replace-editor|save-file|launch-process"),
            )],
            Agent::Cursor => vec![
                ("postToolUse", Some("Read|Write|Shell")),
                ("postToolUseFailure", None),
            ],
            Agent::Copilot => vec![("postToolUse", None), ("postToolUseFailure", None)],
            Agent::Kiro => vec![
                ("UserPromptSubmit", None),
                ("PostToolUse", Some("read|write|shell")),
            ],
            Agent::Antigravity => vec![
                (
                    "PostToolUse",
                    Some(
                        "view_file|replace_file_content|multi_replace_file_content|write_to_file|run_command",
                    ),
                ),
                ("PreInvocation", None),
            ],
        }
    }

    /// The command for one event: the agent and the event named, so neither
    /// has to be guessed from what the agent sends.
    pub fn command(self, event: &str) -> String {
        format!("{COMMAND} --agent {} --on {event}", self.name())
    }

    /// The command an entry runs: Augment's script, or the command.
    fn runs(self, event: &str, home: &str) -> String {
        match self.script() {
            Some((path, _)) => format!("{}/{path} {event}", home.trim_end_matches('/')),
            None => self.command(event),
        }
    }

    /// kelve's entry for one event, as it goes in the agent's file.
    fn entry(self, event: &str, matcher: Option<&str>, home: &str) -> Value {
        let command = self.runs(event, home);
        let mut entry = match self.layout() {
            Layout::Flat => json!({ "command": command }),
            Layout::Nested { .. } | Layout::Named => {
                let mut hook = json!({ "type": "command", "command": command });
                if self == Agent::Gemini {
                    hook["name"] = json!("kelve");
                }
                if self == Agent::Antigravity && event == "PreInvocation" {
                    return hook;
                }
                json!({ "hooks": [hook] })
            }
            Layout::Owned => json!({}),
        };
        if let Some(m) = matcher {
            entry["matcher"] = json!(m);
        }
        entry
    }

    /// kelve's own file, for an agent that reads a folder of hook files.
    fn owned(self, home: &str) -> Value {
        match self {
            Agent::Copilot => {
                let mut hooks = Map::new();
                for (event, _) in self.events() {
                    let command = self.runs(event, home);
                    hooks.insert(
                        event.into(),
                        json!([{ "type": "command", "bash": command, "powershell": command, "timeoutSec": 10 }]),
                    );
                }
                json!({ "version": 1, "hooks": hooks })
            }
            _ => {
                let hooks: Vec<Value> = self
                    .events()
                    .into_iter()
                    .map(|(event, matcher)| {
                        let mut h = json!({
                            "name": format!("kelve {event}"),
                            "trigger": event,
                            "action": { "type": "command", "command": self.runs(event, home) },
                            "timeout": 10,
                            "enabled": true,
                        });
                        if let Some(m) = matcher {
                            h["matcher"] = json!(m);
                        }
                        h
                    })
                    .collect();
                json!({ "version": "v1", "hooks": hooks })
            }
        }
    }
}

/// Whether a piece of an agent's file is kelve's: it runs kelve's command,
/// or the one before it, or Augment's script.
fn is_kelves(v: &Value) -> bool {
    match v {
        Value::String(s) => s.starts_with(COMMAND) || s == BEFORE || s.contains("kelve-moment.sh"),
        Value::Array(a) => a.iter().any(is_kelves),
        Value::Object(o) => o.values().any(is_kelves),
        _ => false,
    }
}

/// A file, parsed: none for an empty one, an error for one that isn't a
/// JSON object, which kelve then leaves alone.
fn parse(agent: Agent, text: &str) -> Result<Map<String, Value>, String> {
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(format!(
            "{}'s hooks file isn't one kelve can read, so it's left as it is. Add the hook by hand, or fix the file and try again.",
            agent.shown()
        )),
    }
}

fn write(settings: &Map<String, Value>) -> String {
    let mut text = serde_json::to_string_pretty(settings).unwrap_or_else(|_| "{}".into());
    text.push('\n');
    text
}

fn unreadable(agent: Agent) -> String {
    format!(
        "{}'s hooks are in a shape kelve can't read, so they're left as they are.",
        agent.shown()
    )
}

/// Where an agent's events are, in its file, if anywhere.
fn events_of(agent: Agent, settings: &Map<String, Value>) -> Option<&Map<String, Value>> {
    match agent.layout() {
        Layout::Nested { under: None } => Some(settings),
        Layout::Nested { under: Some(key) } => settings.get(key).and_then(Value::as_object),
        Layout::Flat => settings.get("hooks").and_then(Value::as_object),
        Layout::Named => settings.get("kelve").and_then(Value::as_object),
        Layout::Owned => None,
    }
}

/// Whether an agent's file holds any of kelve's hook: then the person said
/// yes to it, and it's kept up to date with the events kelve runs on.
pub fn partly(agent: Agent, text: &str) -> bool {
    parse(agent, text).is_ok_and(|s| is_kelves(&Value::Object(s)))
}

/// Whether an agent's file holds kelve's hook, on every event it runs on,
/// for the tools it's for now.
pub fn installed(agent: Agent, text: &str) -> bool {
    let Ok(settings) = parse(agent, text) else {
        return false;
    };
    if let Layout::Owned = agent.layout() {
        // kelve's own file: every event it runs on is in it.
        return agent
            .events()
            .iter()
            .all(|(event, _)| text.contains(&format!("--on {event}")));
    }
    let Some(events) = events_of(agent, &settings) else {
        return false;
    };
    agent.events().iter().all(|(event, matcher)| {
        events
            .get(*event)
            .and_then(Value::as_array)
            .is_some_and(|e| {
                e.iter().any(|x| {
                    let line = x.to_string();
                    (line.contains(&format!("--on {event}"))
                        || line.contains(&format!("kelve-moment.sh {event}")))
                        && x.get("matcher").and_then(Value::as_str) == *matcher
                })
            })
    })
}

/// The file without kelve's entries, and nothing else changed.
fn without(agent: Agent, mut settings: Map<String, Value>) -> Result<Map<String, Value>, String> {
    if let Layout::Named = agent.layout() {
        settings.remove("kelve");
        return Ok(settings);
    }
    let key = match agent.layout() {
        Layout::Nested { under } => under,
        _ => Some("hooks"),
    };
    let container = match key {
        Some(k) => match settings.get_mut(k) {
            None => return Ok(settings),
            Some(Value::Object(o)) => o,
            Some(_) => return Err(unreadable(agent)),
        },
        None => &mut settings,
    };
    let events: Vec<String> = container.keys().cloned().collect();
    for event in events {
        if let Some(on) = container.get_mut(&event).and_then(Value::as_array_mut) {
            let had = on.len();
            on.retain(|e| !is_kelves(e));
            if on.is_empty() && had > 0 {
                container.remove(&event);
            }
        }
    }
    if let Some(k) = key
        && settings
            .get(k)
            .and_then(Value::as_object)
            .is_some_and(Map::is_empty)
    {
        settings.remove(k);
        if agent == Agent::Cursor && settings.len() == 1 && settings.contains_key("version") {
            settings.remove("version");
        }
    }
    Ok(settings)
}

/// The agent's file with kelve's hook in, once, on each of its events.
/// `home` is the home folder, for an entry that runs a script there.
pub fn install(agent: Agent, text: &str, home: &str) -> Result<String, String> {
    if let Layout::Owned = agent.layout() {
        return Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&agent.owned(home)).unwrap_or_default()
        ));
    }
    if installed(agent, text) {
        return Ok(text.to_string());
    }
    let mut settings = without(agent, parse(agent, text)?)?;
    if let Layout::Named = agent.layout() {
        let mut set = Map::new();
        for (event, matcher) in agent.events() {
            set.insert(event.into(), json!([agent.entry(event, matcher, home)]));
        }
        set.insert("enabled".into(), json!(true));
        settings.insert("kelve".into(), Value::Object(set));
        return Ok(write(&settings));
    }
    if agent == Agent::Cursor {
        settings.entry("version").or_insert(json!(1));
    }
    let container = match agent.layout() {
        Layout::Nested { under: None } => &mut settings,
        _ => {
            let hooks = settings.entry("hooks").or_insert_with(|| json!({}));
            hooks.as_object_mut().ok_or_else(|| unreadable(agent))?
        }
    };
    for (event, matcher) in agent.events() {
        let on = container.entry(event).or_insert_with(|| json!([]));
        on.as_array_mut()
            .ok_or_else(|| unreadable(agent))?
            .push(agent.entry(event, matcher, home));
    }
    Ok(write(&settings))
}

/// The agent's file with kelve's hook taken out, and nothing else; None
/// when the file is kelve's own, to be deleted.
pub fn remove(agent: Agent, text: &str) -> Result<Option<String>, String> {
    if let Layout::Owned = agent.layout() {
        return Ok(None);
    }
    let settings = parse(agent, text)?;
    if !is_kelves(&Value::Object(settings.clone())) {
        return Ok(Some(text.to_string()));
    }
    Ok(Some(write(&without(agent, settings)?)))
}

/// Claude Code's setting that has it keep summaries of its reasoning, which
/// the API otherwise leaves out: `showThinkingSummaries`, a boolean, off by
/// default, in any of its settings files (code.claude.com/docs/en/
/// settings-reference, 11 November 2026). kelve sets it in the person's
/// user settings with their yes at setup, so the session log has the
/// agent's reasons where it gave none in words. Codex keeps reasoning
/// summaries by default (`model_reasoning_summary`, `auto`), and Gemini CLI
/// its thoughts, so neither has a setting kelve changes.
pub const THINKING_SUMMARIES: &str = "showThinkingSummaries";

/// What setting reasoning summaries in Claude Code's settings came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Summaries {
    /// kelve set it: the settings, with it on.
    Set(String),
    /// The person has it on already: nothing changes, and it stays theirs.
    Theirs,
    /// The person has it off: kelve leaves their choice as it is.
    TheirsOff,
}

/// Claude Code's settings with reasoning summaries on, merged into what's
/// there, never replacing it; a value the person set is theirs.
pub fn ask_for_summaries(text: &str) -> Result<Summaries, String> {
    let mut settings = parse(Agent::Claude, text)?;
    match settings.get(THINKING_SUMMARIES) {
        Some(Value::Bool(true)) => Ok(Summaries::Theirs),
        Some(_) => Ok(Summaries::TheirsOff),
        None => {
            settings.insert(THINKING_SUMMARIES.into(), Value::Bool(true));
            Ok(Summaries::Set(write(&settings)))
        }
    }
}

/// Claude Code's settings without the reasoning summaries kelve set, and
/// nothing else changed; as they were when it isn't on.
pub fn stop_asking_for_summaries(text: &str) -> Result<String, String> {
    let mut settings = parse(Agent::Claude, text)?;
    if settings.get(THINKING_SUMMARIES) != Some(&Value::Bool(true)) {
        return Ok(text.to_string());
    }
    settings.remove(THINKING_SUMMARIES);
    Ok(write(&settings))
}

/// A moment in the agent's work, as kelve's server takes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Moment {
    /// `prompt`, `read`, `edit`, `ran`, `failed`, `next`: the agent is
    /// about to call its model, and can be given what was kept for it;
    /// `compacted`: its conversation was compacted; `start`: its session
    /// starts; `before`: it's about to use a tool, and takes text there; or
    /// `logged`: an event kelve only keeps in the session log.
    pub what: String,
    pub agent: String,
    pub session: String,
    pub cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The command it ran, as a key for knowing when the same thing passes,
    /// with secrets stripped; or the tool and the file. What the command
    /// printed and what an edit wrote never go here: the session log keeps
    /// only a clip of a tool's input and the first lines of an error
    /// (`step`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The tool it used, or is about to, as the agent names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// The agent can't be given text now: keep it for its next `next`.
    pub hold: bool,
    /// For `prompt`: what the person sent, when the agent's event says,
    /// short and with secrets stripped (`PROMPT`). Kept on the person's
    /// computer, to catch what they corrected.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// What the session log keeps of this event (`step`), when it keeps
    /// anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<Step>,
    /// Where the agent keeps its own transcript of the session, when its
    /// event says (`engine::transcript`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transcript: Option<String>,
    /// The tool call's id, as the agent names it, before it or after.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
}

/// What the session log keeps of one event in the agent's work: the
/// person's message, a tool call and how it ended, the agent's last
/// message as its turn ends, or that it compacted its conversation. Every
/// text is clipped and has its secrets stripped. Kept on the person's
/// computer, in order, a month (`store::session_log`); it leaves only as a
/// job's material, to the person's own model.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// `prompt`, `tool`, `turn_end` or `compacted` (`session::Kind`).
    pub kind: String,
    /// The tool call's id, as the agent names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// What the tool was given, as JSON, clipped (`STEP_INPUT`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    /// `ok` or `failed`, when the event says how it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
    /// How much its result held, in characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<i64>,
    /// The first lines of what a failed call said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The person's message, or the agent's last message of its turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The subagent it happened in, by the agent's id for it
    /// (`agent_id`, as Claude Code's hook gives it in a subagent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subagent: Option<String>,
}

/// The most of a tool's input the log keeps, in characters.
pub const STEP_INPUT: usize = 2_000;
/// The most of the agent's last message the log keeps, in characters.
pub const STEP_TEXT: usize = 4_000;

/// Whether an event comes after a tool call.
fn is_after_tool(on: &str) -> bool {
    let lower = on.to_lowercase();
    lower.starts_with("posttool") || lower == "aftertool"
}

/// What the session log keeps of an agent's event, if anything. Never
/// anything but the fields named here: not Cursor's `user_email`, nor
/// anything else the event carries.
pub fn step(on: &str, event: &Value) -> Option<Step> {
    let lower = on.to_lowercase();
    let subagent = first_str(event, &["agent_id"]);
    let kind = |k: crate::session::Kind| Step {
        kind: k.name().into(),
        subagent: subagent.clone(),
        ..Step::default()
    };
    use crate::session::Kind;
    if [
        "userpromptsubmit",
        "beforeagent",
        "userpromptsubmitted",
        "beforesubmitprompt",
    ]
    .contains(&lower.as_str())
    {
        return Some(Step {
            text: prompt_of(event),
            ..kind(Kind::Prompt)
        });
    }
    if lower == "postcompact"
        || lower == "sessionstart" && first_str(event, &["source"]).as_deref() == Some("compact")
    {
        return Some(kind(Kind::Compacted));
    }
    if ["stop", "afteragent", "afteragentresponse"].contains(&lower.as_str()) {
        let text = first_str(
            event,
            &["last_assistant_message", "prompt_response", "text"],
        )
        .map(|t| crate::text::clip(crate::redact::redact(&t).trim(), STEP_TEXT))
        .filter(|t| !t.is_empty());
        return Some(Step {
            text,
            ..kind(Kind::TurnEnd)
        });
    }
    if !is_after_tool(on) {
        return None;
    }
    let (tool, input, response) = call_of(event);
    let (failed, error) = failed_call(&lower, event, &input, &response);
    let error = failed
        .then(|| {
            error.or_else(|| {
                ["stderr", "error", "output", "stdout", "llmContent"]
                    .iter()
                    .filter_map(|k| response.get(*k).and_then(Value::as_str))
                    .chain(response.as_str())
                    .find(|t| !t.trim().is_empty())
                    .map(str::to_string)
            })
        })
        .flatten()
        .map(|e| crate::session::error_lines(&e))
        .filter(|e| !e.is_empty());
    let input = (!input.is_null()).then(|| {
        let text = serde_json::to_string(&crate::redact::redact_value(&input)).unwrap_or_default();
        crate::text::clip(&crate::redact::redact(&text), STEP_INPUT)
    });
    let call = call_id(event);
    Some(Step {
        call,
        tool: (!tool.is_empty()).then_some(tool),
        input,
        ended: Some(if failed { "failed" } else { "ok" }.into()),
        size: size_of(&response),
        error,
        ..kind(Kind::Tool)
    })
}

/// How much a tool's result held, in characters: its text where it has
/// text, else all of it as JSON; None when the event has none.
fn size_of(response: &Value) -> Option<i64> {
    let count = |s: &str| i64::try_from(s.chars().count()).unwrap_or(i64::MAX);
    match response {
        Value::Null => None,
        Value::String(s) => Some(count(s)),
        other => {
            let texts: Vec<&str> = ["stdout", "stderr", "output", "content", "llmContent"]
                .iter()
                .filter_map(|k| other.get(*k).and_then(Value::as_str))
                .collect();
            Some(if texts.is_empty() {
                count(&other.to_string())
            } else {
                texts.iter().map(|t| count(t)).sum()
            })
        }
    }
}

/// Where the agent keeps its transcript, as its event says: an absolute
/// path, or none.
pub fn transcript_of(event: &Value) -> Option<String> {
    first_str(event, &["transcript_path", "transcriptPath"])
        .filter(|p| p.starts_with('/') || p.chars().nth(1) == Some(':'))
}

/// A tool call's id, as the agent's event names it.
fn call_id(event: &Value) -> Option<String> {
    first_str(event, &["tool_use_id", "toolUseId", "tool_call_id"])
        .or_else(|| event.get("toolCall").and_then(|c| first_str(c, &["id"])))
}

/// A tool call's name, what it was given and what came back, from each
/// agent's after-tool event.
fn call_of(event: &Value) -> (String, Value, Value) {
    let call = event.get("toolCall");
    let input = unstring(
        ["tool_input", "toolArgs"]
            .iter()
            .find_map(|k| event.get(*k))
            .or_else(|| call.and_then(|c| c.get("args")))
            .unwrap_or(&Value::Null),
    );
    let tool = first_str(event, &["tool_name", "toolName"])
        .or_else(|| call.and_then(|c| first_str(c, &["name"])))
        .unwrap_or_default();
    let response = unstring(
        ["tool_response", "tool_output", "toolResult", "tool_result"]
            .iter()
            .find_map(|k| event.get(*k))
            .unwrap_or(&Value::Null),
    );
    (tool, input, response)
}

/// Whether a tool call failed: the event says so, or an error came with
/// it, or the command exited badly; and the error, when one came.
fn failed_call(
    lower: &str,
    event: &Value,
    input: &Value,
    response: &Value,
) -> (bool, Option<String>) {
    let ran = first_str(input, &["command", "CommandLine", "command_line", "cmd"])
        .filter(|c| !c.contains("*** Begin Patch"))
        .map(|c| c.trim().to_string());
    let error = first_str(event, &["error", "error_message", "tool_error"]).or_else(|| {
        response
            .get("error")
            .and_then(Value::as_str)
            .filter(|e| !e.is_empty())
            .map(str::to_string)
    });
    let bad_result = response
        .get("resultType")
        .or_else(|| response.get("result_type"))
        .and_then(Value::as_str)
        .is_some_and(|r| r != "success");
    let failed = lower.contains("failure")
        || error.is_some()
        || exit_code(response).is_some_and(|c| c != 0)
        || bad_result
        || response.get("interrupted").and_then(Value::as_bool) == Some(true)
        || ran
            .as_deref()
            .is_some_and(|c| failed_behind_filter(c, response));
    (failed, error)
}

/// The most of the person's message the hook passes on, in characters.
pub const PROMPT: usize = 4_000;

/// What the person sent, as each agent's prompt event gives it: `prompt`
/// in most (Claude Code, Codex, Gemini's BeforeAgent, Qwen, Qoder, Droid,
/// Kiro, Copilot), `user_prompt` or `userPrompt` in others. Short, secrets
/// stripped; None when there's none.
fn prompt_of(event: &Value) -> Option<String> {
    let text = first_str(event, &["prompt", "user_prompt", "userPrompt"])?;
    let text = crate::text::clip(crate::redact::redact(&text).trim(), PROMPT);
    (!text.is_empty()).then_some(text)
}

const READS: [&str; 8] = [
    "read",
    "read_file",
    "view",
    "view_file",
    "fs_read",
    "readfile",
    "open",
    "cat",
];
const EDITS: [&str; 17] = [
    "edit",
    "write",
    "multiedit",
    "notebookedit",
    "apply_patch",
    "applypatch",
    "write_file",
    "replace",
    "create",
    "str-replace-editor",
    "save-file",
    "replace_file_content",
    "multi_replace_file_content",
    "write_to_file",
    "fs_write",
    "replace_in_file",
    "edit_file",
];
const SHELLS: [&str; 10] = [
    "bash",
    "shell",
    "run_shell_command",
    "powershell",
    "launch-process",
    "run_command",
    "execute_bash",
    "execute",
    "execute_command",
    "exec_command",
];

/// What a pipe's last stage can be that only shows some of what came
/// before: the command exits as it does, whatever came before did.
const FILTERS: [&str; 10] = [
    "tail", "head", "grep", "rg", "less", "more", "cat", "tee", "sed", "awk",
];

/// What a command can start with that only reads or searches: its output
/// may say "error" without anything having failed.
const LOOKS: [&str; 16] = [
    "cat", "grep", "rg", "find", "ls", "git", "echo", "printf", "sed", "awk", "head", "tail", "jq",
    "wc", "diff", "less",
];

/// A command's stages, split at each pipe outside quotes: `a | b` is two,
/// `a || b` one.
fn stages(command: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut quote) = (0, None);
    let bytes = command.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        match (quote, b) {
            (None, b'\'' | b'"') => quote = Some(b),
            (Some(q), _) if b == q => quote = None,
            (None, b'|') if bytes.get(i + 1) != Some(&b'|') && (i == 0 || bytes[i - 1] != b'|') => {
                out.push(command[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(command[start..].trim());
    out
}

/// The commands run one after another (`a && b`, `a; b`), split outside
/// quotes, each trimmed.
fn commands(command: &str) -> Vec<&str> {
    let bytes = command.as_bytes();
    let (mut start, mut quote) = (0, None);
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        match (quote, b) {
            (None, b'\'' | b'"') => quote = Some(b),
            (Some(q), _) if b == q => quote = None,
            (None, b';') => {
                out.push(command[start..i].trim());
                start = i + 1;
            }
            (None, b'&') if bytes.get(i + 1) == Some(&b'&') => {
                out.push(command[start..i].trim());
                start = i + 2;
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(command[start.min(command.len())..].trim());
    out.retain(|c| !c.is_empty());
    out
}

/// The command that matters of several run one after another: the last
/// that does something besides moving, reading or searching (`ls; cargo
/// test | tail; ls` is `cargo test | tail`), else the last. And whether
/// others follow it, so the whole's exit isn't its own.
fn main_command(command: &str) -> (&str, bool) {
    let all = commands(command);
    let looks = |c: &str| {
        let first = first_word(stages(c).first().copied().unwrap_or_default());
        first == "cd" || LOOKS.contains(&first)
    };
    match all.iter().rposition(|c| !looks(c)) {
        Some(at) => (all[at], at + 1 < all.len()),
        None => (all.last().copied().unwrap_or(command.trim()), false),
    }
}

fn first_word(stage: &str) -> &str {
    stage.split_whitespace().next().unwrap_or_default()
}

/// Whether a command's last stage is a filter: then its exit code is the
/// filter's, and says nothing of the rest.
fn filtered(command: &str) -> bool {
    let s = stages(command);
    s.len() > 1 && s.last().is_some_and(|l| FILTERS.contains(&first_word(l)))
}

static CD: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| crate::text::re(r"^cd\s+\S+\s*&&\s*"));
static REDIRECT: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| crate::text::re(r"\s+\d?>&\d|\s+\d?>\s*/dev/null"));

/// A command as kelve knows it again, when the same thing is run once more:
/// the last of several run one after another, without moving into a folder
/// first, what only shows part of its output, or where its errors go.
/// `cd app && cargo test 2>&1 | tail -40` is `cargo test`, as `cargo test |
/// head` and `ls && cargo test` are.
pub fn command_key(command: &str) -> String {
    let mut c = main_command(command).0;
    while let Some(m) = CD.find(c) {
        c = &c[m.end()..];
    }
    let mut s = stages(c);
    while s.len() > 1 && s.last().is_some_and(|l| FILTERS.contains(&first_word(l))) {
        s.pop();
    }
    let c = REDIRECT.replace_all(&s.join(" | "), "").to_string();
    c.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A line that says something failed, as build and test tools print it.
static FAILURE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(
        r"(?m)^\s*(?:error(?:\[[A-Z]*\d+\])?:|test result: FAILED|FAILED\b|FAIL\b|--- FAIL|Traceback \(most recent call last\)|npm ERR!|fatal:|[A-Z]\w*(?:Error|Exception):)|\berror TS\d+:",
    )
});

/// Whether what a command printed shows it failed, when its exit code
/// can't: it was piped into a filter, or other commands followed it, and it
/// didn't only read or search.
fn failed_behind_filter(command: &str, response: &Value) -> bool {
    let (main, followed) = main_command(command);
    let first = stages(main)
        .first()
        .map(|s| first_word(CD.replace(s, "").as_ref()).to_string())
        .unwrap_or_default();
    if !(filtered(main) || followed) || LOOKS.contains(&first.as_str()) {
        return false;
    }
    let text = ["stdout", "stderr", "output"]
        .iter()
        .filter_map(|k| response.get(*k).and_then(Value::as_str))
        .chain(response.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    FAILURE.is_match(&text)
}

/// The first of these fields that holds text, at the top of a value.
fn first_str(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().filter_map(|k| v.get(*k)).find_map(|x| {
        x.as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
    })
}

/// A value, or the JSON a string of it holds.
fn unstring(v: &Value) -> Value {
    match v {
        Value::String(s) => serde_json::from_str(s).unwrap_or_else(|_| v.clone()),
        other => other.clone(),
    }
}

/// The files a patch touches: Codex's `*** Update File: <path>`.
fn patched(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            ["*** Update File:", "*** Add File:"]
                .iter()
                .find_map(|p| l.strip_prefix(p))
                .map(|p| p.trim().to_string())
        })
        .collect()
}

/// The file a shell command only reads, when that's all it does:
/// `cat src/x.rs`, `sed -n '1,40p' src/x.rs`, `head src/x.rs`.
fn read_by(command: &str) -> Option<String> {
    let words: Vec<&str> = command.split_whitespace().collect();
    let (&first, rest) = words.split_first()?;
    if command.contains(['|', '>', ';', '&'])
        || !["cat", "head", "tail", "sed", "nl", "less", "bat"].contains(&first)
    {
        return None;
    }
    let files: Vec<&str> = rest
        .iter()
        .copied()
        .filter(|w| {
            !w.starts_with('-') && !w.starts_with('\'') && !w.starts_with('"') && w.contains('.')
        })
        .collect();
    match files.as_slice() {
        [one] => Some(one.trim_matches(['\'', '"']).to_string()),
        _ => None,
    }
}

/// The exit code a tool's response says, when it says one.
fn exit_code(response: &Value) -> Option<i64> {
    for k in ["exit_code", "exitCode", "exit", "returnCode", "code"] {
        if let Some(c) = response.get(k).and_then(Value::as_i64) {
            return Some(c);
        }
    }
    if let Some(c) = response
        .get("metadata")
        .and_then(|m| m.get("exit"))
        .and_then(Value::as_i64)
    {
        return Some(c);
    }
    let text = response.as_str().map(str::to_string).or_else(|| {
        first_str(
            response,
            &["output", "stdout", "textResultForLlm", "llmContent"],
        )
    })?;
    let lower = text.to_lowercase();
    for p in ["exit code:", "exit code", "exit status", "exited with code"] {
        if let Some(at) = lower.find(p) {
            let n: String = lower[at + p.len()..]
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(n) = n.parse() {
                return Some(n);
            }
        }
    }
    None
}

/// A command's words, as the shell splits them: at spaces outside quotes,
/// the quotes taken off. `git -c user.name='Ada Lovelace' commit` is four.
fn words(command: &str) -> Vec<String> {
    let (mut out, mut word, mut quote, mut any) = (Vec::new(), String::new(), None, false);
    for c in command.chars() {
        match (quote, c) {
            (None, '\'' | '"') => (quote, any) = (Some(c), true),
            (Some(q), _) if c == q => quote = None,
            (None, c) if c.is_whitespace() => {
                if any {
                    out.push(std::mem::take(&mut word));
                }
                any = false;
            }
            _ => {
                word.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(word);
    }
    out
}

/// The folder a command moves to before it does anything else: `cd x &&
/// cargo test` works in `x`.
pub fn moved_to(command: &str) -> Option<String> {
    let first = commands(command).into_iter().next()?;
    match words(first).as_slice() {
        [cd, dir] if cd == "cd" => Some(dir.clone()),
        _ => None,
    }
}

/// An agent's event, as one of kelve's moments: None for one kelve has
/// nothing for. `on` is the event, as the installed command names it. Each
/// carries what the session log keeps of it (`step`) and where the
/// agent's transcript is; an event kelve only logs is a moment `logged`.
pub fn moment(agent: Agent, on: &str, event: &Value) -> Option<Moment> {
    let step = step(on, event);
    let transcript = transcript_of(event);
    let mut m = match kelves_moment(agent, on, event) {
        Some(m) => m,
        None => {
            step.as_ref()?;
            // Where and whose: as kelve's own moment would have them.
            let mut m = kelves_moment(agent, "UserPromptSubmit", event)?;
            m.what = "logged".into();
            m.prompt = None;
            m
        }
    };
    m.step = step;
    m.transcript = transcript;
    Some(m)
}

/// An agent's event, as kelve acts on it: None for one it has nothing for.
fn kelves_moment(agent: Agent, on: &str, event: &Value) -> Option<Moment> {
    let session = first_str(
        event,
        &[
            "session_id",
            "sessionId",
            "conversation_id",
            "conversationId",
            "taskId",
        ],
    )
    .unwrap_or_default();
    let root = ["workspace_roots", "workspacePaths", "workspaceRoots"]
        .iter()
        .find_map(|k| {
            event
                .get(*k)
                .and_then(|v| v.get(0))
                .and_then(Value::as_str)
                .map(str::to_string)
        });
    let call = event.get("toolCall");
    let input = unstring(
        ["tool_input", "toolArgs"]
            .iter()
            .find_map(|k| event.get(*k))
            .or_else(|| call.and_then(|c| c.get("args")))
            .unwrap_or(&Value::Null),
    );
    let cwd = first_str(event, &["cwd"])
        .or_else(|| first_str(&input, &["Cwd", "cwd"]))
        .or(root)
        .unwrap_or_default();
    let mut m = Moment {
        agent: agent.name().into(),
        session,
        cwd,
        ..Moment::default()
    };
    let lower = on.to_lowercase();
    if ["userpromptsubmit", "beforeagent", "userpromptsubmitted"].contains(&lower.as_str()) {
        m.what = "prompt".into();
        m.prompt = prompt_of(event);
        return Some(m);
    }
    if lower == "preinvocation" {
        m.what = "next".into();
        return Some(m);
    }
    // The conversation was compacted: what the session was given is
    // forgotten, and given again. A session starting for any other reason
    // is nothing to kelve: its first message says so.
    if lower == "postcompact"
        || lower == "sessionstart" && first_str(event, &["source"]).as_deref() == Some("compact")
    {
        m.what = "compacted".into();
        return Some(m);
    }
    // Any other start: the session's, where kelve's hook runs on it.
    if lower == "sessionstart" {
        m.what = "start".into();
        return Some(m);
    }
    // Before a tool: only where the agent takes text there. A hook from an
    // older kelve sent it before every command, for another reason: that's
    // nothing now.
    let before = lower == "pretooluse";
    if before
        && agent
            .before_tool()
            .is_none_or(|(e, _)| !e.eq_ignore_ascii_case(on))
    {
        return None;
    }
    let (tool, _, response) = call_of(event);
    if !tool.is_empty() {
        m.tool = Some(tool.clone());
    }
    // A tool kelve's hook runs on only to log it.
    if agent.logs_every_tool() && !agent.acts_on(on, &tool) {
        return None;
    }
    let t = tool.to_lowercase();
    let t = t.rsplit("__").next().unwrap_or(&t).to_string();
    let file = first_str(
        &input,
        &[
            "file_path",
            "filePath",
            "path",
            "AbsolutePath",
            "TargetFile",
            "notebook_path",
            "target_file",
        ],
    )
    .or_else(|| first_str(event, &["file_path"]))
    .or_else(|| {
        ["command", "patch", "input"]
            .iter()
            .filter_map(|k| input.get(*k).and_then(Value::as_str))
            .chain(input.as_str())
            .find_map(|t| patched(t).into_iter().next())
    });
    // kelve's own tools: what goes wrong there is kelve's to say, not a
    // problem in the work.
    if tool.to_lowercase().starts_with("mcp__kelve") {
        return None;
    }
    let ran = first_str(&input, &["command", "CommandLine", "command_line", "cmd"])
        .filter(|c| !c.contains("*** Begin Patch"))
        .map(|c| c.trim().to_string());
    // A command that moves first (`cd x && …`) works there, as in another
    // worktree: that's the folder its moment is about.
    if let Some(dir) = ran.as_deref().and_then(moved_to) {
        m.cwd = absolute(&m.cwd, &dir);
    }
    // Stripped of secrets: `export TOKEN=… && curl` is typed with them in.
    let command = ran
        .as_deref()
        .map(|c| crate::redact::redact(&command_key(c)));
    m.call = call_id(event);
    // About to use it: the file or the command.
    if before {
        m.what = "before".into();
        if SHELLS.contains(&t.as_str()) && command.is_some() {
            m.file = command
                .as_deref()
                .and_then(read_by)
                .map(|f| absolute(&m.cwd, &f));
            m.command = Some(command?);
        } else {
            m.file = Some(absolute(&m.cwd, &file?));
            m.command = Some(format!("{tool} {}", m.file.as_deref().unwrap_or_default()));
        }
        return Some(m);
    }
    // Failed: the event says so, or an error came with it, or the command
    // exited badly.
    let (failed, _) = failed_call(&lower, event, &input, &response);
    m.hold = agent == Agent::Antigravity;
    if failed {
        m.what = "failed".into();
        m.command = command.or_else(|| file.as_ref().map(|f| format!("{tool} {f}")));
        return Some(m);
    }
    if SHELLS.contains(&t.as_str()) {
        let command = command?;
        match read_by(&command) {
            Some(f) => {
                m.what = "read".into();
                m.file = Some(absolute(&m.cwd, &f));
            }
            None => m.what = "ran".into(),
        }
        m.command = Some(command);
        return Some(m);
    }
    let what = if READS.contains(&t.as_str()) {
        "read"
    } else if EDITS.contains(&t.as_str()) {
        "edit"
    } else {
        return None;
    };
    m.what = what.into();
    m.file = Some(absolute(&m.cwd, &file?));
    m.command = Some(format!("{tool} {}", m.file.as_deref().unwrap_or_default()));
    Some(m)
}

/// A path, made absolute against the folder the agent works in. One from
/// the home folder (`~/x`) stays as it is: kelve knows where home is.
fn absolute(cwd: &str, path: &str) -> String {
    if path.starts_with('/')
        || path == "~"
        || path.starts_with("~/")
        || path.chars().nth(1) == Some(':')
        || cwd.is_empty()
    {
        path.to_string()
    } else {
        format!(
            "{}/{}",
            cwd.trim_end_matches('/'),
            path.trim_start_matches("./")
        )
    }
}

/// The most kelve says at one moment, where an agent's docs say no more
/// (`Agent::most`).
pub const MOST: usize = 6000;

/// What the hook prints for kelve's text, as the agent takes it; None for
/// nothing.
pub fn reply(agent: Agent, on: &str, text: &str) -> Option<String> {
    let text = crate::text::clip(text.trim(), agent.most());
    if text.is_empty() {
        return None;
    }
    let lower = on.to_lowercase();
    let prompt = lower == "userpromptsubmit";
    Some(match agent {
        Agent::Kiro => text,
        Agent::Cursor => json!({ "additional_context": text }).to_string(),
        Agent::Copilot => json!({ "additionalContext": text }).to_string(),
        Agent::Antigravity if lower == "preinvocation" => {
            json!({ "injectSteps": [{ "ephemeralMessage": text }] }).to_string()
        }
        Agent::Antigravity => return None,
        Agent::Gemini => {
            json!({ "hookSpecificOutput": { "hookEventName": on, "additionalContext": text } })
                .to_string()
        }
        _ if prompt => text,
        _ => json!({ "hookSpecificOutput": { "hookEventName": on, "additionalContext": text } })
            .to_string(),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// What kelve acts on at an event, as before the session log: the
    /// moment without what the log keeps, and none for an event only
    /// logged. The log has its own tests, below.
    fn moment(agent: Agent, on: &str, event: &Value) -> Option<Moment> {
        let m = super::moment(agent, on, event)?;
        (m.what != "logged").then_some(Moment {
            step: None,
            transcript: None,
            ..m
        })
    }

    const THEIRS: &str = r#"{
  "model": "opus",
  "hooks": {
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "echo hi" }] }],
    "Stop": [{ "hooks": [{ "type": "command", "command": "say done" }] }]
  }
}"#;

    const HOME: &str = "/Users/sam";

    #[test]
    fn a_hook_from_an_older_kelve_is_kelves_but_not_up_to_date() {
        let older = r#"{"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"kelve moment --agent claude --on UserPromptSubmit"}]}],"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}}"#;
        assert!(partly(Agent::Claude, older));
        assert!(!installed(Agent::Claude, older));
        let now = install(Agent::Claude, older, HOME).unwrap();
        assert!(installed(Agent::Claude, &now));
        assert!(now.contains("say done"), "theirs kept");
        assert!(!partly(
            Agent::Claude,
            r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}}"#
        ));
    }

    #[test]
    fn a_hook_from_before_compaction_events_is_brought_up_to_date() {
        // Every agent with an event after compacting has kelve's on it.
        for agent in Agent::ALL {
            let Some((event, matcher)) = agent.after_compacting() else {
                continue;
            };
            let now = install(agent, "", HOME).unwrap();
            assert!(installed(agent, &now), "{}", agent.name());
            assert!(now.contains(&format!("--on {event}")), "{}", agent.name());
            // Where it's a session start, every start runs kelve's hook.
            if let Some(m) = matcher
                && agent.on_start() != Some(event)
            {
                assert!(now.contains(&format!("\"matcher\": \"{m}\"")), "{now}");
            }
        }
        // Claude Code's, as setup wrote it before: kelve's on its other
        // events only. Not up to date, and once it is, nothing twice.
        let older = install(Agent::Claude, "", HOME).unwrap();
        let mut v: Value = serde_json::from_str(&older).unwrap();
        v["hooks"].as_object_mut().unwrap().remove("SessionStart");
        let older = v.to_string();
        assert!(partly(Agent::Claude, &older) && !installed(Agent::Claude, &older));
        let now = install(Agent::Claude, &older, HOME).unwrap();
        assert!(installed(Agent::Claude, &now));
        let v: Value = serde_json::from_str(&now).unwrap();
        assert_eq!(v["hooks"]["SessionStart"].as_array().unwrap().len(), 1);
        assert_eq!(v["hooks"]["SessionStart"][0].get("matcher"), None);
        assert_eq!(v["hooks"]["UserPromptSubmit"].as_array().unwrap().len(), 1);
        // Kiro's own file, written before PostCompact.
        let kiro = install(Agent::Kiro, "", HOME).unwrap();
        let older = kiro.replace("--on PostCompact", "--on PostToolUse");
        assert!(partly(Agent::Kiro, &older) && !installed(Agent::Kiro, &older));
        for agent in [
            Agent::Gemini,
            Agent::Cursor,
            Agent::Copilot,
            Agent::Augment,
            Agent::Antigravity,
        ] {
            assert_eq!(agent.after_compacting(), None);
        }
    }

    #[test]
    fn a_compaction_is_a_moment_and_so_is_any_other_start() {
        let compact = json!({ "session_id": "s", "cwd": "/w", "source": "compact" });
        for agent in [
            Agent::Claude,
            Agent::Codex,
            Agent::Qwen,
            Agent::Droid,
            Agent::Qoder,
        ] {
            let m = moment(agent, "SessionStart", &compact).unwrap();
            assert_eq!((m.what.as_str(), m.session.as_str()), ("compacted", "s"));
        }
        let startup = json!({ "session_id": "s", "cwd": "/w", "source": "startup" });
        assert_eq!(
            moment(Agent::Codex, "SessionStart", &startup).unwrap().what,
            "start"
        );
        let kiro = json!({ "session_id": "k", "cwd": "/w", "summary": "…" });
        assert_eq!(
            moment(Agent::Kiro, "PostCompact", &kiro).unwrap().what,
            "compacted"
        );
        // What's said then is added as each agent takes it.
        assert_eq!(
            reply(Agent::Codex, "SessionStart", "rules").unwrap(),
            json!({ "hookSpecificOutput": { "hookEventName": "SessionStart", "additionalContext": "rules" } }).to_string()
        );
        assert_eq!(reply(Agent::Kiro, "PostCompact", "rules").unwrap(), "rules");
    }

    #[test]
    fn a_session_start_and_before_a_tool_are_installed_where_agents_take_text_there() {
        for agent in Agent::ALL {
            let text = install(agent, "", HOME).unwrap();
            assert!(installed(agent, &text), "{}", agent.name());
            if let Some(start) = agent.on_start() {
                assert!(text.contains(&format!("--on {start}")), "{}", agent.name());
            }
            match agent.before_tool() {
                Some((event, _)) => assert!(text.contains(&format!("--on {event}"))),
                None => assert!(!text.contains("--on PreToolUse"), "{}", agent.name()),
            }
        }
        // Claude Code and Codex have every moment.
        for agent in [Agent::Claude, Agent::Codex] {
            assert!(agent.on_start().is_some() && agent.before_tool().is_some());
            assert!(agent.after_compacting().is_some());
        }
        // One SessionStart entry, on every start, compactions with them.
        let claude: Value =
            serde_json::from_str(&install(Agent::Claude, "", HOME).unwrap()).unwrap();
        assert_eq!(claude["hooks"]["SessionStart"].as_array().unwrap().len(), 1);
        assert_eq!(
            claude["hooks"]["PreToolUse"][0]["matcher"],
            "Read|Edit|Write|MultiEdit|NotebookEdit|Bash"
        );
        // A hook installed before them is brought up to date.
        let older = install(Agent::Codex, "", HOME)
            .unwrap()
            .replace("--on PreToolUse", "--on PostToolUse");
        assert!(partly(Agent::Codex, &older) && !installed(Agent::Codex, &older));
        for agent in [Agent::Kiro, Agent::Augment, Agent::Antigravity] {
            assert_eq!(agent.on_start(), None);
        }
    }

    #[test]
    fn before_a_tool_is_the_file_or_the_command_it_is_about_to_use() {
        let at = |agent, tool: &str, input: Value| {
            moment(
                agent,
                "PreToolUse",
                &json!({ "session_id": "s", "cwd": "/w", "tool_name": tool, "tool_input": input }),
            )
        };
        let read = at(Agent::Claude, "Read", json!({ "file_path": "src/lib.rs" })).unwrap();
        assert_eq!(
            (
                read.what.as_str(),
                read.file.as_deref(),
                read.tool.as_deref()
            ),
            ("before", Some("/w/src/lib.rs"), Some("Read"))
        );
        let ran = at(
            Agent::Codex,
            "Bash",
            json!({ "command": "cargo add walkdir" }),
        )
        .unwrap();
        assert_eq!(
            (ran.what.as_str(), ran.command.as_deref(), ran.file),
            ("before", Some("cargo add walkdir"), None)
        );
        let patch =
            "*** Begin Patch\n*** Update File: Cargo.toml\n@@\n+walkdir = \"2\"\n*** End Patch";
        let edit = at(Agent::Codex, "apply_patch", json!({ "command": patch })).unwrap();
        assert_eq!(edit.file.as_deref(), Some("/w/Cargo.toml"));
        let qwen = at(Agent::Qwen, "read_file", json!({ "path": "/w/a.md" })).unwrap();
        assert_eq!(qwen.what, "before");
        // Nothing to log before a call: the call is logged once it ends.
        assert!(
            super::moment(
                Agent::Claude,
                "PreToolUse",
                &json!({ "session_id": "s", "cwd": "/w", "tool_name": "Read", "tool_input": { "file_path": "/w/a" } })
            )
            .unwrap()
            .step
            .is_none()
        );
        // Said as each agent takes it there, and at the start.
        assert_eq!(
            reply(Agent::Claude, "PreToolUse", "records").unwrap(),
            json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "additionalContext": "records" } }).to_string()
        );
        assert_eq!(
            reply(Agent::Cursor, "sessionStart", "records").unwrap(),
            json!({ "additional_context": "records" }).to_string()
        );
        assert_eq!(
            reply(Agent::Copilot, "sessionStart", "records").unwrap(),
            json!({ "additionalContext": "records" }).to_string()
        );
        let start = moment(
            Agent::Cursor,
            "sessionStart",
            &json!({ "session_id": "c", "workspace_roots": ["/w"] }),
        )
        .unwrap();
        assert_eq!((start.what.as_str(), start.cwd.as_str()), ("start", "/w"));
    }

    #[test]
    fn claude_code_is_given_up_to_its_documented_limit_and_the_rest_up_to_kelves() {
        let long = "x".repeat(20_000);
        let said = |agent| {
            reply(agent, "UserPromptSubmit", &long)
                .unwrap()
                .chars()
                .count()
        };
        assert_eq!(said(Agent::Claude), 10_000);
        assert_eq!(said(Agent::Codex), MOST);
        assert_eq!(said(Agent::Kiro), MOST);
    }

    #[test]
    fn it_adds_its_own_entries_once_and_leaves_the_rest() {
        let with = install(Agent::Claude, THEIRS, HOME).unwrap();
        assert!(installed(Agent::Claude, &with));
        let v: Value = serde_json::from_str(&with).unwrap();
        assert_eq!(v["model"], "opus");
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "say done");
        assert_eq!(v["hooks"]["UserPromptSubmit"].as_array().unwrap().len(), 2);
        assert_eq!(
            v["hooks"]["PostToolUse"][0]["hooks"][0]["command"],
            "kelve moment --agent claude --on PostToolUse"
        );
        // Every tool, for the session log.
        assert!(v["hooks"]["PostToolUse"][0].get("matcher").is_none());
        assert_eq!(install(Agent::Claude, &with, HOME).unwrap(), with, "once");
        let without = remove(Agent::Claude, &with).unwrap().unwrap();
        assert!(!installed(Agent::Claude, &without));
        let v: Value = serde_json::from_str(&without).unwrap();
        assert_eq!(
            v["hooks"]["UserPromptSubmit"][0]["hooks"][0]["command"],
            "echo hi"
        );
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "say done");
    }

    #[test]
    fn the_hook_from_before_gives_way_to_this_one() {
        let before = r#"{ "hooks": { "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "kelve notes --waiting" }] }], "PostToolUse": [{ "hooks": [{ "type": "command", "command": "kelve moment" }] }] } }"#;
        assert!(!installed(Agent::Claude, before));
        let with = install(Agent::Claude, before, HOME).unwrap();
        let v: Value = serde_json::from_str(&with).unwrap();
        assert_eq!(v["hooks"]["UserPromptSubmit"].as_array().unwrap().len(), 1);
        assert_eq!(v["hooks"]["PostToolUse"].as_array().unwrap().len(), 1);
        let gone = remove(Agent::Claude, before).unwrap().unwrap();
        assert_eq!(serde_json::from_str::<Value>(&gone).unwrap(), json!({}));
    }

    #[test]
    fn every_agent_gets_its_own_shape_and_loses_it_again() {
        for agent in Agent::ALL {
            let with = install(agent, "", HOME).unwrap();
            assert!(installed(agent, &with), "{}", agent.name());
            match remove(agent, &with).unwrap() {
                None => assert!(
                    matches!(agent, Agent::Copilot | Agent::Kiro),
                    "{}",
                    agent.name()
                ),
                Some(gone) => assert_eq!(
                    serde_json::from_str::<Value>(&gone).unwrap(),
                    json!({}),
                    "{}",
                    agent.name()
                ),
            }
        }
        let cursor: Value =
            serde_json::from_str(&install(Agent::Cursor, "", HOME).unwrap()).unwrap();
        assert_eq!(cursor["version"], 1);
        assert_eq!(
            cursor["hooks"]["postToolUseFailure"][0]["command"],
            "kelve moment --agent cursor --on postToolUseFailure"
        );
        let droid: Value = serde_json::from_str(&install(Agent::Droid, "", HOME).unwrap()).unwrap();
        assert!(
            droid["PostToolUse"][0]["matcher"]
                .as_str()
                .unwrap()
                .contains("Execute")
        );
        let gravity: Value = serde_json::from_str(
            &install(Agent::Antigravity, r#"{"theirs":{"Stop":[]}}"#, HOME).unwrap(),
        )
        .unwrap();
        assert_eq!(
            gravity["kelve"]["PreInvocation"][0]["command"],
            "kelve moment --agent antigravity --on PreInvocation"
        );
        assert!(gravity["theirs"].is_object(), "theirs stays");
        let augment: Value =
            serde_json::from_str(&install(Agent::Augment, "", HOME).unwrap()).unwrap();
        assert_eq!(
            augment["hooks"]["PostToolUse"][0]["hooks"][0]["command"],
            "/Users/sam/.augment/hooks/kelve-moment.sh PostToolUse"
        );
        assert!(install(Agent::Codex, "{ not json", HOME).is_err());
    }

    #[test]
    fn each_agents_events_read_as_kelves_moments() {
        let claude = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Read", "tool_input": { "file_path": "/w/src/a.rs" } });
        let m = moment(Agent::Claude, "PostToolUse", &claude).unwrap();
        assert_eq!(
            (m.what.as_str(), m.file.as_deref()),
            ("read", Some("/w/src/a.rs"))
        );
        let failed = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "cargo test" }, "error": "Exit code 101\nerror[E0425]: cannot find" });
        let m = moment(Agent::Claude, "PostToolUseFailure", &failed).unwrap();
        assert_eq!(
            (m.what.as_str(), m.command.as_deref()),
            ("failed", Some("cargo test"))
        );
        // Piped into a filter, a command exits as the filter does: what it
        // printed says it failed, and run again with another filter it's
        // the same command.
        let piped = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "cargo test 2>&1 | tail -40" }, "tool_response": { "stdout": "   Compiling dice v0.1.0\nerror: expected identifier, found reserved keyword `gen`\nerror: could not compile `dice`", "stderr": "" } });
        let m = moment(Agent::Claude, "PostToolUse", &piped).unwrap();
        assert_eq!(
            (m.what.as_str(), m.command.as_deref()),
            ("failed", Some("cargo test"))
        );
        let passed = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "cd /w && cargo test 2>&1 | tail -15" }, "tool_response": { "stdout": "test result: ok. 2 passed; 0 failed", "stderr": "" } });
        let m = moment(Agent::Claude, "PostToolUse", &passed).unwrap();
        assert_eq!(
            (m.what.as_str(), m.command.as_deref()),
            ("ran", Some("cargo test"))
        );
        // Run after something else, it's known by what it ran last.
        let after = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "ls -R | head -50 && python3 -m unittest 2>&1 | tail -30" }, "tool_response": { "stdout": "a.py\nFAIL: test_x (tests.T.test_x)\nAssertionError: Lists differ: ['a'] != []\nFAILED (failures=1)", "stderr": "" } });
        let m = moment(Agent::Claude, "PostToolUse", &after).unwrap();
        assert_eq!(
            (m.what.as_str(), m.command.as_deref()),
            ("failed", Some("python3 -m unittest"))
        );
        assert_eq!(command_key("echo 'a && b'; cargo test"), "cargo test");
        // Followed by something else, its exit is that one's: what it printed says.
        let then = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "python3 -m unittest 2>&1 | tail -40; ls" }, "tool_response": { "stdout": "AssertionError: Lists differ: ['a'] != []\nFAILED (failures=1)\nblog\nREADME.md", "stderr": "" } });
        let m = moment(Agent::Claude, "PostToolUse", &then).unwrap();
        assert_eq!(
            (m.what.as_str(), m.command.as_deref()),
            ("failed", Some("python3 -m unittest"))
        );
        // Searching for errors isn't failing.
        let search = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "grep -rn 'error:' src | head" }, "tool_response": { "stdout": "src/a.rs:3: error: no", "stderr": "" } });
        assert_eq!(
            moment(Agent::Claude, "PostToolUse", &search).unwrap().what,
            "ran"
        );
        // An edit says the file, and never what it wrote or replaced.
        let edit = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Edit", "tool_input": { "file_path": "/w/a.rs", "old_string": "sleep(30)", "new_string": "advance(30)" } });
        let mut m = moment(Agent::Claude, "PostToolUse", &edit).unwrap();
        assert_eq!(
            (m.what.as_str(), m.file.as_deref()),
            ("edit", Some("/w/a.rs"))
        );
        m.step = None;
        let sent = serde_json::to_string(&m).unwrap();
        assert!(
            !sent.contains("sleep(30)") && !sent.contains("advance(30)"),
            "{sent}"
        );
        // A command crosses with its secrets stripped, and what it printed stays behind.
        let secret = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "export GITHUB_TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123456789 && gh pr list" }, "tool_response": { "stdout": "", "stderr": "error: ghp_abcdefghijklmnopqrstuvwxyz0123456789 is bad" }, "error": "exit 1" });
        let m = moment(Agent::Claude, "PostToolUseFailure", &secret).unwrap();
        let sent = serde_json::to_string(&m).unwrap();
        assert!(!sent.contains("ghp_abc"), "{sent}");
        assert!(!sent.contains("is bad"), "{sent}");
        assert!(m.command.unwrap().contains("gh pr list"));
        // kelve's own tools say for themselves what went wrong.
        let own = json!({ "session_id": "s", "cwd": "/w", "tool_name": "mcp__kelve__ask_kelve", "tool_input": {}, "error": "kelve isn't running." });
        assert!(moment(Agent::Claude, "PostToolUseFailure", &own).is_none());
        // Codex: an edit is a patch; a read is a shell command; a failure an exit code.
        let patch = json!({ "session_id": "c", "cwd": "/w", "tool_name": "apply_patch", "tool_input": { "command": "*** Begin Patch\n*** Update File: src/b.rs\n@@\n-a\n+b\n*** End Patch" } });
        let m = moment(Agent::Codex, "PostToolUse", &patch).unwrap();
        assert_eq!(
            (m.what.as_str(), m.file.as_deref()),
            ("edit", Some("/w/src/b.rs"))
        );
        let cat = json!({ "session_id": "c", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "sed -n '1,80p' src/b.rs" }, "tool_response": { "exit_code": 0, "output": "fn b() {}" } });
        assert_eq!(
            moment(Agent::Codex, "PostToolUse", &cat)
                .unwrap()
                .file
                .as_deref(),
            Some("/w/src/b.rs")
        );
        let bad = json!({ "session_id": "c", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "pytest" }, "tool_response": "Exit code: 1\nValueError: bad" });
        assert_eq!(
            moment(Agent::Codex, "PostToolUse", &bad).unwrap().what,
            "failed"
        );
        // Cursor's output is a string of JSON; its failure has error_message.
        let cursor = json!({ "conversation_id": "k", "cwd": "/w", "tool_name": "Write", "tool_input": { "file_path": "/w/x.md" }, "tool_output": "{\"ok\":true}" });
        assert_eq!(
            moment(Agent::Cursor, "postToolUse", &cursor).unwrap().what,
            "edit"
        );
        let cf = json!({ "conversation_id": "k", "cwd": "/w", "tool_name": "Shell", "tool_input": { "command": "npm test" }, "error_message": "Tests failed" });
        assert_eq!(
            moment(Agent::Cursor, "postToolUseFailure", &cf)
                .unwrap()
                .what,
            "failed"
        );
        // Copilot: camelCase, its args a string of JSON.
        let copilot = json!({ "sessionId": "p", "cwd": "/w", "toolName": "view", "toolArgs": "{\"path\":\"src/c.ts\"}" });
        assert_eq!(
            moment(Agent::Copilot, "postToolUse", &copilot)
                .unwrap()
                .file
                .as_deref(),
            Some("/w/src/c.ts")
        );
        // Antigravity: no cwd, its call nested, and what it's given held for later.
        let gravity = json!({ "conversationId": "g", "workspacePaths": ["/w"], "toolCall": { "name": "run_command", "args": { "CommandLine": "go test", "Cwd": "/w" } }, "error": "exit status 1" });
        let m = moment(Agent::Antigravity, "PostToolUse", &gravity).unwrap();
        assert!(m.hold && m.what == "failed" && m.session == "g");
        assert_eq!(
            moment(
                Agent::Antigravity,
                "PreInvocation",
                &json!({ "conversationId": "g" })
            )
            .unwrap()
            .what,
            "next"
        );
        assert_eq!(
            moment(Agent::Gemini, "BeforeAgent", &json!({ "session_id": "s" }))
                .unwrap()
                .what,
            "prompt"
        );
        assert!(
            moment(
                Agent::Claude,
                "PostToolUse",
                &json!({ "tool_name": "WebSearch" })
            )
            .is_none()
        );
    }

    #[test]
    fn each_agent_is_answered_its_own_way() {
        assert_eq!(
            reply(Agent::Claude, "UserPromptSubmit", "a note").unwrap(),
            "a note"
        );
        let v: Value =
            serde_json::from_str(&reply(Agent::Claude, "PostToolUse", "a rule").unwrap()).unwrap();
        assert_eq!(v["hookSpecificOutput"]["additionalContext"], "a rule");
        let v: Value =
            serde_json::from_str(&reply(Agent::Cursor, "postToolUse", "a rule").unwrap()).unwrap();
        assert_eq!(v["additional_context"], "a rule");
        let v: Value =
            serde_json::from_str(&reply(Agent::Copilot, "postToolUse", "a rule").unwrap()).unwrap();
        assert_eq!(v["additionalContext"], "a rule");
        assert_eq!(
            reply(Agent::Antigravity, "PostToolUse", "a rule"),
            None,
            "held for later"
        );
        let v: Value =
            serde_json::from_str(&reply(Agent::Antigravity, "PreInvocation", "a rule").unwrap())
                .unwrap();
        assert_eq!(v["injectSteps"][0]["ephemeralMessage"], "a rule");
        assert_eq!(
            reply(Agent::Kiro, "PostToolUse", "a rule").unwrap(),
            "a rule"
        );
        assert_eq!(reply(Agent::Claude, "PostToolUse", "  "), None);
    }

    #[test]
    fn where_a_command_moved_is_read() {
        assert_eq!(
            moved_to("cd /w/kelve-way2 && cargo test"),
            Some("/w/kelve-way2".into())
        );
        assert_eq!(moved_to("cargo test; cd /w"), None);
        assert_eq!(
            moved_to("cd '/w/my ledger' && cargo test"),
            Some("/w/my ledger".into())
        );
    }

    #[test]
    fn what_the_person_sent_is_read_from_each_agents_own_event() {
        let said = "No, that should exit 1, not 2.";
        // Each agent's prompt event, as it sends it.
        let events = [
            (
                Agent::Claude,
                "UserPromptSubmit",
                json!({ "session_id": "c", "transcript_path": "/h/.claude/projects/w/c.jsonl", "cwd": "/w", "permission_mode": "default", "hook_event_name": "UserPromptSubmit", "prompt": said }),
            ),
            (
                Agent::Qoder,
                "UserPromptSubmit",
                json!({ "session_id": "q", "transcript_path": "/h/.qoder/q.jsonl", "cwd": "/w", "hook_event_name": "UserPromptSubmit", "prompt": said }),
            ),
            (
                Agent::Codex,
                "UserPromptSubmit",
                json!({ "session_id": "x", "transcript_path": null, "cwd": "/w", "hook_event_name": "UserPromptSubmit", "model": "gpt-5-codex", "turn_id": "t1", "prompt": said }),
            ),
            (
                Agent::Gemini,
                "BeforeAgent",
                json!({ "session_id": "g", "transcript_path": "/h/.gemini/tmp/g.json", "cwd": "/w", "hook_event_name": "BeforeAgent", "timestamp": "2026-11-05T10:00:00Z", "prompt": said }),
            ),
            (
                Agent::Qwen,
                "UserPromptSubmit",
                json!({ "session_id": "w", "transcript_path": "/h/.qwen/w.json", "cwd": "/w", "hook_event_name": "UserPromptSubmit", "timestamp": "2026-11-05T10:00:00Z", "prompt": said }),
            ),
            (
                Agent::Droid,
                "UserPromptSubmit",
                json!({ "session_id": "d", "transcript_path": "/h/.factory/d.jsonl", "cwd": "/w", "permission_mode": "default", "hook_event_name": "UserPromptSubmit", "prompt": said }),
            ),
            (
                Agent::Kiro,
                "UserPromptSubmit",
                json!({ "hook_event_name": "userPromptSubmit", "cwd": "/w", "prompt": said }),
            ),
            (
                Agent::Copilot,
                "userPromptSubmitted",
                json!({ "timestamp": 1_762_336_800_000_u64, "cwd": "/w", "prompt": said }),
            ),
        ];
        for (agent, on, event) in events {
            let m = moment(agent, on, &event).unwrap();
            assert_eq!(m.what, "prompt", "{agent:?}");
            assert_eq!(m.prompt.as_deref(), Some(said), "{agent:?}");
            assert_eq!(m.cwd, "/w", "{agent:?}");
        }
        // Under another name, in an agent that names it so.
        let m = moment(
            Agent::Claude,
            "UserPromptSubmit",
            &json!({ "session_id": "c", "user_prompt": said }),
        )
        .unwrap();
        assert_eq!(m.prompt.as_deref(), Some(said));
        // None said, or nothing but spaces: none kept.
        for event in [json!({ "session_id": "c" }), json!({ "prompt": "  " })] {
            assert_eq!(
                moment(Agent::Claude, "UserPromptSubmit", &event)
                    .unwrap()
                    .prompt,
                None
            );
        }
        // Short, with its secrets stripped, and passed on to kelve.
        let secret = format!(
            "use this key ghp_abcdefghijklmnopqrstuvwxyz0123456789 {}",
            "and more ".repeat(1_000)
        );
        let m = moment(
            Agent::Claude,
            "UserPromptSubmit",
            &json!({ "session_id": "c", "prompt": secret }),
        )
        .unwrap();
        let kept = m.prompt.clone().unwrap();
        assert!(!kept.contains("ghp_abc"), "{kept}");
        assert_eq!(kept.chars().count(), PROMPT);
        assert_eq!(serde_json::to_value(&m).unwrap()["prompt"], json!(kept));
        // Only as the person sends a message.
        let edit = json!({ "session_id": "c", "cwd": "/w", "tool_name": "Edit", "prompt": said, "tool_input": { "file_path": "/w/a.rs", "old_string": "a", "new_string": "b" } });
        assert_eq!(
            moment(Agent::Claude, "PostToolUse", &edit).unwrap().prompt,
            None
        );
    }

    #[test]
    fn the_log_keeps_every_tool_call_and_kelve_acts_only_on_its_own() {
        let key = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGH";
        let grep = json!({ "session_id": "s", "cwd": "/w", "transcript_path": "/h/.claude/projects/w/s.jsonl",
            "tool_name": "Grep", "tool_use_id": "toolu_1",
            "tool_input": { "pattern": format!("fn main {key}"), "path": "/w" },
            "tool_response": { "content": "a.rs:1:fn main" } });
        let m = super::moment(Agent::Claude, "PostToolUse", &grep).unwrap();
        assert_eq!(m.what, "logged", "kelve doesn't act on Grep");
        assert_eq!((m.session.as_str(), m.cwd.as_str()), ("s", "/w"));
        assert_eq!(
            m.transcript.as_deref(),
            Some("/h/.claude/projects/w/s.jsonl")
        );
        let step = m.step.unwrap();
        assert_eq!(step.kind, "tool");
        assert_eq!(step.call.as_deref(), Some("toolu_1"));
        assert_eq!(step.tool.as_deref(), Some("Grep"));
        assert_eq!(step.ended.as_deref(), Some("ok"));
        assert_eq!(step.size, Some(14));
        let input = step.input.unwrap();
        assert!(input.contains("fn main [secret]"), "{input}");
        assert!(!input.contains("abcdefghijklmnop"));
        // A tool kelve acts on is its moment, with the step beside it.
        let read = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Read",
            "tool_input": { "file_path": "/w/a.rs" }, "tool_response": "x".repeat(10) });
        let m = super::moment(Agent::Claude, "PostToolUse", &read).unwrap();
        assert_eq!(m.what, "read");
        assert_eq!(m.step.unwrap().size, Some(10));
        // Codex: its MCP tools are only logged; its shell is acted on.
        let mcp = json!({ "session_id": "c", "cwd": "/w", "tool_name": "mcp__kelve__open", "tool_input": {} });
        assert_eq!(
            super::moment(Agent::Codex, "PostToolUse", &mcp)
                .unwrap()
                .what,
            "logged"
        );
        let shell = json!({ "session_id": "c", "cwd": "/w", "tool_name": "Bash",
            "tool_input": { "command": "cargo build" }, "tool_response": { "exit_code": 0, "output": "ok" } });
        assert_eq!(
            super::moment(Agent::Codex, "PostToolUse", &shell)
                .unwrap()
                .what,
            "ran"
        );
        // A long input is clipped.
        let long = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Write",
            "tool_input": { "file_path": "/w/b.rs", "content": "x".repeat(10_000) } });
        let step = super::moment(Agent::Claude, "PostToolUse", &long)
            .unwrap()
            .step
            .unwrap();
        assert_eq!(step.input.unwrap().chars().count(), STEP_INPUT);
    }

    #[test]
    fn a_subagents_tool_call_is_logged_as_its() {
        // Claude Code gives a subagent's id with each of its tool calls.
        let theirs = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Grep", "tool_use_id": "t1",
            "agent_id": "abc", "agent_type": "Explore", "tool_input": { "pattern": "x" }, "tool_response": "" });
        let s = step("PostToolUse", &theirs).unwrap();
        assert_eq!(s.subagent.as_deref(), Some("abc"));
        let own = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Grep", "tool_input": { "pattern": "x" } });
        assert_eq!(step("PostToolUse", &own).unwrap().subagent, None);
    }

    #[test]
    fn a_failed_call_keeps_the_first_lines_of_its_error() {
        let failed = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash",
            "tool_input": { "command": "cargo test" },
            "error": "Exit code 101\nerror[E0308]: mismatched types\n --> src/a.rs:1\nl4\nl5\nl6 not kept" });
        let s = step("PostToolUseFailure", &failed).unwrap();
        assert_eq!(s.ended.as_deref(), Some("failed"));
        let error = s.error.unwrap();
        assert!(error.starts_with("Exit code 101 / error[E0308]"), "{error}");
        assert!(!error.contains("l6"));
        // A command that exited badly, its stderr.
        let bad = json!({ "tool_name": "Bash", "tool_input": { "command": "make" },
            "tool_response": { "stdout": "", "stderr": "make: *** No rule", "exit_code": 2 } });
        let s = step("PostToolUse", &bad).unwrap();
        assert_eq!(s.ended.as_deref(), Some("failed"));
        assert_eq!(s.error.as_deref(), Some("make: *** No rule"));
        // Cursor's failure event.
        let cursor = json!({ "conversation_id": "k", "tool_name": "Shell", "tool_input": { "command": "ls" },
            "error_message": "permission denied", "failure_type": "permission_denied" });
        let s = step("postToolUseFailure", &cursor).unwrap();
        assert_eq!(
            (s.ended.as_deref(), s.error.as_deref()),
            (Some("failed"), Some("permission denied"))
        );
    }

    #[test]
    fn the_log_keeps_messages_and_turn_ends_from_each_agents_own_event() {
        let key = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGH";
        let cases = [
            (
                Agent::Claude,
                "Stop",
                json!({ "session_id": "s", "cwd": "/w", "last_assistant_message": format!("Done. {key}") }),
                "logged",
            ),
            (
                Agent::Codex,
                "Stop",
                json!({ "session_id": "s", "cwd": "/w", "last_assistant_message": "Done." }),
                "logged",
            ),
            (
                Agent::Gemini,
                "AfterAgent",
                json!({ "session_id": "s", "cwd": "/w", "prompt": "Go", "prompt_response": "Done." }),
                "logged",
            ),
            (
                Agent::Cursor,
                "afterAgentResponse",
                json!({ "conversation_id": "s", "workspace_roots": ["/w"], "text": "Done.", "user_email": "ada@example.com" }),
                "logged",
            ),
        ];
        for (agent, on, event, what) in cases {
            let m = super::moment(agent, on, &event).unwrap();
            assert_eq!(m.what, what, "{agent:?}");
            assert_eq!(m.session, "s");
            let step = m.step.unwrap();
            assert_eq!(step.kind, "turn_end");
            assert!(
                step.text.as_deref().unwrap().starts_with("Done."),
                "{agent:?}"
            );
            assert!(
                !serde_json::to_string(&step)
                    .unwrap()
                    .contains("abcdefghijklmnop")
            );
            assert!(
                !serde_json::to_string(&step).unwrap().contains("ada@"),
                "never the email"
            );
        }
        // Cursor's message, logged only: kelve says nothing there.
        let m = super::moment(
            Agent::Cursor,
            "beforeSubmitPrompt",
            &json!({ "conversation_id": "k", "workspace_roots": ["/w"], "prompt": "Fix it", "user_email": "ada@example.com" }),
        )
        .unwrap();
        assert_eq!((m.what.as_str(), m.prompt.as_deref()), ("logged", None));
        assert!(
            !serde_json::to_string(&m)
                .unwrap_or_default()
                .contains("ada@")
        );
        let step = m.step.unwrap();
        assert_eq!(
            (step.kind.as_str(), step.text.as_deref()),
            ("prompt", Some("Fix it"))
        );
        // Claude Code's message: kelve's own moment, logged too.
        let m = super::moment(
            Agent::Claude,
            "UserPromptSubmit",
            &json!({ "session_id": "s", "prompt": "Fix it" }),
        )
        .unwrap();
        assert_eq!(
            (m.what.as_str(), m.step.unwrap().kind.as_str()),
            ("prompt", "prompt")
        );
        let m = super::moment(
            Agent::Claude,
            "SessionStart",
            &json!({ "session_id": "s", "source": "compact" }),
        )
        .unwrap();
        assert_eq!(m.step.unwrap().kind, "compacted");
        // A session starting: kelve's moment, with nothing to log.
        assert!(
            super::moment(
                Agent::Codex,
                "SessionStart",
                &json!({ "session_id": "s", "source": "startup" })
            )
            .unwrap()
            .step
            .is_none()
        );
        assert!(
            super::moment(Agent::Antigravity, "PreInvocation", &json!({}))
                .unwrap()
                .step
                .is_none()
        );
    }

    #[test]
    fn turn_end_events_are_installed_where_documented_and_change_nothing_else() {
        let on = |agent: Agent| agent.events();
        assert!(on(Agent::Codex).contains(&("Stop", None)));
        assert!(on(Agent::Codex).contains(&("PostToolUse", None)));
        assert!(on(Agent::Gemini).contains(&("AfterAgent", None)));
        assert!(on(Agent::Cursor).contains(&("afterAgentResponse", None)));
        assert!(on(Agent::Cursor).contains(&("beforeSubmitPrompt", None)));
        assert!(on(Agent::Claude).contains(&("Stop", None)));
        for agent in Agent::ALL {
            let text = install(agent, "", HOME).unwrap();
            assert!(installed(agent, &text), "{agent:?}");
        }
        // Codex's hook from before the log is brought up to date.
        let before = r#"{"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"kelve moment --agent codex --on UserPromptSubmit"}]}],"PostToolUse":[{"matcher":"Bash|Edit|Write","hooks":[{"type":"command","command":"kelve moment --agent codex --on PostToolUse"}]}],"SessionStart":[{"hooks":[{"type":"command","command":"kelve moment --agent codex --on SessionStart"}]}]}}"#;
        assert!(partly(Agent::Codex, before) && !installed(Agent::Codex, before));
        assert!(transcript_of(&json!({ "transcript_path": "relative.jsonl" })).is_none());
        assert_eq!(
            transcript_of(&json!({ "transcriptPath": "/t/x.jsonl" })).as_deref(),
            Some("/t/x.jsonl")
        );
    }

    #[test]
    fn reasoning_summaries_are_merged_in_and_a_value_the_person_set_is_theirs() {
        let theirs = "{\n  \"model\": \"opus\",\n  \"hooks\": {}\n}\n";
        let Summaries::Set(on) = ask_for_summaries(theirs).unwrap() else {
            panic!("set");
        };
        let v: Value = serde_json::from_str(&on).unwrap();
        assert_eq!(v[THINKING_SUMMARIES], true);
        assert_eq!(v["model"], "opus");
        assert_eq!(ask_for_summaries(&on).unwrap(), Summaries::Theirs);
        assert_eq!(
            ask_for_summaries(r#"{"showThinkingSummaries": false}"#).unwrap(),
            Summaries::TheirsOff
        );
        assert!(matches!(ask_for_summaries("").unwrap(), Summaries::Set(_)));
        assert!(ask_for_summaries("{ not json").is_err());
        let off: Value = serde_json::from_str(&stop_asking_for_summaries(&on).unwrap()).unwrap();
        assert!(off.get(THINKING_SUMMARIES).is_none());
        assert_eq!(off["model"], "opus");
        let kept = r#"{"showThinkingSummaries": false}"#;
        assert_eq!(stop_asking_for_summaries(kept).unwrap(), kept);
    }
}
