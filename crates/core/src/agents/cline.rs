//! Cline: kelve's MCP server only, in its CLI's settings, which its
//! docs give (docs.cline.bot/getting-started/config, /mcp/mcp-overview,
//! read 13 November 2026); its editor extension's are reached only through
//! its own screen. Its hooks are now plugins in JavaScript.

use super::headless::*;
use super::*;

pub const ADAPTER: Adapter = Adapter {
    name: "cline",
    shown: "Cline",
    aliases: &[],
    root: Root {
        home: ".cline",
        var: None,
    },
    marks: &[".cline"],
    commands: &["cline"],
    hooks: None,
    mcp: Mcp::Json {
        file: "data/settings/cline_mcp_settings.json",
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
    then: Some(
        "In Cline in your editor, add kelve under Configure MCP Servers: it keeps its own settings there.",
    ),
    works: Works::Asking,
    most: MOST,
    headless: Some(HEADLESS),
};

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Caveats,
    program: "cline",
    head: &[],
    tail: &[],
    run: &[&["-y"], &["--json"], &["{prompt}"]],
    resume: &[&["--resume", "{id}"]],
    resume_run: None,
    resume_tail: &[],
    without: &[],
    with: &[],
    files: Files::None,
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
        how: "Sign in to Cline, or give it a provider's key: run `cline`.",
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
    unverified: "Not tried: how it resumes, and how to keep kelve's MCP server out of one run, aren't documented, and kelve can't read its runs yet. It has no sandbox: kelve confines it.",
};
