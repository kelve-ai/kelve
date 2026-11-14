//! Factory Droid. docs.factory.com/reference/hooks-reference,
//! /cli/configuration/mcp, /cli/configuration/settings, read 13 November
//! 2026. Its hooks file is keyed by event at its top. Text goes in at a
//! session's start (and again after compacting, whose `source` says so),
//! with the person's message and after a tool; before a tool, only a
//! refusal. A turn or a subagent that ends can be kept going with a
//! reason. It snapshots its hooks as it starts, and shows changes in
//! `/hooks`. Its session files have no published form.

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
};
