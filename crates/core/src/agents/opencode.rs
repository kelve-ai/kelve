//! OpenCode, version 2. opencode.ai/docs/plugins, /docs/build/plugins,
//! /docs/build/plugins/server, /docs/mcp-servers, read 13 November 2026.
//! It has no command hooks: kelve's hook is a plugin of kelve's own, in
//! `~/.config/opencode/plugins/`, which runs `kelve moment` at each hook
//! and gives what kelve says as system text before the next request to the
//! model (its `context` hook, which runs before every one). The events are
//! the plugin's names for its hooks. Its sessions are in a SQLite store of
//! its own whose form isn't published, so kelve reads none: what the plugin
//! sees is the log.

use super::headless::*;
use super::*;

const NEXT: Way = Way {
    lands: Lands::NextRequest,
    wrap: Wrap::Plain,
};

pub const ADAPTER: Adapter = Adapter {
    name: "opencode",
    shown: "OpenCode",
    aliases: &["open-code"],
    root: Root {
        home: ".config/opencode",
        var: None,
    },
    marks: &[".config/opencode", ".local/share/opencode"],
    commands: &["opencode"],
    hooks: Some(Hooks {
        file: "plugins/kelve.ts",
        layout: Layout::Plugin,
        events: &[
            Hook {
                on: "start",
                moments: &[Moment::Start],
                ways: &[NEXT],
                quiet: None,
            },
            Hook {
                on: "prompt",
                moments: &[Moment::Prompt],
                ways: &[NEXT],
                quiet: None,
            },
            Hook {
                on: "execute.before",
                moments: &[Moment::BeforeTool, Moment::Question],
                ways: &[NEXT],
                quiet: None,
            },
            Hook {
                on: "execute.after",
                moments: &[Moment::AfterTool],
                ways: &[NEXT],
                quiet: None,
            },
            Hook {
                on: "context",
                moments: &[Moment::Batch],
                ways: &[NEXT],
                quiet: None,
            },
            Hook {
                on: "compaction",
                moments: &[Moment::Compacted],
                ways: &[NEXT],
                quiet: None,
            },
        ],
    }),
    mcp: Mcp::Json {
        file: "opencode.json",
        at: &["mcp", "servers"],
        entry: Entry::OpenCode,
    },
    tools: &[
        ("read", Verb::Read),
        ("webfetch", Verb::Read),
        ("glob", Verb::Search),
        ("grep", Verb::Search),
        ("list", Verb::Search),
        ("lsp", Verb::Search),
        ("websearch", Verb::Search),
        ("edit", Verb::Edit),
        ("write", Verb::Edit),
        ("patch", Verb::Edit),
        ("apply_patch", Verb::Edit),
        ("shell", Verb::Run),
        ("bash", Verb::Run),
        ("subagent", Verb::Hand),
        ("task", Verb::Hand),
        ("question", Verb::Ask),
        ("todowrite", Verb::Plan),
    ],
    plans: &[],
    readers: &[],
    foreign: &[],
    prompt_var: None,
    sessions: None,
    summaries: None,
    then: Some("Restart OpenCode, so it loads kelve's plugin."),
    works: Works::Partly,
    most: MOST,
    headless: Some(HEADLESS),
};

/// kelve's plugin: it runs `kelve moment` at each hook, with what the hook
/// was given as JSON, and gives what kelve says, for each session, before
/// the next request to the model.
pub const PLUGIN: &str = r#"// kelve's plugin for OpenCode, put here by `kelve setup`; `kelve setup --undo` takes it out.
import { Plugin } from "@opencode/plugin"
import { spawn } from "node:child_process"

const moment = (on: string, event: object): Promise<string> =>
  new Promise((done) => {
    const kelve = spawn("kelve", ["moment", "--agent", "opencode", "--on", on], {
      stdio: ["pipe", "pipe", "ignore"],
    })
    let said = ""
    kelve.stdout.on("data", (d) => (said += d))
    kelve.on("close", () => done(said.trim()))
    kelve.on("error", () => done(""))
    kelve.stdin.end(JSON.stringify(event))
  })

export default Plugin.define({
  id: "kelve",
  async setup(ctx) {
    const cwd = ctx.location.directory
    const waiting = new Map<string, string[]>()
    const seen = new Set<string>()
    let session = ""
    const tell = async (on: string, event: object) => {
      const said = await moment(on, { session_id: session, cwd, ...event })
      if (said) waiting.set(session, [...(waiting.get(session) ?? []), said])
    }
    ctx.session.hook("prompt", async (e) => {
      session = e.sessionID
      await tell("prompt", { prompt: e.prompt.text })
    })
    ctx.session.hook("context", async (e) => {
      session = e.sessionID
      if (!seen.has(session)) {
        seen.add(session)
        await tell("start", {})
      }
      await tell("context", {})
      for (const text of waiting.get(session) ?? []) e.system.push({ type: "text", text })
      waiting.delete(session)
    })
    ctx.session.hook("compaction", async () => {
      await tell("compaction", {})
    })
    ctx.tool.hook("execute.before", async (e) => {
      await tell("execute.before", { tool_name: e.tool, tool_input: e.input })
    })
    ctx.tool.hook("execute.after", async (e) => {
      await tell("execute.after", {
        tool_name: e.tool,
        tool_input: e.input,
        tool_response: e.status === "completed" ? e.result : null,
        error: e.status === "completed" ? null : (e.error?.message ?? e.status),
      })
    })
  },
})
"#;

/// How kelve runs it with no one at it, for Try it (`headless`).
const HEADLESS: Headless = Headless {
    verdict: Verdict::Caveats,
    program: "opencode",
    head: &[&["run"]],
    tail: &[],
    run: &[
        &["--format", "json"],
        &["--model", "{model}"],
        &["{prompt}"],
    ],
    resume: &[&["run", "--session", "{id}"]],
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
        how: "Sign in to a provider in OpenCode: run `opencode auth login`.",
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
    unverified: "Not tried: its `run` flags are from secondary sources, its shared background server may run tools outside kelve's sandbox, and kelve can't read its runs yet.",
};
