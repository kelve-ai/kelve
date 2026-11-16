//! Windsurf, as installed before it became Devin Desktop: kelve's MCP
//! server only. docs.devin.ai/desktop/cascade/mcp and /ja/desktop/cascade/
//! hooks, read 13 November 2026. Its Cascade hooks can refuse and watch,
//! but add nothing to what the model reads, so kelve isn't on them. Devin
//! Desktop's own agent is `devin`.

use super::*;

pub const ADAPTER: Adapter = Adapter {
    name: "windsurf",
    shown: "Windsurf",
    aliases: &["cascade"],
    root: Root {
        home: ".codeium/windsurf",
        var: None,
    },
    marks: &[".codeium/windsurf"],
    commands: &["windsurf"],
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
    // No command line of its own to run with no one at it: Try it offers
    // the fallback.
    headless: None,
};
