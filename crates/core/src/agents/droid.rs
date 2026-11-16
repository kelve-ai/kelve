//! Factory Droid. docs.factory.com/reference/hooks-reference,
//! /cli/configuration/mcp, /cli/configuration/settings, read 13 November
//! 2026. Its hooks file is keyed by event at its top. Text goes in at a
//! session's start (and again after compacting, whose `source` says so),
//! with the person's message and after a tool; before a tool, only a
//! refusal. A turn or a subagent that ends can be kept going with a
//! reason. It snapshots its hooks as it starts, and shows changes in
//! `/hooks`. Its session files have no published form.

use super::headless::*;
use super::*;

const CONTINUE: Way = Way {
    lands: Lands::Continue,
    wrap: Wrap::Decision("block"),
};

pub const ADAPTER: Adapter = Adapter {
    name: "droid",
    shown: "Factory Droid",
    aliases: &["factory"],
    root: Root {
        home: ".factory",
        var: None,
    },
    marks: &[".factory"],
    commands: &["droid"],
    hooks: Some(Hooks {
        file: "hooks.json",
        layout: Layout::Nested {
            under: None,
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
                ways: &[Way {
                    lands: Lands::Refusal,
                    wrap: Wrap::Refuse,
                }],
                quiet: None,
            },
            Hook {
                on: "PostToolUse",
                moments: &[Moment::AfterTool],
                ways: &[Way {
                    lands: Lands::Beside,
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
                on: "PreCompact",
                moments: &[Moment::Compacting],
                ways: &[],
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
        file: "mcp.json",
        at: &["mcpServers"],
        entry: Entry::Stdio,
    },
    tools: &[
        ("Read", Verb::Read),
        ("FetchUrl", Verb::Read),
        ("LS", Verb::Search),
        ("Glob", Verb::Search),
        ("Grep", Verb::Search),
        ("WebSearch", Verb::Search),
        ("Edit", Verb::Edit),
        ("Create", Verb::Edit),
        ("ApplyPatch", Verb::Edit),
        ("Execute", Verb::Run),
        ("Task", Verb::Hand),
        ("TodoWrite", Verb::Plan),
    ],
    plans: &[],
    readers: &[],
    foreign: &[],
    prompt_var: None,
    sessions: None,
    summaries: None,
    then: Some("In Factory Droid, look over kelve's hooks in /hooks, or restart it."),
    works: Works::Partly,
    most: MOST,
    headless: Some(HEADLESS),
};

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Caveats,
    program: "droid",
    head: &[&["exec"]],
    tail: &[],
    run: &[
        &["--auto", "medium"],
        &["-o", "stream-json"],
        &["--cwd", "{dir}"],
        &["-m", "{model}"],
        &["{prompt}"],
    ],
    resume: &[&["exec", "-s", "{id}"]],
    resume_run: None,
    resume_tail: &[],
    without: &[&["--remove-tools", "MCP:kelve"]],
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
        billing: Billing::Key("FACTORY_API_KEY"),
        how: "Factory Droid runs with no one at it with a key, in FACTORY_API_KEY.",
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
    unverified: "Not tried: `droid exec` is documented with a key, its JSON-RPC mode could bring its questions to kelve (not built), and kelve can't read its runs yet.",
};
