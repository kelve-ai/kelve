# Every coding agent

kelve works with any coding agent, through what each one offers: its hook events, and MCP. Each agent has one adapter, `crates/core/src/agents/<agent>.rs`, which says as data:

- where the agent keeps its settings, and how kelve's hook and kelve's MCP server go in and come out (`agents/settings.rs`), merged into what's there and never replacing it;
- which of its hook events kelve runs on, and which of kelve's moments each is: a session starting, about to compact, after compacting, the person's message, before and after a tool, a step (the next request to the model), a subagent's start and end, a plan, a question for the person, the agent's words mid-turn, a task marked done, the turn ending;
- at each event, where text kelve gives lands for the model, and how the hook must print it (`Lands`, `Wrap`), best first: what the pipeline can use is declared, never assumed;
- its tools as kelve's verbs (`read`, `search`, `edit`, `run`, `hand`, `ask`, `plan`, `say`);
- where it keeps its sessions, and which reader in `crates/engine/src/transcript/` reads them;
- the setting that has it keep summaries of its reasoning, where it has one kelve can turn on.

Each agent's hook runs one command, `kelve moment --agent <name> --on <event>`, on each event kelve uses. `kelve setup` finds the agents installed (by their folders, or their command on the PATH), asks once, and connects each; `kelve setup --undo` takes everything out. Adding an agent is one module and its fixtures: `crates/core/src/agents/fixtures/<agent>.json` (each event kelve runs on, in the shape the agent's docs give, with made-up content) and, where kelve reads its sessions, `crates/engine/fixtures/`.

## How well kelve works with each

How much of your persona reaches an agent depends on what its hooks let kelve do: at how many of the moments a line is for kelve can put words the agent reads. Each adapter says which way it works (`Works`), and `kelve setup` and settings say so.

| How well | Agents | Why |
|---|---|---|
| Works best | Claude Code | Words at every moment, before a tool among them; and the agent kelve has been tried with most, in real sessions ([proving](proving.md)). |
| Lines at most moments | Codex, Kiro, Qwen Code, Qoder | Words as a session starts, at the person's message, and before and after a tool. Fewer of the rest: no step, or no subagents or plans. |
| Lines at some moments | Cursor, GitHub Copilot, Gemini CLI, Antigravity, Factory Droid, Augment, OpenCode | Before a tool, kelve can only refuse it, not say a line; or the person's message is only seen; or, in OpenCode, everything waits for the next request. |
| Lines only when it asks | Windsurf, Devin, Cline, Zed, Amp | No hook kelve can use: only kelve's MCP tool, `ask_kelve`, when the agent thinks to ask. |

Everything here was read again from each agent's own documentation on **13 November 2026**, and from its source where the docs are silent (said where so). Where the docs are unclear, this page says so.

## What each agent supports

"Text" means the model reads what kelve says there. "Refuse" means only the reason a tool call was refused reaches it. "Watch" means kelve's hook runs there for the session log, and nothing it says reaches the model.

| Agent | Session start | After compacting | The person's message | Before a tool | After a tool | A step | Subagent start / end | Plan, question | Turn end | Words mid-turn | Sessions read | Reasoning summaries |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Claude Code | Text | `SessionStart` (`compact`) | Text | Text (beside the result), refuse | Text | `PostToolBatch` | Text / continue | `ExitPlanMode`, `AskUserQuestion` | Continue, as feedback | no | yes | `showThinkingSummaries`, with a yes |
| Codex | Text (developer message) | `SessionStart` (`compact`) | Text | Text, refuse | Text | no | Text / continue | `request_user_input` | Continue | no | yes | `model_reasoning_summary`, `auto` already |
| Cursor | Text | no (`preCompact` watched) | Watch | Refuse | Text | no | Watch / continue | no | Continue (follow-up message) | `afterAgentResponse`, `afterAgentThought` | yes (words and calls) | no |
| GitHub Copilot (CLI, VS Code, app) | Text | no (`preCompact` watched) | Watch (output dropped) | Refuse | Text, in the result | no | Text / continue | `ask_user` | Continue | no | yes | no |
| Gemini CLI | Text (first turn) | no (`PreCompress` watched) | Text, for that turn | Refuse | Text, in the result | not used | none | `exit_plan_mode`, `ask_user` | Continue (new prompt) | no | yes | kept already |
| Antigravity | Text (steps) | no | Watch (first request) | not used | Watch, held for the next request | `PreInvocation` | none | no | Continue | no | no | not documented |
| Kiro | Text | `PostCompact` | Text | Text, refuse | Text | no | none | no | Continue | no | no | display only |
| Factory Droid | Text | `SessionStart` (compaction) | Text | Refuse | Text | no | — / continue | no | Continue | no | no | display only |
| Qwen Code | Text | `SessionStart` (`compact`) | Text | Text in the result, refuse | Text in the result | `PostToolBatch` (in the result) | Text / continue | `exit_plan_mode`, `ask_user_question` | Continue | no | yes | no setting |
| Qoder | Text | `SessionStart` (`compact`) | Text | Text, refuse | Text | no | Text / continue (stderr) | no | Continue (stderr) | no | no | no setting |
| Augment (Auggie) | Watch | no | Watch | Refuse | Text, in the result | no | none | no | Watch | no | no | display only |
| OpenCode (plugin) | Before the next request | Before the next request | Before the next request | Before the next request | Before the next request | every request | none | `question` | none | no | no | not documented |
| Windsurf, Devin, Cline, Zed, Amp | MCP only | | | | | | | | | | no | |

Every agent above, and any other agent that reads the usual `mcpServers` JSON, gets kelve's MCP server: `{"mcpServers": {"kelve": {"command": "<kelve>", "args": ["mcp"]}}}`. `kelve setup` prints that line for agents it doesn't know.

## Each agent

### Claude Code

Read: [hooks](https://code.claude.com/docs/en/hooks), [MCP](https://code.claude.com/docs/en/mcp), [settings reference](https://code.claude.com/docs/en/settings-reference#showthinkingsummaries), [sessions](https://code.claude.com/docs/en/sessions), [the `.claude` folder](https://code.claude.com/docs/en/claude-directory), [tools](https://code.claude.com/docs/en/tools-reference), [environment variables](https://code.claude.com/docs/en/env-vars).

- **Hook**: `~/.claude/settings.json` (or `$CLAUDE_CONFIG_DIR`), under `hooks`, by event. kelve's entries have no matcher, so they run on every tool, MCP tools included. Events: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `PostToolBatch`, `SubagentStart`, `SubagentStop`, `TaskCompleted`, `PreCompact`, `Stop`. Hooks wait until the folder is trusted in an interactive session.
- **Text**: `hookSpecificOutput.additionalContext`, up to 10,000 characters a field, wrapped in a system reminder: at the start of the conversation (or a subagent's), beside the prompt, beside a tool's result, or at a turn's end as "Stop hook feedback", which keeps it going. `PreCompact`'s plain output becomes instructions for the compaction summary. `TaskCompleted` takes a reason only by exiting 2.
- **Plans and questions** come as `PreToolUse` on `ExitPlanMode` (the plan in `tool_input.plan`) and `AskUserQuestion`.
- **MCP**: `claude mcp add --scope user kelve -- <kelve> mcp`, which writes `~/.claude.json`; kelve runs Claude Code's own command rather than writing a file Claude Code rewrites as it runs. `claude mcp remove kelve --scope user`.
- **Sessions**: `~/.claude/projects/<folder>/<session>.jsonl`, subagents in `<session>/subagents/`. The docs call the form internal and don't give it; the reader follows what Claude Code wrote on this computer.
- **Reasoning summaries**: `showThinkingSummaries`, a boolean, off by default; set with the person's yes.
- **Cursor** runs Claude Code's user hooks by default, and Devin's local agent does too. kelve's Claude Code hook leaves an event Cursor sent (it carries `cursor_version`) to Cursor's own hook. What Devin sends isn't documented.

### Codex

Read: [hooks](https://learn.chatgpt.com/docs/hooks) (developers.openai.com/codex/hooks redirects there), [config reference](https://learn.chatgpt.com/docs/config-file/config-reference), [sample config](https://learn.chatgpt.com/docs/config-file/config-sample), [MCP](https://learn.chatgpt.com/docs/extend/mcp); its [source](https://github.com/openai/codex) for tool names, the trust record, the shell's variables and the rollout files.

- **Hook**: `~/.codex/hooks.json` (or `$CODEX_HOME`), shaped as Claude Code's. On by default. The person must trust each hook in `/hooks`; an edit asks again. It also reads `[hooks]` in `config.toml`; kelve uses only `hooks.json`. Events: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `SubagentStart`, `SubagentStop`, `Stop`. It has no tool failure event (`PostToolUse` runs on a failed command too), no step, no plan event.
- **Text**: `additionalContext`, as a developer message, about 2,500 tokens before it's put in a file. At a turn's or subagent's end, `{"decision": "block", "reason"}` continues it. Hosted tools, web search among them, fire no hooks. Its shell is `Bash` to a hook, its edits `apply_patch`.
- **MCP**: `codex mcp add kelve -- <kelve> mcp`, which writes `[mcp_servers.kelve]` in `config.toml`; `codex mcp remove kelve`.
- **Sessions**: `~/.codex/sessions/YYYY/MM/DD/rollout-<time>-<id>.jsonl`. Not in the docs: from the source. Rollouts older than a week are compressed with zstd, and kelve doesn't read those. In the newer paginated history mode the person's messages are kept as `item_completed` events, which the reader doesn't read yet; the default mode keeps `user_message`, which it does.
- **Reasoning summaries**: `model_reasoning_summary` (`auto`, `concise`, `detailed`, `none`); the reference gives no default, and the sample's is `auto`, so kelve leaves it.

### Cursor

Read: [hooks](https://cursor.com/docs/hooks), [third-party hooks](https://cursor.com/docs/reference/third-party-hooks), [MCP](https://cursor.com/docs/context/mcp), [CLI MCP](https://cursor.com/docs/cli/mcp), [CLI installation](https://cursor.com/docs/cli/installation), [its forum on transcripts](https://forum.cursor.com/t/richer-agent-transcripts-lifecycle-data-for-observability-langfuse-stop-hooks/166592).

- **Hook**: `~/.cursor/hooks.json`, `{"version": 1, "hooks": {<event>: [{"command"}]}}`. Events: `sessionStart`, `beforeSubmitPrompt`, `preToolUse`, `postToolUse`, `postToolUseFailure`, `subagentStart`, `subagentStop`, `afterAgentResponse`, `afterAgentThought`, `preCompact`, `stop`.
- **Text**: `additional_context` at a session's start ("the conversation's initial system context") and after a tool. Nothing with the person's message. Before a tool, only a refusal (`{"permission": "deny", "agent_message"}`). A refusal hook (`preToolUse`, `subagentStart`) must print JSON or the call is blocked, so kelve prints `{}` with nothing to say. At a turn's or subagent's end, `followup_message` is submitted as the next message; five in a row at most.
- **Unclear**: which hooks run in its CLI. Its docs say only `workspaceOpen` does for certain; its staff say `afterAgentResponse` and `afterAgentThought` don't.
- **MCP**: `~/.cursor/mcp.json`, `mcpServers`. Its fields table says `"type": "stdio"` is needed; its examples leave it out, and so does kelve.
- **Sessions**: `~/.cursor/projects/<folder>/agent-transcripts/<id>/<id>.jsonl`, given as `transcript_path`. Not in its docs; as its staff describe them and as seen on this computer: the person's words (inside `<user_query>`), the agent's words and tool calls; no results, reasoning, ids or times.
- `user_email` comes with every event; kelve never keeps it.

### GitHub Copilot

Read: [hooks configuration](https://docs.github.com/en/copilot/reference/hooks-configuration), [adding MCP servers](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-mcp-servers), [config folder](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference), [SDK streaming events](https://docs.github.com/en/copilot/how-tos/copilot-sdk/features/streaming-events), [VS Code's hooks](https://code.visualstudio.com/docs/agent-customization/hooks), [VS Code's MCP](https://code.visualstudio.com/docs/agents/reference/mcp-configuration).

- One adapter for Copilot CLI, VS Code's agent with the Copilot harness, and the Copilot app: they share `~/.copilot` (or `$COPILOT_HOME`). VS Code's older "Local" harness, with its own hook settings, is to be removed by February 2027, and kelve doesn't use it.
- **Hook**: a file of kelve's own, `~/.copilot/hooks/kelve.json`, `{"version": 1, "hooks": {<event>: [{"type": "command", "bash", "powershell", "timeoutSec"}]}}`. Events: `sessionStart`, `userPromptSubmitted`, `preToolUse`, `postToolUse`, `postToolUseFailure`, `subagentStart`, `subagentStop`, `preCompact`, `agentStop`.
- **Text**: `additionalContext` at a session's start and at a subagent's (put before its first message; not for the built-in general-purpose agent); after a tool it's appended to the result, 10 KB at most. What a hook prints at the person's message is dropped. Before a tool, only a refusal. At a turn's or subagent's end, `{"decision": "block", "reason"}` becomes the next prompt; eight in a row at most.
- **Before a tool, any exit but 0 refuses the call**, a missing command included. kelve's command there is `kelve moment … || true` (bash) and `kelve moment …; exit 0` (PowerShell), so it never refuses by failing.
- **MCP**: `~/.copilot/mcp-config.json`, `mcpServers`, `{"type": "local", "command", "args", "tools": ["*"]}` (VS Code's reference shows `"type": "stdio"` in the same file).
- **Sessions**: `~/.copilot/session-state/<session>/events.jsonl`. The file's events are taken to be the SDK's streaming events, which the docs imply but don't say.
- No variable says a shell is Copilot's (an open issue asks for one).

### Gemini CLI

Read: [hooks reference](https://geminicli.com/docs/hooks/reference), [hooks](https://geminicli.com/docs/hooks/), [configuration](https://geminicli.com/docs/reference/configuration), [MCP](https://geminicli.com/docs/tools/mcp-server/), [sessions](https://geminicli.com/docs/cli/session-management/), [shell](https://www.geminicli.com/docs/tools/shell); its [source](https://github.com/google-gemini/gemini-cli) for the session files' form and tool names.

- Its pages say Antigravity CLI replaced it on 18 June 2026 for unpaid and Google One accounts. It's documented still, and kelve keeps its adapter.
- **Hook**: `~/.gemini/settings.json`, under `hooks`, each handler named `kelve`. Events: `SessionStart`, `BeforeAgent`, `BeforeTool`, `AfterTool`, `PreCompress`, `AfterAgent`. Restart it after a change.
- **Text**: `additionalContext`: the first turn of a session, appended to the person's message for that turn, or appended to a tool's result. Before a tool, a refusal (`{"decision": "deny", "reason"}`, as a tool error). At a turn's end, a refusal sends the reason back as a new prompt. No event after compacting, none for subagents. `BeforeModel` could rewrite each request whole; kelve isn't on it. Size limits aren't documented.
- **MCP**: `mcpServers` in `~/.gemini/settings.json`. Its MCP tools are named `mcp_<server>_<tool>`.
- **Sessions**: `~/.gemini/tmp/<project>/chats/session-<time>-<id>.jsonl` (JSONL now; one JSON document before), with thoughts on each of its messages. The docs give where; the form is from its source.

### Antigravity

Read: [hooks](https://antigravity.google/docs/hooks), [MCP](https://antigravity.google/docs/mcp), [CLI installation](https://antigravity.google/docs/cli/install).

- **Hook**: `~/.gemini/config/hooks.json`, hook sets by name; kelve's is `kelve`. Events: `SessionStart`, `PostToolUse`, `PreInvocation`, `Stop`.
- **Text**: steps (`injectSteps`), at a session's start and before each request to its model. Nothing after a tool: what kelve has then is held for the next request. There's no event for the person's message; the first request of a turn carries it (`lastUserInput`).
- **Not used**: `PreToolUse`, whose hook must decide (`allow`, `deny`, `ask` …); what `allow` does to the person's own permission prompts isn't documented.
- **Unclear**: whether `systemMessage` in a step is a string or an object (its page shows both); what happens on bad output or an exit code; whether `SessionStart` runs on resuming; size limits. At a turn's end its hook must decide too: `continue` goes on with the reason, anything else stops, so kelve says `stop` when it has nothing.
- **MCP**: `~/.gemini/config/mcp_config.json`. No command adds one. Its MCP tools are called through `call_mcp_tool` unless set eager.
- **Sessions**: `brain/<conversation>/.system_generated/logs/transcript.jsonl` under its app's folder, in a form not given. Not read.

### Kiro

Read: [hooks](https://kiro.dev/docs/hooks/), [hook types](https://kiro.dev/docs/hooks/types/), [actions](https://kiro.dev/docs/hooks/actions/), [CLI v3 migration](https://kiro.dev/docs/cli/v3/hooks-migration/), [MCP](https://kiro.dev/docs/mcp/configuration/), [CLI commands](https://kiro.dev/docs/reference/cli-commands/), [tools](https://kiro.dev/docs/tools/), [settings](https://kiro.dev/docs/reference/settings/).

- **Hook**: a file of kelve's own, `~/.kiro/hooks/kelve.json`, `{"version": "v1", "hooks": [{"name", "trigger", "action": {"type": "command", "command"}}]}`. Events: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PreCompact`, `PostCompact`, `Stop`.
- **Text**: what the command prints, exiting 0, is added to the agent's context; exiting otherwise, what it printed to standard error goes to the agent, and before a tool the call is refused. What it adds before compacting is cut at 3,000 characters. At a turn's end, `{"decision": "block"}` goes on. The person's message is in `USER_PROMPT`, not the event; `kelve moment` reads it there.
- **Unclear**: each event's fields beyond the session, folder and tool; where text lands exactly. No subagent events.
- **MCP**: `~/.kiro/settings/mcp.json`, `mcpServers`.
- **Sessions**: "stored per directory"; its docs say not to rely on where. Not read.

### Factory Droid

Read: [hooks reference](https://docs.factory.com/reference/hooks-reference), [MCP](https://docs.factory.com/cli/configuration/mcp), [settings](https://docs.factory.com/cli/configuration/settings).

- **Hook**: `~/.factory/hooks.json`, keyed by event at its top. Events: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `SubagentStop`, `PreCompact`, `Stop`. It snapshots hooks as it starts; changes show in `/hooks`.
- **Text**: `additionalContext` at a session's start (and after compacting, which its `source` says, in values the docs don't list), with the person's message, and after a tool. Before a tool, a refusal. At a turn's or subagent's end, `{"decision": "block", "reason"}`. No subagent start event.
- **MCP**: `~/.factory/mcp.json`, `{"type": "stdio", "command", "args"}`.
- **Sessions**: no published form. Not read.

### Qwen Code

Read: [hooks](https://qwenlm.github.io/qwen-code-docs/en/users/features/hooks/), [MCP](https://qwenlm.github.io/qwen-code-docs/en/users/features/mcp/), [settings](https://qwenlm.github.io/qwen-code-docs/en/users/configuration/settings/), [shell](https://qwenlm.github.io/qwen-code-docs/en/developers/tools/shell/); its [source](https://github.com/QwenLM/qwen-code) for tool names and the session files.

- **Hook**: `~/.qwen/settings.json` (or `$QWEN_HOME`), shaped as Claude Code's; each answer must name its event. Read as a session starts. Events: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `PostToolBatch`, `SubagentStart`, `SubagentStop`, `Stop`.
- **Text**: at a session's start, with the person's message (a part of its own), and appended to a tool's result before or after it and after a batch. Refusals before a tool; `{"decision": "block"}` at a turn's or subagent's end, eight in a row at most.
- **MCP**: `mcpServers` in `~/.qwen/settings.json`.
- **Sessions**: `~/.qwen/projects/<folder>/chats/<session>.jsonl`, chat records with messages in Gemini's form. **Unclear**: how a compaction is marked; the reader takes a `system` record whose subtype speaks of compression.

### Qoder

Read: [hooks](https://docs.qoder.com/cli/hooks), [hooks reference](https://docs.qoder.com/cli/hooks-reference), [its editor's hooks](https://docs.qoder.com/extensions/hooks), [MCP servers](https://docs.qoder.com/cli/mcp-servers), [sessions](https://docs.qoder.com/cli/sessions), [settings](https://docs.qoder.com/cli/settings-reference).

- **Hook**: `~/.qoder/settings.json` (or `$QODER_CONFIG_DIR`), shaped as Claude Code's, read by its CLI and its editor (which reads hooks only as it starts). Events: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `SubagentStart`, `SubagentStop`, `Stop`.
- **Text**: `additionalContext`; where it lands, and how much it may be, isn't documented. At a turn's end only what's printed to standard error, exiting 2, reaches the agent.
- **Unclear**: its command (`qodercli` in its install docs, `qoder` in newer pages); whether user-scope MCP goes in `~/.qoder/settings.json` or `~/.qoder.json` (pages disagree; kelve uses the first).
- **Sessions**: `~/.qoder/projects/<folder>/<session>.jsonl`, in no published form. Not read.

### Augment

Read: [hooks](https://docs.augmentcode.com/cli/hooks), [integrations](https://docs.augmentcode.com/cli/integrations), [config](https://docs.augmentcode.com/cli/config), [reference](https://docs.augmentcode.com/cli/reference).

- **Hook**: `~/.augment/settings.json`, under `hooks`. It now runs commands inline; an older kelve's script, `~/.augment/hooks/kelve-moment.sh`, is taken out. Events: `SessionStart`, `PromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`.
- **Text**: only after a tool, appended to its result. Before a tool, a refusal. Its session start, the person's message and a turn's end run in the background, and what a hook prints there goes nowhere, so kelve only watches them. No compaction or subagent events.
- **MCP**: `mcpServers` in `~/.augment/settings.json`.
- **Sessions**: where isn't documented. Not read.

### OpenCode

Read: [plugins](https://opencode.ai/docs/plugins/), [building plugins](https://opencode.ai/docs/build/plugins/), [server plugins](https://opencode.ai/docs/build/plugins/server/), [MCP servers](https://opencode.ai/docs/mcp-servers/), [config](https://opencode.ai/docs/config/), [tools](https://opencode.ai/docs/tools/), [troubleshooting](https://opencode.ai/docs/troubleshooting/).

- Built for OpenCode 2; plugins written for 1 don't run in 2.
- **Hook**: OpenCode has no command hooks. kelve's hook is a plugin of kelve's own, `~/.config/opencode/plugins/kelve.ts` (`agents/opencode.rs`, `PLUGIN`), which runs `kelve moment --agent opencode --on <its name>` at the person's message (`prompt`), before and after each tool (`execute.before`, `execute.after`), before each request to the model (`context`), on compacting (`compaction`), and the first time it sees a session (`start`). What kelve says at any of them is given as system text before the next request (`context`), which runs before every one.
- **Unclear**: the tool hooks' events don't document a session id, so the plugin takes the session whose request came last; the plugin's package name (`@opencode/plugin`, as the guide writes it; one page writes `@opencode-ai/plugin/v2`); whether starting a process is allowed (it's not documented either way; the plugin uses Node's `child_process`).
- **MCP**: `mcp.servers.kelve` in `~/.config/opencode/opencode.json`, `{"type": "local", "command": ["<kelve>", "mcp"]}`. A settings file with comments (`opencode.jsonc`) kelve leaves alone and says what to add.
- **Sessions**: a SQLite store of its own (`~/.local/share/opencode/opencode.db`) in no published form. Not read: the plugin sees each prompt and tool call for the log.

### MCP only: Windsurf, Devin, Cline, Zed, Amp

Read: [Devin Desktop FAQ](https://docs.devin.ai/desktop/devin-desktop-faq.md), [Cascade MCP](https://docs.devin.ai/desktop/cascade/mcp.md), [Cascade hooks](https://docs.devin.ai/ja/desktop/cascade/hooks.md), [Devin CLI MCP](https://docs.devin.ai/cli/extensibility/mcp/configuration.md), [Devin CLI hooks](https://docs.devin.ai/cli/extensibility/hooks/overview.md), [Cline config](https://docs.cline.bot/getting-started/config.md), [Cline MCP](https://docs.cline.bot/mcp/mcp-overview.md), [Cline plugins](https://docs.cline.bot/sdk/plugins.md), [Zed MCP](https://zed.dev/docs/ai/mcp.md), [Amp MCP](https://ampcode.com/docs/markdown/customize/mcp), [Amp settings](https://ampcode.com/docs/markdown/cli/settings), [Amp plugins](https://ampcode.com/docs/markdown/customize/plugins).

| Agent | Where kelve's MCP server goes | Why no hook |
|---|---|---|
| Windsurf (as installed before it became Devin Desktop) | `~/.codeium/windsurf/mcp_config.json`, `mcpServers` | Its Cascade hooks can refuse and watch, but add nothing the model reads |
| Devin (CLI, and Devin Desktop's local agent) | `~/.config/devin/mcp_config.json`, `mcpServers` | It runs Claude Code's user hooks by default, so with Claude Code connected it runs kelve's as Claude Code's; what it sends them isn't documented |
| Cline | `~/.cline/data/settings/cline_mcp_settings.json` (its CLI); its editor extension's only through its own screen | Its hooks are now JavaScript plugins |
| Zed | `context_servers` in `~/.config/zed/settings.json` | None. Its settings often hold comments kelve can't keep: then kelve leaves them and says what to add. Windows keeps them in `%APPDATA%\Zed`, which kelve doesn't look in |
| Amp | `amp.mcpServers` in `~/.config/amp/settings.json` | Plugins in TypeScript only; its threads are kept on its servers |

The Windsurf docs disagree about where its MCP file is now (`~/.codeium/mcp_config.json` in one page, `~/.config/devin/` for Devin Desktop in another); kelve writes Windsurf's older place and Devin's newer one, each only where that agent is found.

## Running each agent for Try it

Try it and Compare with standard run the person's own agent twice on a made-up situation, once without kelve and once with it (`docs/pipeline.md`, "Try it"). How each agent is run is in its adapter's `HEADLESS` block (`crates/core/src/agents/headless.rs`): its command and flags, how a session goes on with the made-up person's answer, which sandbox it runs in on each system, how kelve is kept out of one run and put in the other, how kelve tells it's signed in without spending anything, where it says which model ran, which reader reads its run, and what it leaves behind. From "Real agent runs for Try it" (research, 16 November 2026), and Claude Code, Codex and Cursor run by hand that day.

| Agent | Try it | Sandbox (macOS, Linux, Windows) | kelve kept out of one run, put in the other | Read from |
|---|---|---|---|---|
| Claude Code | works, tried | its own, its own, WSL2 | `--setting-sources project` and `--strict-mcp-config` in both; the run with kelve has kelve's hook in `--settings` and its MCP server in `--mcp-config` | its session file |
| Codex | works, tried | its own on all three | `--ignore-user-config --disable apps` in both; without kelve `--disable hooks` and kelve's MCP server off; with it the person's own hook, by the run's folder, and kelve's MCP server by `-c` | its rollout's items |
| Cursor | caveats, tried | its own, its own, WSL2 | a home of the run's own (`HOME`), holding the run's hooks and MCP servers, none without kelve, and a link to the login keychain | kelve's log of the run, and its transcript |
| GitHub Copilot | caveats | its own on all three | `--disable-mcp-server kelve`; its hook by the run's folder | its session state |
| Gemini CLI, Qwen Code | caveats | kelve's, kelve's, none | by the run's folder | their session files |
| Antigravity, Kiro, Droid, Augment, OpenCode, Devin, Cline, Amp | caveats | own or kelve's; WSL2 or none on Windows | by the run's folder | not yet: their model, in kelve's own agent instead |
| Zed; Windsurf without Devin's command line | fallback | | | their model, in kelve's own agent |

- **Every run** starts with a clean environment (`HOME`, `USER`, `LOGNAME`, `SHELL`, `LANG`, `TERM`, its own `TMPDIR`, and the person's login shell's `PATH`), never kelve's own: started from inside a Claude Code session, a child would otherwise take its dozens of `CLAUDE_*` variables and its tools.
- **kelve's sandbox**, for an agent with none of its own: the whole process under Seatbelt on macOS (`sandbox-exec`) or bubblewrap on Linux, reading anywhere but the usual credentials, writing only its copy, its temporary folder and its own folder (`core::tries::seatbelt`, `bubblewrap`).
- **By the run's folder**: every hook event carries its folder, so kelve's hook says nothing in a run's `without` folder and gives the try's lines in its `with` folder, kept apart from the person's log. Where a run brings its own hook (Claude Code, Cursor), the one the person installed says nothing in either. kelve's MCP server offers nothing in a `without` folder.
- **Cursor** reads its hooks file by cutting each line at `//`, so kelve never writes `//` or `/*` there, and checks the file reads as Cursor reads it before a run. `agent -p` fires no `stop` and no `beforeSubmitPrompt`: lines for saying it's done don't reach a headless Cursor run.
- **Codex 0.169** runs its tools through one JavaScript `exec` tool; its rollout's `item_completed` items say what each was, by the ids its hooks give. kelve reads those (and older rollouts as before). Its stream names no model: kelve reads it from the rollout's `turn_context`. It reports tokens, not money.
- **Cleanup**: the copies and what kelve wrote beside them; Claude Code's session file, `projects/<folder>` and `session-env/<id>`; a session file kelve found in the agent's own folder; and any process the agent left for the run's folder (Cursor's `worker-server`). Codex keeps its runs in its own databases too, which kelve leaves alone.

## Against the steering note

What today's docs say that differs from `seeing-and-steering.md`'s tables (§3, §6):

- **Gemini CLI** is replaced by Antigravity CLI for some accounts, and its `SessionStart` has no `compact` source, as the note had it.
- **Codex** has no tool failure event (`PostToolUse` runs on a failed command); a `PostToolUse` block replaces the tool's result rather than adding to it. Its hooks also read `[hooks]` in `config.toml`. Its rollouts are compressed after a week.
- **Copilot**'s hook files are shared with VS Code and the Copilot app (one install, three hosts), and its `preToolUse` refuses the call when a hook fails, so kelve's command there always exits 0. It reads Claude Code's hooks only from a project, not the user's.
- **Cursor** runs Claude Code's user hooks by default (a third-party import that's on), so kelve's Claude Code hook would run twice in Cursor; kelve's leaves Cursor's events (they carry `cursor_version`) to Cursor's own, so a person with kelve in both is told each line once. Refusal hooks block on output that isn't JSON. It is unclear which hooks run in its CLI.
- **Devin** (Windsurf's successor) runs Claude Code's user hooks too.
- **Augment** now runs commands inline, so kelve's script is gone; and its session start, prompt and turn end run in the background with output going nowhere, which the note didn't say.
- **Kiro** CLI 3 moved hooks into files of their own (`~/.kiro/hooks/*.json`), with `PreCompact` and `PostCompact` (3.1).
- **OpenCode** 2 changed its plugin interface: the `context` hook before every request is what kelve uses; version 1's hook names don't run.
- **Antigravity**'s `PreToolUse` and `Stop` hooks must decide; kelve isn't on `PreToolUse`.
- **Qwen Code** and **Qoder** have grown Claude Code's events: Qwen `PostToolBatch`, `SubagentStart` and `SubagentStop`; Qoder `SubagentStart` and `SubagentStop`. Qwen puts text before or after a tool in the tool's result.
- **Claude Code** now has 33 events; kelve adds `PostToolBatch`, `SubagentStart`, `SubagentStop`, `TaskCompleted` and `PreCompact` to what it ran on, and runs before every tool, plans and questions included. `MessageDisplay` (its words as they stream) isn't used: it fires a line at a time, and only changes what's shown.
