//! Amp: kelve's MCP server only, under its `amp.mcpServers` setting.
//! ampcode.com/docs/markdown/customize/mcp, /cli/settings,
//! /customize/plugins, read 13 November 2026. It has no command hooks, only
//! plugins in TypeScript, and keeps its threads on its own servers.

use super::headless::*;
use super::*;

pub const ADAPTER: Adapter = Adapter {
    name: "amp",
    shown: "Amp",
    aliases: &[],
    root: Root {
        home: ".config/amp",
        var: None,
    },
    marks: &[".config/amp"],
    commands: &["amp"],
    hooks: None,
    mcp: Mcp::Json {
        file: "settings.json",
        at: &["amp.mcpServers"],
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
    program: "amp",
    head: &[],
    tail: &[],
    run: &[
        &["-x", "{prompt}"],
        &["--stream-json"],
        &["--mcp-config", "{mcp}"],
    ],
    resume: &[&["threads", "continue", "{id}"]],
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
        billing: Billing::Key("AMP_API_KEY"),
        how: "Amp runs with no one at it only with an access token from its settings, in AMP_API_KEY.",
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
    unverified: "Not tried: its stream's form isn't documented, so kelve can't read its runs yet, and how it resumes isn't either. It has no sandbox: kelve confines it.",
};
