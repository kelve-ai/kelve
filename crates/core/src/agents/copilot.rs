//! GitHub Copilot: its CLI, VS Code's agent with the Copilot harness, and
//! the Copilot app, which share `~/.copilot`'s hooks and MCP servers.
//! docs.github.com/en/copilot/reference/hooks-configuration,
//! code.visualstudio.com/docs/agent-customization/hooks, read 13 November
//! 2026. Text goes in at a session's start, and at a subagent's (before
//! its first message); after a tool it's appended to the result. What a
//! hook prints at the person's message is dropped. Before a tool, only a
//! refusal, and any exit but 0 refuses: kelve's command there always
//! exits 0, even when kelve isn't there (`settings`).

use super::headless::*;
use super::*;

const IN_RESULT: Way = Way {
    lands: Lands::InResult,
    wrap: Wrap::Key("additionalContext"),
};
const CONTINUE: Way = Way {
    lands: Lands::Continue,
    wrap: Wrap::Decision("block"),
};

pub const ADAPTER: Adapter = Adapter {
    name: "copilot",
    shown: "GitHub Copilot",
    aliases: &["copilot-cli", "github-copilot"],
    root: Root {
        home: ".copilot",
        var: Some("COPILOT_HOME"),
    },
    marks: &[".copilot"],
    commands: &["copilot"],
    hooks: Some(Hooks {
        file: "hooks/kelve.json",
        layout: Layout::Copilot,
        events: &[
            Hook {
                on: "sessionStart",
                moments: &[Moment::Start],
                ways: &[Way {
                    lands: Lands::Start,
                    wrap: Wrap::Key("additionalContext"),
                }],
                quiet: None,
            },
            Hook {
                on: "userPromptSubmitted",
                moments: &[Moment::Prompt],
                ways: &[],
                quiet: None,
            },
            Hook {
                on: "preToolUse",
                moments: &[Moment::BeforeTool, Moment::Question],
                ways: &[Way {
                    lands: Lands::Refusal,
                    wrap: Wrap::RefuseFlat,
                }],
                quiet: None,
            },
            Hook {
                on: "postToolUse",
                moments: &[Moment::AfterTool],
                ways: &[IN_RESULT],
                quiet: None,
            },
            Hook {
                on: "postToolUseFailure",
                moments: &[Moment::AfterTool],
                ways: &[IN_RESULT],
                quiet: None,
            },
            Hook {
                on: "subagentStart",
                moments: &[Moment::SubagentStart],
                ways: &[Way {
                    lands: Lands::Start,
                    wrap: Wrap::Key("additionalContext"),
                }],
                quiet: None,
            },
            Hook {
                on: "subagentStop",
                moments: &[Moment::SubagentEnd],
                ways: &[CONTINUE],
                quiet: None,
            },
            Hook {
                on: "preCompact",
                moments: &[Moment::Compacting],
                ways: &[],
                quiet: None,
            },
            Hook {
                on: "agentStop",
                moments: &[Moment::TurnEnd],
                ways: &[CONTINUE],
                quiet: None,
            },
        ],
    }),
    mcp: Mcp::Json {
        file: "mcp-config.json",
        at: &["mcpServers"],
        entry: Entry::Copilot,
    },
    tools: &[
        ("view", Verb::Read),
        ("web_fetch", Verb::Read),
        ("glob", Verb::Search),
        ("grep", Verb::Search),
        ("rg", Verb::Search),
        ("web_search", Verb::Search),
        ("edit", Verb::Edit),
        ("create", Verb::Edit),
        ("str_replace_editor", Verb::Edit),
        ("apply_patch", Verb::Edit),
        ("bash", Verb::Run),
        ("powershell", Verb::Run),
        ("task", Verb::Hand),
        ("ask_user", Verb::Ask),
        ("update_todo", Verb::Plan),
    ],
    plans: &[],
    readers: &["explore"],
    foreign: &[],
    prompt_var: None,
    sessions: Some(Sessions {
        at: "~/.copilot/session-state/<session>/events.jsonl",
        format: Format::Copilot,
        by_id: Some("session-state/{id}/events.jsonl"),
    }),
    summaries: None,
    then: None,
    works: Works::Partly,
    most: MOST,
    headless: Some(HEADLESS),
};

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Caveats,
    program: "copilot",
    head: &[],
    tail: &[],
    run: &[
        &["-p", "{prompt}"],
        &["--output-format", "json"],
        &["--no-ask-user"],
        &["--sandbox"],
        &["--allow-tool", "write"],
        &["--allow-tool", "shell"],
        &["--model", "{model}"],
    ],
    resume: &[&["--resume", "{id}"]],
    resume_run: None,
    resume_tail: &[],
    without: &[&["--disable-mcp-server", "kelve"]],
    with: &[],
    files: Files::None,
    sandbox: Sandboxes {
        mac: Confined::Own,
        linux: Confined::Own,
        windows: Confined::Own,
    },
    ask: Ask::Removed("--no-ask-user"),
    sign_in: SignIn {
        probe: &[],
        signed_out: &[],
        billing: Billing::Plan,
        how: "Sign in to GitHub Copilot: run `copilot`, and type /login.",
    },
    model: ModelAt {
        reported: None,
        default_at: None,
    },
    transcript: Transcript {
        reader: Reader::Session(Format::Copilot),
        at: None,
        leaves: &[],
    },
    unverified: "Not tried: its flags are from its docs. MCP servers get only the variables they're given, and how many premium requests a run takes isn't known.",
};
