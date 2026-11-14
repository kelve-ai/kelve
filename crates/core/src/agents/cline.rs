//! Cline: kelve's MCP server only, in its CLI's settings, which its
//! docs give (docs.cline.bot/getting-started/config, /mcp/mcp-overview,
//! read 13 November 2026); its editor extension's are reached only through
//! its own screen. Its hooks are now plugins in JavaScript.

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
};
