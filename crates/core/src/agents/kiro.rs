//! Kiro: its CLI (`kiro-cli`, version 3) and editor. kiro.dev/docs/hooks,
//! /docs/hooks/types, /docs/hooks/actions, /docs/cli/v3/hooks-migration,
//! /docs/mcp/configuration, read 13 November 2026. Hooks are files of
//! their own in `~/.kiro/hooks/`. What a command prints, exiting 0, is
//! added to the agent's context; exiting otherwise, what it printed to
//! standard error goes to the agent, and before a tool the call is
//! refused. The person's message comes in `USER_PROMPT`, not the event.
//! Its docs give no subagent events, and don't say where it keeps its
//! sessions, beyond "per directory".

use super::headless::*;
use super::*;

const PLAIN: Way = Way {
    lands: Lands::Beside,
    wrap: Wrap::Plain,
};

pub const ADAPTER: Adapter = Adapter {
    name: "kiro",
    shown: "Kiro",
    aliases: &["kiro-cli"],
    root: Root {
        home: ".kiro",
        var: None,
    },
    marks: &[".kiro"],
    commands: &["kiro-cli"],
    hooks: Some(Hooks {
        file: "hooks/kelve.json",
        layout: Layout::Kiro,
        events: &[
            Hook {
                on: "SessionStart",
                moments: &[Moment::Start],
                ways: &[Way {
                    lands: Lands::Start,
                    wrap: Wrap::Plain,
                }],
                quiet: None,
            },
            Hook {
                on: "UserPromptSubmit",
                moments: &[Moment::Prompt],
                ways: &[Way {
                    lands: Lands::Prompt,
                    wrap: Wrap::Plain,
                }],
                quiet: None,
            },
            Hook {
                on: "PreToolUse",
                moments: &[Moment::BeforeTool],
                ways: &[
                    PLAIN,
                    Way {
                        lands: Lands::Refusal,
                        wrap: Wrap::Stderr,
                    },
                ],
                quiet: None,
            },
            Hook {
                on: "PostToolUse",
                moments: &[Moment::AfterTool],
                ways: &[PLAIN],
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
                on: "PostCompact",
                moments: &[Moment::Compacted],
                ways: &[Way {
                    lands: Lands::Start,
                    wrap: Wrap::Plain,
                }],
                quiet: None,
            },
            Hook {
                on: "Stop",
                moments: &[Moment::TurnEnd],
                ways: &[Way {
                    lands: Lands::Continue,
                    wrap: Wrap::Decision("block"),
                }],
                quiet: None,
            },
        ],
    }),
    mcp: Mcp::Json {
        file: "settings/mcp.json",
        at: &["mcpServers"],
        entry: Entry::Plain,
    },
    tools: &[
        ("read_file", Verb::Read),
        ("web_fetch", Verb::Read),
        ("list_directory", Verb::Search),
        ("file_search", Verb::Search),
        ("grep_search", Verb::Search),
        ("remote_web_search", Verb::Search),
        ("fs_write", Verb::Edit),
        ("fs_append", Verb::Edit),
        ("str_replace", Verb::Edit),
        ("delete_file", Verb::Edit),
        ("execute_bash", Verb::Run),
        ("execute_pwsh", Verb::Run),
        ("invoke_sub_agent", Verb::Hand),
    ],
    plans: &[],
    readers: &[],
    foreign: &[],
    prompt_var: Some("USER_PROMPT"),
    sessions: None,
    summaries: None,
    then: None,
    // What it adds before compacting is cut at 3,000 characters; the rest
    // have no documented limit.
    works: Works::Well,
    most: MOST,
    headless: Some(HEADLESS),
};

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Caveats,
    program: "kiro-cli",
    head: &[&["chat"]],
    tail: &[],
    run: &[
        &["--no-interactive"],
        &["--v3"],
        &["--trust-all-tools"],
        &["--output-format", "stream-json"],
        &["--sandbox"],
        &["--model", "{model}"],
        &["{prompt}"],
    ],
    resume: &[&["chat", "--resume-id", "{id}"]],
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
        billing: Billing::Key("KIRO_API_KEY"),
        how: "Kiro runs with no one at it only with an API key, on its Pro plans and up.",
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
    unverified: "Not tried: it needs an API key, has no per-run MCP flag, its sandbox's systems aren't listed, resuming by id may be for cloud sessions only, and kelve can't read its runs yet.",
};
