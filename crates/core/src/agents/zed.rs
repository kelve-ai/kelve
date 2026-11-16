//! Zed's agent: kelve's MCP server only, as a context server.
//! zed.dev/docs/ai/mcp, read 13 November 2026. It has no hooks. Its
//! settings often hold comments, which kelve can't keep, so it leaves such
//! a file as it is and says what to add. On Windows its settings are in
//! `%APPDATA%\Zed`, which kelve doesn't look in.

use super::*;

pub const ADAPTER: Adapter = Adapter {
    name: "zed",
    shown: "Zed",
    aliases: &[],
    root: Root {
        home: ".config/zed",
        var: None,
    },
    marks: &[".config/zed"],
    commands: &["zed"],
    hooks: None,
    mcp: Mcp::Json {
        file: "settings.json",
        at: &["context_servers"],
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
    // No command line of its own to run with no one at it: Try it offers
    // the fallback.
    headless: None,
};
