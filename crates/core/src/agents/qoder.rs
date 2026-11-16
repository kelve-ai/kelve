//! Qoder: its CLI (`qodercli`) and editor. docs.qoder.com/cli/hooks,
//! /cli/hooks-reference, /cli/mcp-servers, /cli/sessions,
//! /extensions/hooks, read 13 November 2026. Its hooks are shaped as Claude
//! Code's, in the settings both read, and each answer must name its event.
//! Where what a hook adds lands, and how much it may be, isn't documented.
//! At a turn's end only what it prints to standard error, exiting 2, goes
//! to the agent. Its editor reads hooks only as it starts. Its session
//! files have no published form.

use super::headless::*;
use super::*;

const CONTEXT: Way = Way {
    lands: Lands::Beside,
    wrap: Wrap::Specific,
};
const CONTINUE: Way = Way {
    lands: Lands::Continue,
    wrap: Wrap::Stderr,
};

pub const ADAPTER: Adapter = Adapter {
    name: "qoder",
    shown: "Qoder",
    aliases: &["qodercli"],
    root: Root {
        home: ".qoder",
        var: Some("QODER_CONFIG_DIR"),
    },
    marks: &[".qoder"],
    commands: &["qodercli", "qoder"],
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
                moments: &[Moment::BeforeTool],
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
        ("Read", Verb::Read),
        ("read_file", Verb::Read),
        ("WebFetch", Verb::Read),
        ("fetch_content", Verb::Read),
        ("Grep", Verb::Search),
        ("grep_code", Verb::Search),
        ("Glob", Verb::Search),
        ("search_file", Verb::Search),
        ("LS", Verb::Search),
        ("list_dir", Verb::Search),
        ("WebSearch", Verb::Search),
        ("search_web", Verb::Search),
        ("Write", Verb::Edit),
        ("create_file", Verb::Edit),
        ("Edit", Verb::Edit),
        ("search_replace", Verb::Edit),
        ("edit_file", Verb::Edit),
        ("delete_file", Verb::Edit),
        ("Bash", Verb::Run),
        ("run_in_terminal", Verb::Run),
        ("Task", Verb::Hand),
        ("Agent", Verb::Hand),
        ("TodoWrite", Verb::Plan),
        ("todo_write", Verb::Plan),
    ],
    plans: &[],
    readers: &[],
    foreign: &[],
    prompt_var: None,
    sessions: None,
    summaries: None,
    then: Some("Restart Qoder's editor, if you use it, so it reads kelve's hooks."),
    works: Works::Well,
    most: MOST,
    headless: Some(HEADLESS),
};

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Caveats,
    program: "qodercli",
    head: &[],
    tail: &[],
    run: &[
        &["-p", "{prompt}"],
        &["-o", "stream-json"],
        &["--permission-mode", "accept_edits"],
        &["-w", "{dir}"],
        &["--setting-sources", "project"],
        &["--settings", "{settings}"],
        &["--strict-mcp-config"],
        &["--mcp-config", "{mcp}"],
        &["--model", "{model}"],
    ],
    resume: &[&["-r", "{id}"]],
    resume_run: None,
    resume_tail: &[],
    without: &[],
    with: &[],
    files: Files::Claude,
    sandbox: Sandboxes {
        mac: Confined::Kelve,
        linux: Confined::Kelve,
        windows: Confined::Wsl,
    },
    ask: Ask::Words,
    sign_in: SignIn {
        probe: &[],
        signed_out: &[],
        billing: Billing::Plan,
        how: "Sign in to Qoder: run `qodercli`.",
    },
    model: ModelAt {
        reported: None,
        default_at: None,
    },
    transcript: Transcript {
        reader: Reader::Stream(Format::Claude),
        at: None,
        leaves: &[],
    },
    unverified: "Not tried: whether `-p` uses its sign-in isn't documented, and its stream is taken to be Claude Code's shape. It has no sandbox: kelve confines it.",
};
