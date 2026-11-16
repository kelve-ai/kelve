//! Augment's CLI, Auggie. docs.augmentcode.com/cli/hooks,
//! /cli/integrations, /cli/config, read 13 November 2026. Only two of its
//! events reach the model: before a tool, a refusal; after it, text
//! appended to the result. Its session start, the person's message and a
//! turn's end run in the background, and their output goes nowhere, so
//! kelve only watches them. Its docs don't say where it keeps sessions.

use super::headless::*;
use super::*;

pub const ADAPTER: Adapter = Adapter {
    name: "augment",
    shown: "Augment",
    aliases: &["auggie"],
    root: Root {
        home: ".augment",
        var: None,
    },
    marks: &[".augment"],
    commands: &["auggie"],
    hooks: Some(Hooks {
        file: "settings.json",
        layout: Layout::Nested {
            under: Some("hooks"),
            named: false,
        },
        events: &[
            Hook {
                on: "SessionStart",
                moments: &[Moment::Start],
                ways: &[],
                quiet: None,
            },
            Hook {
                on: "PromptSubmit",
                moments: &[Moment::Prompt],
                ways: &[],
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
                    lands: Lands::InResult,
                    wrap: Wrap::Specific,
                }],
                quiet: None,
            },
            Hook {
                on: "Stop",
                moments: &[Moment::TurnEnd],
                ways: &[],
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
        ("read", Verb::Read),
        ("view", Verb::Read),
        ("web-fetch", Verb::Read),
        ("grep", Verb::Search),
        ("find", Verb::Search),
        ("codebase-retrieval", Verb::Search),
        ("web-search", Verb::Search),
        ("edit", Verb::Edit),
        ("write", Verb::Edit),
        ("str-replace-editor", Verb::Edit),
        ("save-file", Verb::Edit),
        ("remove-files", Verb::Edit),
        ("bash", Verb::Run),
        ("launch-process", Verb::Run),
    ],
    plans: &[],
    readers: &[],
    foreign: &[],
    prompt_var: None,
    sessions: None,
    summaries: None,
    then: None,
    works: Works::Partly,
    most: MOST,
    headless: Some(HEADLESS),
};

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Caveats,
    program: "auggie",
    head: &[],
    tail: &[],
    run: &[
        &["--print"],
        &["--mode", "json"],
        &["-w", "{dir}"],
        &["--mcp-config", "{mcp}"],
        &["{prompt}"],
    ],
    resume: &[&["-c"]],
    resume_run: None,
    resume_tail: &[],
    without: &[],
    with: &[],
    files: Files::Mcp,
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
        how: "Sign in to Augment: run `auggie auth login`.",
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
    unverified: "Not tried: whether `--print` uses its sign-in isn't documented, it resumes the latest session, and kelve can't read its runs yet. It has no sandbox: kelve confines it.",
};
