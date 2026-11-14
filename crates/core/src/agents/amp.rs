//! Amp: kelve's MCP server only, under its `amp.mcpServers` setting.
//! ampcode.com/docs/markdown/customize/mcp, /cli/settings,
//! /customize/plugins, read 13 November 2026. It has no command hooks, only
//! plugins in TypeScript, and keeps its threads on its own servers.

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
};
