//! Claude Code, wherever it runs: the terminal, the desktop app, IDEs.
//! code.claude.com/docs/en/hooks, /mcp, /settings-reference, /sessions,
//! /tools-reference, read 13 November 2026. Text a hook adds is wrapped in
//! a system reminder: at the start of the conversation (or a subagent's),
//! beside the prompt, beside a tool's result, or, at a turn's end, as
//! "Stop hook feedback" that keeps it going. Plans and questions come as
//! `PreToolUse` on `ExitPlanMode` and `AskUserQuestion`.

use super::headless::*;
use super::*;

const CONTEXT: Way = Way {
    lands: Lands::Beside,
    wrap: Wrap::Specific,
};

pub const ADAPTER: Adapter = Adapter {
    name: "claude",
    shown: "Claude Code",
    aliases: &["claude-code", "claudecode"],
    root: Root {
        home: ".claude",
        var: Some("CLAUDE_CONFIG_DIR"),
    },
    marks: &[".claude"],
    commands: &["claude"],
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
                    CONTEXT,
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
                ways: &[CONTEXT],
                quiet: None,
            },
            Hook {
                on: "PostToolUseFailure",
                moments: &[Moment::AfterTool],
                ways: &[CONTEXT],
                quiet: None,
            },
            Hook {
                on: "PostToolBatch",
                moments: &[Moment::Batch],
                ways: &[Way {
                    lands: Lands::NextRequest,
                    wrap: Wrap::Specific,
                }],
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
                ways: &[Way {
                    lands: Lands::Continue,
                    wrap: Wrap::Specific,
                }],
                quiet: None,
            },
            Hook {
                on: "TaskCompleted",
                moments: &[Moment::TaskDone],
                ways: &[Way {
                    lands: Lands::Continue,
                    wrap: Wrap::Stderr,
                }],
                quiet: None,
            },
            Hook {
                on: "PreCompact",
                moments: &[Moment::Compacting],
                ways: &[Way {
                    lands: Lands::Summary,
                    wrap: Wrap::Plain,
                }],
                quiet: None,
            },
            Hook {
                on: "Stop",
                moments: &[Moment::TurnEnd],
                ways: &[Way {
                    lands: Lands::Continue,
                    wrap: Wrap::Specific,
                }],
                quiet: None,
            },
        ],
    }),
    mcp: Mcp::Command {
        add: &[
            "claude", "mcp", "add", "--scope", "user", "kelve", "--", "{kelve}", "mcp",
        ],
        remove: &["claude", "mcp", "remove", "kelve", "--scope", "user"],
        get: &["claude", "mcp", "get", "kelve"],
    },
    tools: &[
        ("Read", Verb::Read),
        ("NotebookRead", Verb::Read),
        ("WebFetch", Verb::Read),
        ("Glob", Verb::Search),
        ("Grep", Verb::Search),
        ("LSP", Verb::Search),
        ("WebSearch", Verb::Search),
        ("ToolSearch", Verb::Search),
        ("Edit", Verb::Edit),
        ("MultiEdit", Verb::Edit),
        ("Write", Verb::Edit),
        ("NotebookEdit", Verb::Edit),
        ("Bash", Verb::Run),
        ("PowerShell", Verb::Run),
        ("Monitor", Verb::Run),
        ("Agent", Verb::Hand),
        ("Task", Verb::Hand),
        ("AskUserQuestion", Verb::Ask),
        ("EnterPlanMode", Verb::Plan),
        ("ExitPlanMode", Verb::Plan),
        ("TodoWrite", Verb::Plan),
        ("TaskCreate", Verb::Plan),
        ("TaskUpdate", Verb::Plan),
        ("SendMessage", Verb::Say),
        ("SubagentHandback", Verb::Say),
    ],
    plans: &["ExitPlanMode"],
    readers: &["Explore", "Plan"],
    // Cursor runs Claude Code's user hooks as its own, by default.
    foreign: &["cursor_version"],
    prompt_var: None,
    sessions: Some(Sessions {
        at: "~/.claude/projects/<folder>/<session>.jsonl, subagents in <session>/subagents/",
        format: Format::Claude,
        by_id: None,
    }),
    summaries: Some(Summaries {
        file: "settings.json",
        key: "showThinkingSummaries",
    }),
    then: None,
    works: Works::Best,
    most: 10_000,
    headless: Some(HEADLESS),
};

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Works,
    program: "claude",
    head: &[],
    tail: &[],
    run: &[
        &["-p", "{prompt}"],
        &["--output-format", "stream-json"],
        &["--verbose"],
        &["--include-hook-events"],
        &["--setting-sources", "project"],
        &["--settings", "{settings}"],
        &["--strict-mcp-config"],
        &["--mcp-config", "{mcp}"],
        &["--permission-mode", "acceptEdits"],
        &["--permission-prompts", "none"],
        &["--disallowedTools", CLAUDE_KEPT_OUT],
        &["--max-budget-usd", "{budget}"],
        &["--model", "{model}"],
        &["--session-id", "{session}"],
    ],
    resume: &[&["--resume", "{id}"]],
    resume_run: None,
    resume_tail: &[],
    without: &[],
    with: &[&["--allowedTools", "mcp__kelve__ask_kelve"]],
    files: Files::Claude,
    sandbox: Sandboxes {
        mac: Confined::Own,
        linux: Confined::Own,
        windows: Confined::Wsl,
    },
    ask: Ask::Removed("--permission-prompts none"),
    sign_in: SignIn {
        probe: &["claude", "auth", "status"],
        signed_out: &["not logged in", "\"loggedin\": false"],
        billing: Billing::Plan,
        how: "Sign in to Claude Code: run `claude`, and follow what it says.",
    },
    model: ModelAt {
        reported: Some(("/model", "system", "init")),
        default_at: Some(("settings.json", "model")),
    },
    transcript: Transcript {
        reader: Reader::Session(Format::Claude),
        at: Some("projects/{folder}/{session}.jsonl"),
        leaves: &["projects/{folder}", "session-env/{session}"],
    },
    unverified: "",
};
