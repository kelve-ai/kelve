//! Gemini CLI. geminicli.com/docs/hooks/reference, /docs/hooks,
//! /docs/tools/mcp-server, /docs/cli/session-management, read 13 November
//! 2026; its pages say Antigravity CLI replaced it on 18 June 2026 for
//! some accounts, and it's documented still. Text goes in as the first
//! turn of a session, appended to the person's message for that turn, or
//! appended to a tool's result. Before a tool, only a refusal, as a tool
//! error. A turn that ends can be sent back with a new prompt. It has no
//! event after compacting, nor for subagents. `BeforeModel` can rewrite
//! each request whole; kelve doesn't, so it isn't on it.

use super::headless::*;
use super::*;

pub const ADAPTER: Adapter = Adapter {
    name: "gemini",
    shown: "Gemini CLI",
    aliases: &["gemini-cli"],
    root: Root {
        home: ".gemini",
        var: None,
    },
    marks: &[".gemini/settings.json", ".gemini/tmp"],
    commands: &["gemini"],
    hooks: Some(Hooks {
        file: "settings.json",
        layout: Layout::Nested {
            under: Some("hooks"),
            named: true,
        },
        events: &[
            Hook {
                on: "SessionStart",
                moments: &[Moment::Start],
                ways: &[Way {
                    lands: Lands::Start,
                    wrap: Wrap::Specific,
                }],
                quiet: None,
            },
            Hook {
                on: "BeforeAgent",
                moments: &[Moment::Prompt],
                ways: &[Way {
                    lands: Lands::Prompt,
                    wrap: Wrap::Specific,
                }],
                quiet: None,
            },
            Hook {
                on: "BeforeTool",
                moments: &[Moment::BeforeTool, Moment::Plan, Moment::Question],
                ways: &[Way {
                    lands: Lands::Refusal,
                    wrap: Wrap::Decision("deny"),
                }],
                quiet: None,
            },
            Hook {
                on: "AfterTool",
                moments: &[Moment::AfterTool],
                ways: &[Way {
                    lands: Lands::InResult,
                    wrap: Wrap::Specific,
                }],
                quiet: None,
            },
            Hook {
                on: "PreCompress",
                moments: &[Moment::Compacting],
                ways: &[],
                quiet: None,
            },
            Hook {
                on: "AfterAgent",
                moments: &[Moment::TurnEnd],
                ways: &[Way {
                    lands: Lands::Continue,
                    wrap: Wrap::Decision("deny"),
                }],
                quiet: None,
            },
        ],
    }),
    mcp: Mcp::Json {
        file: "settings.json",
        at: &["mcpServers"],
        entry: Entry::Plain,
    },
    tools: &[
        ("read_file", Verb::Read),
        ("read_many_files", Verb::Read),
        ("web_fetch", Verb::Read),
        ("glob", Verb::Search),
        ("grep_search", Verb::Search),
        ("search_file_content", Verb::Search),
        ("list_directory", Verb::Search),
        ("google_web_search", Verb::Search),
        ("write_file", Verb::Edit),
        ("replace", Verb::Edit),
        ("run_shell_command", Verb::Run),
        ("invoke_agent", Verb::Hand),
        ("ask_user", Verb::Ask),
        ("enter_plan_mode", Verb::Plan),
        ("exit_plan_mode", Verb::Plan),
        ("write_todos", Verb::Plan),
    ],
    plans: &["exit_plan_mode"],
    readers: &[],
    foreign: &[],
    prompt_var: None,
    sessions: Some(Sessions {
        at: "~/.gemini/tmp/<project>/chats/session-<time>-<id>.jsonl",
        format: Format::Gemini,
        by_id: None,
    }),
    // It keeps its thoughts in its session files already.
    summaries: None,
    then: Some("Restart Gemini CLI, so it reads kelve's hooks."),
    works: Works::Partly,
    most: MOST,
    headless: Some(HEADLESS),
};

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Caveats,
    program: "gemini",
    head: &[],
    tail: &[],
    run: &[
        &["-p", "{prompt}"],
        &["--output-format", "stream-json"],
        &["--approval-mode", "yolo"],
        &["-m", "{model}"],
    ],
    resume: &[&["--resume", "latest"]],
    resume_run: None,
    resume_tail: &[],
    without: &[],
    with: &[],
    files: Files::None,
    sandbox: Sandboxes {
        mac: Confined::Kelve,
        linux: Confined::Kelve,
        windows: Confined::No,
    },
    ask: Ask::Words,
    sign_in: SignIn {
        probe: &[],
        signed_out: &[],
        billing: Billing::Plan,
        how: "Sign in to Gemini CLI: run `gemini`, and choose how.",
    },
    model: ModelAt {
        reported: None,
        default_at: Some(("settings.json", "model.name")),
    },
    transcript: Transcript {
        reader: Reader::Session(Format::Gemini),
        at: None,
        leaves: &[],
    },
    unverified: "Not tried. kelve runs it in its own sandbox, since off macOS its own is a container kelve's hook isn't in; it resumes by latest, not by id. Antigravity's command line replaced it for unpaid accounts on 18 June 2026.",
};
