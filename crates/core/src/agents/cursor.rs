//! Cursor, its editor's agent and its CLI (`agent`). cursor.com/docs/hooks,
//! /docs/reference/third-party-hooks, /docs/context/mcp, read 13 November
//! 2026. Text goes in at a session's start ("the conversation's initial
//! system context") and after a tool; before a tool or a subagent only a
//! refusal, and a refusal hook must print JSON or the call is blocked. A
//! turn that ends can be followed by a message submitted as the person's.
//! Cursor also runs Claude Code's user hooks by default, which kelve's
//! Claude Code hook leaves to this one (`claude::ADAPTER.foreign`). Its
//! docs say only `workspaceOpen` runs in the CLI for certain.

use super::headless::*;
use super::*;

const AFTER: Way = Way {
    lands: Lands::Beside,
    wrap: Wrap::Key("additional_context"),
};
const FOLLOW: Way = Way {
    lands: Lands::Continue,
    wrap: Wrap::Key("followup_message"),
};

pub const ADAPTER: Adapter = Adapter {
    name: "cursor",
    shown: "Cursor",
    aliases: &["cursor-agent"],
    root: Root {
        home: ".cursor",
        var: None,
    },
    marks: &[".cursor"],
    commands: &["cursor-agent", "cursor"],
    hooks: Some(Hooks {
        file: "hooks.json",
        layout: Layout::Flat,
        events: &[
            Hook {
                on: "sessionStart",
                moments: &[Moment::Start],
                ways: &[Way {
                    lands: Lands::Start,
                    wrap: Wrap::Key("additional_context"),
                }],
                quiet: None,
            },
            Hook {
                on: "beforeSubmitPrompt",
                moments: &[Moment::Prompt],
                ways: &[],
                quiet: None,
            },
            Hook {
                on: "preToolUse",
                moments: &[Moment::BeforeTool],
                ways: &[Way {
                    lands: Lands::Refusal,
                    wrap: Wrap::RefuseCursor,
                }],
                quiet: Some("{}"),
            },
            Hook {
                on: "postToolUse",
                moments: &[Moment::AfterTool],
                ways: &[AFTER],
                quiet: None,
            },
            Hook {
                on: "postToolUseFailure",
                moments: &[Moment::AfterTool],
                ways: &[AFTER],
                quiet: None,
            },
            Hook {
                on: "subagentStart",
                moments: &[Moment::SubagentStart],
                ways: &[],
                quiet: Some("{}"),
            },
            Hook {
                on: "subagentStop",
                moments: &[Moment::SubagentEnd],
                ways: &[FOLLOW],
                quiet: None,
            },
            Hook {
                on: "afterAgentResponse",
                moments: &[Moment::Said],
                ways: &[],
                quiet: None,
            },
            Hook {
                on: "afterAgentThought",
                moments: &[Moment::Said],
                ways: &[],
                quiet: None,
            },
            Hook {
                on: "preCompact",
                moments: &[Moment::Compacting],
                ways: &[],
                quiet: None,
            },
            Hook {
                on: "stop",
                moments: &[Moment::TurnEnd],
                ways: &[FOLLOW],
                quiet: None,
            },
        ],
    }),
    mcp: Mcp::Json {
        file: "mcp.json",
        at: &["mcpServers"],
        entry: Entry::Plain,
    },
    // Its hooks name tools by kind; its transcripts by name, as seen in
    // Cursor's own on this computer.
    tools: &[
        ("Read", Verb::Read),
        ("ReadLints", Verb::Read),
        ("WebFetch", Verb::Read),
        ("Grep", Verb::Search),
        ("Glob", Verb::Search),
        ("SemanticSearch", Verb::Search),
        ("WebSearch", Verb::Search),
        ("Write", Verb::Edit),
        ("StrReplace", Verb::Edit),
        ("Delete", Verb::Edit),
        ("Shell", Verb::Run),
        ("AwaitShell", Verb::Run),
        ("Task", Verb::Hand),
        ("AskQuestion", Verb::Ask),
        ("CreatePlan", Verb::Plan),
        ("TodoWrite", Verb::Plan),
    ],
    plans: &[],
    readers: &[],
    foreign: &[],
    prompt_var: None,
    sessions: Some(Sessions {
        at: "~/.cursor/projects/<folder>/agent-transcripts/<id>/<id>.jsonl",
        format: Format::Cursor,
        by_id: None,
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
    program: "agent",
    head: &[],
    tail: &[],
    run: &[
        &["-p", "{prompt}"],
        &["--output-format", "stream-json"],
        &["--force"],
        &["--trust"],
        &["--sandbox", "enabled"],
        &["--workspace", "{dir}"],
        &["--model", "{model}"],
    ],
    resume: &[&["--resume", "{id}"]],
    resume_run: None,
    resume_tail: &[],
    without: &[],
    with: &[],
    files: Files::RunHome,
    sandbox: Sandboxes {
        mac: Confined::Own,
        linux: Confined::Own,
        windows: Confined::Wsl,
    },
    ask: Ask::Words,
    sign_in: SignIn {
        probe: &["agent", "status", "--format", "json"],
        signed_out: &["unauthenticated"],
        billing: Billing::Plan,
        how: "Sign in to Cursor's command line: run `agent login`.",
    },
    model: ModelAt {
        reported: Some(("/model", "system", "init")),
        default_at: None,
    },
    transcript: Transcript {
        reader: Reader::Session(Format::Cursor),
        at: None,
        leaves: &[],
    },
    unverified: "Tried by hand on agent 2026.11.13: each run gets a home of its own (its hooks and MCP servers, none in the run without kelve, and a link to the login keychain on macOS for its sign-in; elsewhere CURSOR_API_KEY). `agent -p` fires no `stop` and no `beforeSubmitPrompt`, so lines for saying it's done and for the person's message don't reach a headless run, and none fires as a session resumes. Its transcript has no call ids or results: the run with kelve is read from kelve's own log.",
};
