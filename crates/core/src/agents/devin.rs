//! Devin: its CLI, and Devin Desktop's local agent, which was Windsurf:
//! kelve's MCP server only. docs.devin.ai/cli/extensibility/mcp/
//! configuration, /cli/extensibility/hooks/overview, read 13 November 2026.
//! It runs Claude Code's user hooks by default, so with Claude Code
//! connected it already runs kelve's, as Claude Code's; what it sends them
//! isn't documented, so kelve has no hook of Devin's own.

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
};
