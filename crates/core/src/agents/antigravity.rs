//! Google Antigravity: its app, editor and CLI (`agy`).
//! antigravity.google/docs/hooks, /docs/mcp, read 13 November 2026. Text
//! goes in as steps: at a session's start, and before each request to its
//! model (`PreInvocation`). Nothing can be added after a tool, so what
//! kelve has then waits for the next request. Before a tool its hook must
//! decide, and what "allow" does to the person's own permission prompts
//! isn't documented, so kelve isn't on it. At a turn's end it must decide
//! too: "continue" goes on, with the reason; anything else stops. Its MCP
//! tools are called through `call_mcp_tool` unless set eager.

use super::headless::*;
use super::*;

pub const ADAPTER: Adapter = Adapter {
    name: "antigravity",
    shown: "Antigravity",
    aliases: &["agy"],
    root: Root {
        home: ".gemini",
        var: None,
    },
    marks: &[
        ".gemini/antigravity",
        ".gemini/antigravity-cli",
        ".gemini/antigravity-ide",
    ],
    commands: &["agy"],
    hooks: Some(Hooks {
        file: "config/hooks.json",
        layout: Layout::Named,
        events: &[
            Hook {
                on: "SessionStart",
                moments: &[Moment::Start],
                ways: &[Way {
                    lands: Lands::Start,
                    wrap: Wrap::Steps,
                }],
                quiet: None,
            },
            Hook {
                on: "PostToolUse",
                moments: &[Moment::AfterTool],
                ways: &[],
                quiet: None,
            },
            Hook {
                on: "PreInvocation",
                moments: &[Moment::Batch],
                ways: &[Way {
                    lands: Lands::NextRequest,
                    wrap: Wrap::Steps,
                }],
                quiet: None,
            },
            Hook {
                on: "Stop",
                moments: &[Moment::TurnEnd],
                ways: &[Way {
                    lands: Lands::Continue,
                    wrap: Wrap::Decision("continue"),
                }],
                quiet: Some(r#"{"decision":"stop"}"#),
            },
        ],
    }),
    mcp: Mcp::Json {
        file: "config/mcp_config.json",
        at: &["mcpServers"],
        entry: Entry::Plain,
    },
    tools: &[
        ("view_file", Verb::Read),
        ("read_url_content", Verb::Read),
        ("list_dir", Verb::Search),
        ("find_by_name", Verb::Search),
        ("grep_search", Verb::Search),
        ("search_web", Verb::Search),
        ("write_to_file", Verb::Edit),
        ("replace_file_content", Verb::Edit),
        ("multi_replace_file_content", Verb::Edit),
        ("run_command", Verb::Run),
        ("invoke_subagent", Verb::Hand),
        ("ask_question", Verb::Ask),
        ("manage_task", Verb::Plan),
        ("send_message", Verb::Say),
    ],
    plans: &[],
    readers: &[],
    foreign: &[],
    prompt_var: None,
    // `brain/<conversation>/.system_generated/logs/transcript.jsonl`, in a
    // form its docs don't give.
    sessions: None,
    summaries: None,
    then: Some("Restart Antigravity, so it reads kelve's hooks."),
    works: Works::Partly,
    most: MOST,
    headless: Some(HEADLESS),
};

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Caveats,
    program: "agy",
    head: &[],
    tail: &[],
    run: &[
        &["-p", "{prompt}"],
        &["--output-format", "stream-json"],
        &["--sandbox"],
        &["--dangerously-skip-permissions"],
        &["--model", "{model}"],
    ],
    resume: &[&["--conversation", "{id}"]],
    resume_run: None,
    resume_tail: &[],
    without: &[],
    with: &[],
    files: Files::None,
    sandbox: Sandboxes {
        mac: Confined::Own,
        linux: Confined::Own,
        windows: Confined::No,
    },
    ask: Ask::Words,
    sign_in: SignIn {
        probe: &[],
        signed_out: &[],
        billing: Billing::Plan,
        how: "Sign in to Antigravity: run `agy` once.",
    },
    model: ModelAt {
        reported: None,
        default_at: None,
    },
    transcript: Transcript {
        reader: Reader::None,
        at: None,
        leaves: &[],
    },
    unverified: "Whether hooks and MCP servers run headless isn't documented, an open issue says `agy -p` can hang with no terminal, and kelve can't read its runs yet.",
};
