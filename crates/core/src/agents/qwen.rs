//! Qwen Code. qwenlm.github.io/qwen-code-docs/en/users/features/hooks,
//! /features/mcp, /configuration/settings, read 13 November 2026, with its
//! source (github.com/QwenLM/qwen-code) for where it keeps sessions. Its
//! hooks are shaped as Claude Code's, and each answer must name its event.
//! What a hook adds before or after a tool is appended to the tool's
//! result; with the person's message, a part of its own. It reads hooks as
//! a session starts.

use super::headless::*;
use super::*;

const IN_RESULT: Way = Way {
    lands: Lands::InResult,
    wrap: Wrap::Specific,
};
const CONTINUE: Way = Way {
    lands: Lands::Continue,
    wrap: Wrap::Decision("block"),
};

pub const ADAPTER: Adapter = Adapter {
    name: "qwen",
    shown: "Qwen Code",
    aliases: &["qwen-code"],
    root: Root {
        home: ".qwen",
        var: Some("QWEN_HOME"),
    },
    marks: &[".qwen"],
    commands: &["qwen"],
    hooks: Some(Hooks {
        file: "settings.json",
        layout: Layout::Nested {
            under: Some("hooks"),
            named: false,
        },
        events: &[
            Hook {
                on: "SessionStart",
                moments: &[Moment::Start, Moment::Compacted],
                ways: &[Way {
                    lands: Lands::Start,
                    wrap: Wrap::Specific,
                }],
                quiet: None,
            },
            Hook {
                on: "UserPromptSubmit",
                moments: &[Moment::Prompt],
                ways: &[Way {
                    lands: Lands::Prompt,
                    wrap: Wrap::Specific,
                }],
                quiet: None,
            },
            Hook {
                on: "PreToolUse",
                moments: &[Moment::BeforeTool, Moment::Plan, Moment::Question],
                ways: &[
                    IN_RESULT,
                    Way {
                        lands: Lands::Refusal,
                        wrap: Wrap::Refuse,
                    },
                ],
                quiet: None,
            },
            Hook {
                on: "PostToolUse",
                moments: &[Moment::AfterTool],
                ways: &[IN_RESULT],
                quiet: None,
            },
            Hook {
                on: "PostToolUseFailure",
                moments: &[Moment::AfterTool],
                ways: &[IN_RESULT],
                quiet: None,
            },
            Hook {
                on: "PostToolBatch",
                moments: &[Moment::Batch],
                ways: &[IN_RESULT],
                quiet: None,
            },
            Hook {
                on: "SubagentStart",
                moments: &[Moment::SubagentStart],
                ways: &[Way {
                    lands: Lands::Start,
                    wrap: Wrap::Specific,
                }],
                quiet: None,
            },
            Hook {
                on: "SubagentStop",
                moments: &[Moment::SubagentEnd],
                ways: &[CONTINUE],
                quiet: None,
            },
            Hook {
                on: "Stop",
                moments: &[Moment::TurnEnd],
                ways: &[CONTINUE],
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
        ("web_fetch", Verb::Read),
        ("glob", Verb::Search),
        ("grep_search", Verb::Search),
        ("search_file_content", Verb::Search),
        ("list_directory", Verb::Search),
        ("web_search", Verb::Search),
        ("lsp", Verb::Search),
        ("write_file", Verb::Edit),
        ("edit", Verb::Edit),
        ("replace", Verb::Edit),
        ("notebook_edit", Verb::Edit),
        ("run_shell_command", Verb::Run),
        ("exec", Verb::Run),
        ("agent", Verb::Hand),
        ("task", Verb::Hand),
        ("ask_user_question", Verb::Ask),
        ("todo_write", Verb::Plan),
        ("enter_plan_mode", Verb::Plan),
        ("exit_plan_mode", Verb::Plan),
        ("send_message", Verb::Say),
    ],
    plans: &["exit_plan_mode"],
    readers: &[],
    foreign: &[],
    prompt_var: None,
    sessions: Some(Sessions {
        at: "~/.qwen/projects/<folder>/chats/<session>.jsonl",
        format: Format::Qwen,
        by_id: None,
    }),
    summaries: None,
    then: Some("Restart Qwen Code, or open /hooks, so it reads kelve's hooks."),
    works: Works::Well,
    most: MOST,
    headless: Some(HEADLESS),
};

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Caveats,
    program: "qwen",
    head: &[],
    tail: &[],
    run: &[
        &["-p", "{prompt}"],
        &["-o", "stream-json"],
        &["--approval-mode", "yolo"],
        &["-m", "{model}"],
        &["--max-session-turns", "40"],
        &["--max-wall-time", "300"],
    ],
    resume: &[&["--resume", "{id}"]],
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
        how: "Give Qwen Code a key or a plan: run `qwen`. Its free sign-in ended on 15 April 2026.",
    },
    model: ModelAt {
        reported: None,
        default_at: None,
    },
    transcript: Transcript {
        reader: Reader::Session(Format::Qwen),
        at: None,
        leaves: &[],
    },
    unverified: "Not tried. kelve runs it in its own sandbox, as Gemini CLI; whether it reads per-run MCP flags isn't documented.",
};
