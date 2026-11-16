//! Devin: its CLI, and Devin Desktop's local agent, which was Windsurf:
//! kelve's MCP server only. docs.devin.ai/cli/extensibility/mcp/
//! configuration, /cli/extensibility/hooks/overview, read 13 November 2026.
//! It runs Claude Code's user hooks by default, so with Claude Code
//! connected it already runs kelve's, as Claude Code's; what it sends them
//! isn't documented, so kelve has no hook of Devin's own.

use super::headless::*;
use super::*;

pub const ADAPTER: Adapter = Adapter {
    name: "devin",
    shown: "Devin",
    aliases: &["devin-desktop", "devin-cli"],
    root: Root {
        home: ".config/devin",
        var: None,
    },
    marks: &[".config/devin"],
    commands: &["devin"],
    hooks: None,
    mcp: Mcp::Json {
        file: "mcp_config.json",
        at: &["mcpServers"],
        entry: Entry::Plain,
    },
    tools: &[],
    plans: &[],
    readers: &[],
    foreign: &[],
    prompt_var: None,
    sessions: None,
    summaries: None,
    then: None,
    works: Works::Asking,
    most: MOST,
    headless: Some(HEADLESS),
};

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Caveats,
    program: "devin",
    head: &[],
    tail: &[],
    run: &[
        &["-p", "{prompt}"],
        &["--permission-mode", "accept-edits"],
        &["--sandbox"],
        &["--respect-workspace-trust", "false"],
        &["--model", "{model}"],
    ],
    resume: &[&["-r", "{id}"]],
    resume_run: None,
    resume_tail: &[],
    without: &[],
    with: &[],
    files: Files::None,
    sandbox: Sandboxes {
        mac: Confined::Own,
        linux: Confined::Own,
        windows: Confined::Wsl,
    },
    ask: Ask::Words,
    sign_in: SignIn {
        probe: &[],
        signed_out: &[],
        billing: Billing::Plan,
        how: "Sign in to Devin: run `devin auth login`.",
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
    unverified: "Not tried: `-p` writes no JSON kelve could read into a flow, its sandbox is a preview, and it runs Claude Code's user hooks too.",
};
