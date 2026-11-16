//! Every coding agent kelve works with, one adapter each, as data and small
//! functions: where its settings live and how kelve's hook and MCP server go
//! in and come out (`settings`); which of its hook events kelve runs on, and
//! which of kelve's moments each is; where text said at each lands, and how
//! it's wrapped; its tools as kelve's verbs; where it keeps its sessions;
//! and the setting that has it keep summaries of its reasoning, if it has
//! one. Each is built from that agent's own documentation, read again on 13
//! November 2026 (`docs/agents.md`). What an agent can do is declared here,
//! never assumed: the pipeline asks, and uses the best way each one has.
//! Adding an agent is one module and its fixtures. No IO.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::flow::Verb;

pub use headless::{Headless, Side, Verdict};

mod amp;
mod antigravity;
mod augment;
mod claude;
mod cline;
mod codex;
mod copilot;
mod cursor;
mod devin;
mod droid;
mod gemini;
pub mod headless;
mod kiro;
mod opencode;
mod qoder;
mod qwen;
pub mod settings;
mod windsurf;
mod zed;

/// The command kelve's hook runs, before its agent and event.
pub const COMMAND: &str = "kelve moment";

/// The most kelve says at one moment, where an agent's docs say no more
/// (`Adapter::most`).
pub const MOST: usize = 6_000;

/// A coding agent kelve works with.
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
    OpenCode,
    Windsurf,
    Devin,
    Cline,
    Zed,
    Amp,
}

/// One of kelve's moments in an agent's work, whatever the agent calls the
/// event it comes with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Moment {
    /// A session starts.
    Start,
    /// The agent is about to compact its conversation.
    Compacting,
    /// It compacted it: what the session was given is gone, but for the
    /// summary.
    Compacted,
    /// The person sent a message.
    Prompt,
    /// The agent is about to use a tool.
    BeforeTool,
    /// A tool call ended, well or not.
    AfterTool,
    /// A step is done: the next request to the model is about to go.
    Batch,
    /// A subagent starts.
    SubagentStart,
    /// A subagent is about to hand back.
    SubagentEnd,
    /// The agent puts a plan to the person.
    Plan,
    /// The agent asks the person a question.
    Question,
    /// The agent said something, or thought it, mid-turn.
    Said,
    /// The agent marks a task done.
    TaskDone,
    /// The agent's turn is about to end.
    TurnEnd,
}

/// Where text a hook gives lands for the agent's model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lands {
    /// At the start of the conversation, or of what's left after it was
    /// compacted, or of a subagent's: as context.
    Start,
    /// Beside the person's message, for this turn.
    Prompt,
    /// Beside a tool's result, as context the model reads with it, not as
    /// part of it.
    Beside,
    /// Inside the tool's result: the place models are trained to trust
    /// least.
    InResult,
    /// Before the agent's next request to its model.
    NextRequest,
    /// As the reason a tool call was refused, which the agent must answer.
    Refusal,
    /// As the agent's next instruction: the turn that was ending goes on.
    Continue,
    /// In the instructions for the summary its conversation is compacted
    /// into.
    Summary,
}

/// How the hook prints kelve's text for the agent to take it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    /// As it is, on standard output.
    Plain,
    /// `{"hookSpecificOutput": {"hookEventName", "additionalContext"}}`.
    Specific,
    /// `{"<key>": text}`.
    Key(&'static str),
    /// `{"hookSpecificOutput": {"hookEventName", "permissionDecision":
    /// "deny", "permissionDecisionReason"}}`.
    Refuse,
    /// `{"permissionDecision": "deny", "permissionDecisionReason"}`.
    RefuseFlat,
    /// Cursor's: `{"permission": "deny", "agent_message"}`.
    RefuseCursor,
    /// `{"decision": "<value>", "reason": text}`.
    Decision(&'static str),
    /// On standard error, exiting 2.
    Stderr,
    /// Antigravity's: `{"injectSteps": [{"ephemeralMessage"}]}`.
    Steps,
}

/// One way text can reach the agent at an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Way {
    pub lands: Lands,
    pub wrap: Wrap,
}

/// One of the agent's hook events that kelve's hook runs on.
#[derive(Clone, Copy, Debug)]
pub struct Hook {
    /// The event, as the agent names it.
    pub on: &'static str,
    /// Which of kelve's moments it can be: the first, unless what it
    /// carries says another (`Agent::moment`).
    pub moments: &'static [Moment],
    /// The ways text reaches the agent here, best first; none for an
    /// event kelve only watches.
    pub ways: &'static [Way],
    /// What the hook must print when it has nothing to say, where the
    /// agent reads silence as something else.
    pub quiet: Option<&'static str>,
}

/// How an agent keeps its hooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// By event, under `under` or at the top of a file the agent shares,
    /// each entry a list of commands: `{"hooks": [{"type": "command",
    /// "command"}]}`; with `named`, each named `kelve`.
    Nested {
        under: Option<&'static str>,
        named: bool,
    },
    /// Cursor's: under `hooks`, by event, each entry a command, beside
    /// `"version": 1`.
    Flat,
    /// Antigravity's: hook sets by name, kelve's under `kelve`.
    Named,
    /// Copilot's: a file of kelve's own, `{"version": 1, "hooks"}`, each
    /// entry with a command for bash and one for PowerShell.
    Copilot,
    /// Kiro's: a file of kelve's own, `{"version": "v1", "hooks": [...]}`.
    Kiro,
    /// OpenCode's: a plugin of kelve's own, which runs kelve's hook.
    Plugin,
}

/// Where and how an agent takes kelve's hook.
#[derive(Clone, Copy, Debug)]
pub struct Hooks {
    /// The file, from the agent's folder (`Adapter::root`).
    pub file: &'static str,
    pub layout: Layout,
    pub events: &'static [Hook],
}

/// What kelve's MCP server entry looks like in an agent's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// `{"command", "args": ["mcp"]}`.
    Plain,
    /// `{"type": "stdio", "command", "args"}`.
    Stdio,
    /// Copilot's: `{"type": "local", "command", "args", "tools": ["*"]}`.
    Copilot,
    /// OpenCode's: `{"type": "local", "command": [kelve, "mcp"]}`.
    OpenCode,
}

/// How kelve's MCP server goes into an agent.
#[derive(Clone, Copy, Debug)]
pub enum Mcp {
    /// With the agent's own command, which keeps its file itself. `{kelve}`
    /// stands for where kelve is.
    Command {
        add: &'static [&'static str],
        remove: &'static [&'static str],
        get: &'static [&'static str],
    },
    /// In a JSON file of the agent's, from its folder, under the keys `at`
    /// (one key may hold a dot: Amp's `amp.mcpServers`), as `kelve`.
    Json {
        file: &'static str,
        at: &'static [&'static str],
        entry: Entry,
    },
}

/// The agent's own folder: from the home folder, unless a variable it
/// reads moves it.
#[derive(Clone, Copy, Debug)]
pub struct Root {
    pub home: &'static str,
    pub var: Option<&'static str>,
}

/// How an agent's session files are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Claude Code's JSONL, a line a block, with subagents' files beside.
    Claude,
    /// Codex's rollout files: `{timestamp, type, payload}`.
    Codex,
    /// Gemini CLI's JSONL of messages, with tool calls and thoughts on
    /// them.
    Gemini,
    /// Copilot CLI's `events.jsonl`: `{type, data}`.
    Copilot,
    /// Qwen Code's JSONL chat records.
    Qwen,
    /// Cursor's agent transcripts: words and tool calls, no results.
    Cursor,
}

/// Where an agent keeps its sessions, and in what form.
#[derive(Clone, Copy, Debug)]
pub struct Sessions {
    /// Where, as people would write it.
    pub at: &'static str,
    pub format: Format,
    /// A session's file from the agent's folder, with `{id}` for its id,
    /// where that's enough to find it; else its hook says where.
    pub by_id: Option<&'static str>,
}

/// The setting that has an agent keep summaries of its reasoning: a
/// boolean in a JSON file of its own.
#[derive(Clone, Copy, Debug)]
pub struct Summaries {
    pub file: &'static str,
    pub key: &'static str,
}

/// Everything kelve knows of one agent.
#[derive(Clone, Copy, Debug)]
pub struct Adapter {
    /// How the command line names it: `--agent codex`.
    pub name: &'static str,
    /// As people call it.
    pub shown: &'static str,
    /// Other names it goes by.
    pub aliases: &'static [&'static str],
    pub root: Root,
    /// Paths from the home folder that show it's installed.
    pub marks: &'static [&'static str],
    /// Its commands, on the PATH when it's installed.
    pub commands: &'static [&'static str],
    /// Its hooks, if it has any kelve uses.
    pub hooks: Option<Hooks>,
    pub mcp: Mcp,
    /// Its tools, as kelve's verbs. An MCP tool, or one not here, is none.
    pub tools: &'static [(&'static str, Verb)],
    /// Its tools that put a plan to the person.
    pub plans: &'static [&'static str],
    /// Its kinds of subagent that only read and search, as its events name
    /// them: given no line about writing as they start.
    pub readers: &'static [&'static str],
    /// Fields in an event that show another agent ran this agent's hook:
    /// Cursor runs Claude Code's.
    pub foreign: &'static [&'static str],
    /// A variable it puts the person's message in, where the event
    /// doesn't carry it.
    pub prompt_var: Option<&'static str>,
    pub sessions: Option<Sessions>,
    pub summaries: Option<Summaries>,
    /// What the person does once kelve's hook is in, if anything.
    pub then: Option<&'static str>,
    /// How well kelve works with it, said as it's set up and in settings.
    pub works: Works,
    /// The most kelve says at one moment, in characters.
    pub most: usize,
    /// How kelve runs it with no one at it, for Try it: none where it
    /// can't be (`headless`).
    pub headless: Option<Headless>,
}

/// How well kelve works with an agent: at how many of the moments a line
/// is for it reaches the agent as words it reads (docs/agents.md). Said
/// as kelve is set up and in settings, so no one expects more of an
/// agent than it lets kelve do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Works {
    /// Every moment, and the agent kelve has been tried with most.
    Best,
    /// Most moments: the session's start, the person's message, and
    /// before and after a tool, as words.
    Well,
    /// Some moments: before a tool it can only refuse one, or it only
    /// sees the person's message.
    Partly,
    /// No hook kelve can use: its lines reach the agent only when it asks.
    Asking,
}

impl Works {
    /// In a few words, after "Connected" in settings.
    pub fn shown(self) -> &'static str {
        match self {
            Self::Best => "works best",
            Self::Well => "lines at most moments",
            Self::Partly => "lines at some moments",
            Self::Asking => "lines only when it asks",
        }
    }

    /// A sentence for these agents, as kelve is set up: "Cursor gets your
    /// lines at some moments only."
    pub fn said(self, agents: &str, more_than_one: bool) -> String {
        let gets = if more_than_one { "get" } else { "gets" };
        match self {
            Self::Best => format!("kelve works best with {agents}."),
            Self::Well => format!("{agents} {gets} your lines at most moments."),
            Self::Partly => format!("{agents} {gets} your lines at some moments only."),
            Self::Asking => format!(
                "{agents} {gets} your lines only when {} asks kelve.",
                if more_than_one { "each" } else { "it" }
            ),
        }
    }
}

/// What the hook prints, and how it ends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub out: Option<String>,
    pub err: Option<String>,
    pub code: u8,
}

impl Agent {
    pub const ALL: [Agent; 17] = [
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
        Agent::OpenCode,
        Agent::Windsurf,
        Agent::Devin,
        Agent::Cline,
        Agent::Zed,
        Agent::Amp,
    ];

    pub fn adapter(self) -> &'static Adapter {
        match self {
            Agent::Claude => &claude::ADAPTER,
            Agent::Codex => &codex::ADAPTER,
            Agent::Cursor => &cursor::ADAPTER,
            Agent::Copilot => &copilot::ADAPTER,
            Agent::Gemini => &gemini::ADAPTER,
            Agent::Antigravity => &antigravity::ADAPTER,
            Agent::Kiro => &kiro::ADAPTER,
            Agent::Droid => &droid::ADAPTER,
            Agent::Qwen => &qwen::ADAPTER,
            Agent::Qoder => &qoder::ADAPTER,
            Agent::Augment => &augment::ADAPTER,
            Agent::OpenCode => &opencode::ADAPTER,
            Agent::Windsurf => &windsurf::ADAPTER,
            Agent::Devin => &devin::ADAPTER,
            Agent::Cline => &cline::ADAPTER,
            Agent::Zed => &zed::ADAPTER,
            Agent::Amp => &amp::ADAPTER,
        }
    }

    pub fn name(self) -> &'static str {
        self.adapter().name
    }

    pub fn shown(self) -> &'static str {
        self.adapter().shown
    }

    /// The agent a name means: its own, or another it goes by.
    pub fn parse(name: &str) -> Option<Agent> {
        let name = name.trim().to_lowercase();
        Agent::ALL.into_iter().find(|a| {
            let ad = a.adapter();
            ad.name == name || ad.shown.to_lowercase() == name || ad.aliases.contains(&&*name)
        })
    }

    /// The hook event kelve runs on, by the agent's name for it, in any
    /// case.
    pub fn hook(self, on: &str) -> Option<&'static Hook> {
        self.adapter()
            .hooks?
            .events
            .iter()
            .find(|h| h.on.eq_ignore_ascii_case(on))
    }

    /// The command kelve's hook runs on one event.
    pub fn command(self, on: &str) -> String {
        format!("{COMMAND} --agent {} --on {on}", self.name())
    }

    /// A tool, as kelve's verb: by its name in the agent, in any case;
    /// none for an MCP tool or one kelve doesn't know.
    pub fn verb(self, tool: &str) -> Option<Verb> {
        self.adapter()
            .tools
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(tool))
            .map(|(_, verb)| *verb)
    }

    /// Which of kelve's moments an event is, from what it carries: a
    /// session that starts after compacting, a tool that puts a plan or a
    /// question to the person. None for an event kelve doesn't run on.
    pub fn moment(self, on: &str, event: &Value) -> Option<Moment> {
        let hook = self.hook(on)?;
        let can = |m: Moment| hook.moments.contains(&m);
        let first = *hook.moments.first()?;
        let source = event.get("source").and_then(Value::as_str);
        if can(Moment::Compacted) && (first == Moment::Compacted || source == Some("compact")) {
            return Some(Moment::Compacted);
        }
        if first == Moment::BeforeTool {
            let tool = ["tool_name", "toolName"]
                .iter()
                .find_map(|k| event.get(*k).and_then(Value::as_str))
                .or_else(|| event.pointer("/toolCall/name").and_then(Value::as_str))
                .unwrap_or_default();
            if can(Moment::Plan)
                && self
                    .adapter()
                    .plans
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(tool))
            {
                return Some(Moment::Plan);
            }
            if can(Moment::Question) && self.verb(tool) == Some(Verb::Ask) {
                return Some(Moment::Question);
            }
        }
        Some(first)
    }

    /// Every way text can reach the agent at a moment: each event it can
    /// come at, with the way, best first.
    pub fn ways(self, moment: Moment) -> Vec<(&'static str, Way)> {
        let Some(hooks) = self.adapter().hooks else {
            return Vec::new();
        };
        hooks
            .events
            .iter()
            .filter(|h| h.moments.contains(&moment))
            .flat_map(|h| h.ways.iter().map(move |w| (h.on, *w)))
            .collect()
    }

    /// Whether the agent's model reads what kelve says at a moment, other
    /// than as the reason a call was refused.
    pub fn speaks_at(self, moment: Moment) -> bool {
        self.ways(moment)
            .iter()
            .any(|(_, w)| w.lands != Lands::Refusal)
    }

    /// Whether a kind of subagent only reads and searches, as the agent
    /// names it.
    pub fn reader(self, kind: &str) -> bool {
        self.adapter()
            .readers
            .iter()
            .any(|r| r.eq_ignore_ascii_case(kind.trim()))
    }

    /// Whether another agent ran this one's hook, from what it sent: then
    /// it's that agent's to answer, through its own.
    pub fn foreign(self, event: &Value) -> bool {
        self.adapter()
            .foreign
            .iter()
            .any(|k| event.get(*k).is_some())
    }

    /// What the hook prints for kelve's text at an event, in one way.
    pub fn answer_with(self, on: &str, way: Way, text: &str) -> Reply {
        let text = crate::text::clip(text.trim(), self.adapter().most);
        if text.is_empty() {
            return self.quiet(on);
        }
        let out = |v: Value| Reply {
            out: Some(v.to_string()),
            ..Reply::default()
        };
        match way.wrap {
            Wrap::Plain => Reply {
                out: Some(text),
                ..Reply::default()
            },
            Wrap::Specific => out(
                json!({ "hookSpecificOutput": { "hookEventName": on, "additionalContext": text } }),
            ),
            Wrap::Key(key) => out(json!({ key: text })),
            Wrap::Refuse => out(json!({ "hookSpecificOutput": {
                "hookEventName": on,
                "permissionDecision": "deny",
                "permissionDecisionReason": text,
            } })),
            Wrap::RefuseFlat => {
                out(json!({ "permissionDecision": "deny", "permissionDecisionReason": text }))
            }
            Wrap::RefuseCursor => out(json!({ "permission": "deny", "agent_message": text })),
            Wrap::Decision(value) => out(json!({ "decision": value, "reason": text })),
            Wrap::Stderr => Reply {
                err: Some(text),
                code: 2,
                ..Reply::default()
            },
            Wrap::Steps => out(json!({ "injectSteps": [{ "ephemeralMessage": text }] })),
        }
    }

    /// What the hook prints with nothing to say at an event.
    pub fn quiet(self, on: &str) -> Reply {
        Reply {
            out: self.hook(on).and_then(|h| h.quiet).map(str::to_string),
            ..Reply::default()
        }
    }
}

/// kelve's MCP server, as any agent that reads the usual `mcpServers`
/// JSON takes it: for an agent kelve has no adapter for.
pub fn any_mcp(kelve: &str) -> String {
    json!({ "mcpServers": { "kelve": { "command": kelve, "args": ["mcp"] } } }).to_string()
}

#[cfg(test)]
mod tests;
