//! Codex: the CLI, and the ChatGPT app's Codex modes, which read the same
//! settings. learn.chatgpt.com/docs/hooks, /docs/config-file/
//! config-reference, /docs/extend/mcp, read 13 November 2026, with its
//! source (github.com/openai/codex) where they're silent. Text a hook adds
//! is a developer message. Hooks run only once the person trusts them in
//! `/hooks`. Its shell is `Bash` to a hook, and its edits `apply_patch`.
//! Hosted tools, web search among them, fire no hooks.

use super::headless::*;
use super::*;

const CONTEXT: Way = Way {
    lands: Lands::Beside,
    wrap: Wrap::Specific,
};
const START: Way = Way {
    lands: Lands::Start,
    wrap: Wrap::Specific,
};
const CONTINUE: Way = Way {
    lands: Lands::Continue,
    wrap: Wrap::Decision("block"),
};

pub const ADAPTER: Adapter = Adapter {
    name: "codex",
    shown: "Codex",
    aliases: &["codex-cli", "openai-codex"],
    root: Root {
        home: ".codex",
        var: Some("CODEX_HOME"),
    },
    marks: &[".codex"],
    commands: &["codex"],
    hooks: Some(Hooks {
        file: "hooks.json",
        layout: Layout::Nested {
            under: Some("hooks"),
            named: false,
        },
        events: &[
            Hook {
                on: "SessionStart",
                moments: &[Moment::Start, Moment::Compacted],
                ways: &[START],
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
                moments: &[Moment::BeforeTool, Moment::Question],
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
                on: "SubagentStart",
                moments: &[Moment::SubagentStart],
                ways: &[START],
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
    mcp: Mcp::Command {
        add: &["codex", "mcp", "add", "kelve", "--", "{kelve}", "mcp"],
        remove: &["codex", "mcp", "remove", "kelve"],
        get: &["codex", "mcp", "get", "kelve"],
    },
    tools: &[
        ("view_image", Verb::Read),
        ("tool_search", Verb::Search),
        ("apply_patch", Verb::Edit),
        ("Edit", Verb::Edit),
        ("Write", Verb::Edit),
        ("Bash", Verb::Run),
        ("shell", Verb::Run),
        ("exec_command", Verb::Run),
        ("spawn_agent", Verb::Hand),
        ("Agent", Verb::Hand),
        ("request_user_input", Verb::Ask),
        ("update_plan", Verb::Plan),
    ],
    plans: &[],
    readers: &["explorer"],
    foreign: &[],
    prompt_var: None,
    sessions: Some(Sessions {
        at: "~/.codex/sessions/YYYY/MM/DD/rollout-<time>-<id>.jsonl (zstd-compressed after 7 days)",
        format: Format::Codex,
        by_id: None,
    }),
    // `model_reasoning_summary` is `auto` unless the person set it: Codex
    // keeps summaries already, so kelve changes nothing.
    summaries: None,
    then: Some("In Codex, trust kelve's hooks in /hooks: Codex runs a hook only once you have."),
    works: Works::Well,
    most: MOST,
    headless: Some(HEADLESS),
};

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Works,
    program: "codex",
    head: &[&["exec"]],
    tail: &[&["{prompt}"]],
    run: &[
        &["--json"],
        &["--sandbox", "workspace-write"],
        &["--skip-git-repo-check"],
        &["--ignore-user-config"],
        &["--disable", "apps"],
        &["-C", "{dir}"],
        &["-m", "{model}"],
    ],
    resume: &[&["exec", "resume"]],
    resume_run: Some(&[
        &["--json"],
        &["--skip-git-repo-check"],
        &["--ignore-user-config"],
        &["--disable", "apps"],
        &["-c", "sandbox_mode=\"workspace-write\""],
        &["-m", "{model}"],
    ]),
    resume_tail: &[&["{id}"], &["{prompt}"]],
    without: &[
        &["--disable", "hooks"],
        &["-c", "mcp_servers.kelve.enabled=false"],
    ],
    with: &[&["--dangerously-bypass-hook-trust"]],
    files: Files::Codex,
    sandbox: Sandboxes {
        mac: Confined::Own,
        linux: Confined::Own,
        windows: Confined::Own,
    },
    ask: Ask::Words,
    sign_in: SignIn {
        probe: &["codex", "login", "status"],
        signed_out: &["not logged in"],
        billing: Billing::Plan,
        how: "Sign in to Codex: run `codex login`.",
    },
    model: ModelAt {
        reported: None,
        default_at: Some(("config.toml", "model")),
    },
    transcript: Transcript {
        reader: Reader::Session(Format::Codex),
        at: None,
        leaves: &[],
    },
    unverified: "Tried by hand on Codex 0.169.0, signed in with ChatGPT: hooks run in `codex exec`, MCP servers per run, and resuming. The person's own hook gives the try's lines by the run's folder; with `--dangerously-bypass-hook-trust` it runs untrusted, as do any others in their hooks.json. Its stream names no model and no cost: the model is read from the session's `turn_context`.",
};
