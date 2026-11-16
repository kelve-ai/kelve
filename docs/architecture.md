# How kelve is built

kelve makes your coding agent work the way you do. In a sandbox of small tasks, the person writes how their agent works through each one as a flow ([flows](flows.md)); where their flow differs from Standard Co.'s on the same task, kelve keeps a line, and those lines, with their character, are their agent's persona; kelve's hook gives the lines to their real agent at the moments they apply ([the pipeline](pipeline.md)), whichever coding agent it is ([every coding agent](agents.md)); and the log shows its sessions with each reminder in place. This page says how the open-source app is put together.

## The app

This repo is everything that runs on the person's computer: the `kelve` command, the local service, and the web app inside it. It needs nothing else but the model provider the person gives a key for, which gets only a job's material: made-up tasks and what they wrote about them, and for "instead", one moment of a real session, with secrets stripped. Their persona and the log of their agent's sessions go nowhere else.

## The crates

| Crate | What it holds |
|---|---|
| `crates/core` | Everything pure, with no IO, and nothing that panics on bad input. The flow language: its lexer, parser and lines (`flow/`). Tasks as files in kelve's one open format, checked with their lines, the guide to writing one, and the character's file (`task.rs`, `task/`), and a task's world, where a flow runs (`world.rs`). The sandbox's tree of folders and tasks, importing and exporting them (`tree.rs`), and a zip of task files (`zip.rs`). The sandbox as the app shows it: a task's page, the character's file, what the editor offers at the caret, and a flow beside Standard Co.'s (`sandbox.rs`, `sandbox/`). Making lines from a person's flow and folding them into their persona's (`learn.rs`); the line, its check and its forms (`line.rs`); the moments each line and the character's keys are matched on, and their check (`examples.rs`); the character, its name, its paragraph, its compiled core and phrases, its look and its voice (`character.rs`). Every coding agent, one adapter each (`agents/`): its hook and MCP server in its settings, its events as kelve's moments, where text lands and how it's wrapped, its tools as verbs, its session files. What the hook reads of an event (`hook.rs`), a session's events read as a flow (`session.rs`), and choosing and staging what's said at each moment, the lines and the character (`persona.rs`). kelve's model's providers and requests (`model.rs`) and what it's told for each job, by version, with each answer's shape (`instructions.rs`). Secret stripping (`redact.rs`), fencing material (`fence.rs`), text, times, reports of problems, updating, and the API's shapes (`views.rs`). |
| `crates/store` | The local store: one SQLite file, its schema (`migrations/0001_kelve.sql`), and every query, a module for each thing kept. |
| `crates/engine` | The agent's own file of a session, read loosely, a reader for each form an agent writes: Claude Code's, Codex's, Gemini CLI's, Copilot CLI's, Qwen Code's and Cursor's (`transcript/`). A shape it doesn't know is skipped, never an error, and it runs nothing from what it reads. |
| `crates/server` | The local service: the persona as kelve's hook and MCP server give it, reading and writing the store themselves, and as the app shows it (`persona.rs`); connecting each agent (`hooks.rs`) and the agents connected, with the persona on or off in each (`agents.rs`); kelve's own model on the person's key (`model/`) and its jobs (`jobs.rs`); the content built in (`content.rs`, from `content/` by `build.rs`); the sandbox's tree, kept up to date with kelve's own tasks, and every task in it, kelve's and the person's own (`sandbox.rs`); what waits for a key and the hourly tidy (`pipeline/`); the log's sessions read as flows, and noticing what the hook wrote while a tab is open (`sessions.rs`); reports of problems, newer releases, signing a browser in, the API (`api/`), and the web app (`web.rs`), on one port. |
| `crates/cli` | The `kelve` command: `kelve` (or `kelve open`) and `kelve log`, `serve`, `status`, `stop` and `update`; `setup` and `setup --undo`, to put kelve in and take it out; and for the person's agent, `mcp` (kelve over MCP: its instructions and `ask_kelve`), `moment` (what kelve's hook runs), and `task guide` and `task check`, for writing a task of the person's own; none of which needs kelve's service running. |
| `crates/author` | `kelve-author`, for writing tasks: never shipped ([tasks](tasks.md#kelve-author)). |
| `content/` | kelve's own tasks, as task files in the folders the sandbox starts with, and the character's file, as data, and the golden files both languages test against ([tasks](tasks.md)). |
| `web/` | The web app, in React: the ship and its four rooms, the sandbox with its editor (`src/editor/`), the quarters, where the character's file opens, the log and Outside, and settings, with the art drawn on canvas (`src/art/`). `web/e2e` tests it in a browser. |

## Running kelve

kelve is the `kelve` command, with the web app inside it. Installing it runs `kelve setup`, which finds the coding agents installed, and with the person's yes puts kelve's hook and kelve's MCP server in each one's own settings; in a terminal, it asks to turn on the agent's reasoning summaries where it has a setting for them. It ends by opening kelve. `kelve setup --undo` takes out everything it put in.

`kelve` starts kelve when none answers, in the background, as `kelve serve --background` in a process group of its own, so closing the terminal leaves it running, and opens the person's browser on it with a one-time link that signs it in. kelve runs while a tab is open on it: each tab holds the server's stream of events, and once none has been open for 15 minutes, it stops. A tab left open after that says so, with `kelve` to copy. Its log goes to `kelve.log` in its data folder; `kelve stop` stops it. People open kelve at `KELVE_URL`, else `kelve.localhost` on `KELVE_BIND`'s port. The settings kelve reads from the environment are in [developing.md](developing.md#settings).

The agent starts `kelve mcp` itself: it gives the agent kelve's instructions (what the lines are and whose, when to ask, and that `kelve` and `kelve log` open kelve), and one tool, `ask_kelve`, which answers from the store.

Once a day, while it runs, kelve asks GitHub for its newest release (`server::updates`); Settings, About, says when there's one. `kelve update` puts it in place ([releasing](releasing.md)). A newer kelve brings its hook in the agent's settings up to date as it starts.

## The hook

kelve's hook, `kelve moment --agent <agent> --on <event>` (`cli::moment`), runs on each agent's own events, for twelve agents, beside kelve's MCP server, which five more have alone (`core::agents` declares each one's events as kelve's moments and how each is answered; `core::hook` reads them; `server::hooks` puts both in and takes them out). It opens the store itself (`store::open_for_agent`), whether kelve's app is open or not, stays well under 200 ms, and gives up and says nothing rather than hold the agent up or fail its turn.

At every event it keeps the session log (`store::session_log`): the person's message, each tool call and how it ended, the folder the agent was in and, for a subagent, its id, the agent's last message as its turn ends, and where its own file of the session is. While the persona has active lines or a character, and is on in that agent, the hook gives them at the moments each applies, as [the pipeline](pipeline.md#the-moments) says, and keeps what each agent and subagent was given (`core::persona`, `server::persona`).

The hook writes the store with no server, so while a tab is open, kelve looks about once a second for what it wrote: on one connection of its own, SQLite's `data_version` changes when another connection commits, and when the log has moved on, the page hears so and fetches it again (`sessions::watch`).

## kelve's model

kelve has a model of its own, on the person's key (`server::model`, `core::model`): in Settings they choose Anthropic or OpenAI and a model, and give it an API key, which kelve seals with the install's key before keeping it, never sends back to the browser and never logs. Checking the key asks the provider about the model, which costs nothing.

Its jobs (`core::instructions`, `server::jobs`) are learning lines from a finished run, a line from what the person wrote instead, when each line applies, drawing the agent, and its own flow for a task it hasn't seen. Each is called directly while the person waits, its material fenced and stripped of secrets again before it leaves, its instructions first so the provider caches them, and the provider holds the answer to the job's JSON Schema; kelve checks it again in code, asks once more saying why when it doesn't fit, and keeps nothing that fails twice. Lines are made one learning at a time, so what's learnt next sees what was learnt before. Nothing kelve sends or gets back is logged, only the job, a status and the tokens it took. With no key, the API answers 428 with `needsKey`, the page asks for one right there, and the job waits in `jobs` until one is given; after a failure it's tried again from there.

## The local store

One SQLite file in kelve's data folder, `kelve.db` (`config::STORE`), in WAL mode, migrated as kelve starts (`crates/store/migrations`). A store an older kelve made, from 0.1.x or the v2 branches, is moved aside, untouched, as `kelve.0.1.db` beside it, and a fresh one made (`store::open_current`); `kelve status` says so once, with how to delete it. Keys a person gave an older kelve aren't carried over. It keeps:

| Tables | What |
|---|---|
| `instance`, `secrets` | Settings (kelve's model, the tour, the account, the agents the persona is off in), and the key for kelve's own model, sealed with the install's key. |
| `sign_in_links`, `browser_sessions` | Signing a browser in, as hashes. |
| `jobs` | kelve's model's jobs that couldn't be done while the person waited, those waiting for a key (`for_key`) and those tried again after a failure, and the hourly tidy. |
| `held_for_agent`, `briefs` | What an agent that can't be given text at a moment gets at its next call, and what a subagent was asked, until it starts. Kept a day. |
| `session_events`, `session_transcripts` | The session log, kept a month: each session's events in order as the hook saw them, and where its agent keeps its own file of it. |
| `persona` | The name the person gave it (none until they do), its character as written in its file, and its look, with what they described. |
| `lines`, `given`, `instead` | Its lines (`core::line::Line`), never overwritten; what each session's agent and subagents were given, when, at which moment, in which form and at which tool call; and what the person said instead under a session's line, and the line it made or was found to say the same as. |
| `flows`, `runs` | The person's flow for each task as last typed, and the agent's own for a task it wrote alone; each run that reached its end, and what's still to learn from it. |
| `updates` | The newest release kelve heard of. |

Times are milliseconds since 1970, UTC, so they compare as numbers.

## When something goes wrong

kelve sends no report of a problem anywhere. When it panics, or its page meets an error, it keeps a short report in `problems/` beside its data (`server::problems`), at most 20, the oldest going first. Each is tidied first (`core::problems`): secrets stripped as everywhere, paths on the person's computer taken out, and a backtrace kept as function names only. Settings shows each report exactly as it's kept, with a link that starts an issue on kelve's repository filled in with it, which the person reads again on GitHub before posting, or not; or they forget it.

## Signing a browser in

kelve makes a one-time link that signs a browser in, and opens the person's browser with it; it's never shown in a terminal, and never given to whoever asked. `kelve` asks for a new one each time. The command line shares a secret with kelve, in a file only its owner can read; with it, the command line can ask for a link, never have one. Signing in stops other programs on the computer, and web pages, from reading the persona.

## The tests

`cargo test` runs everything, with stores made in memory or in a temporary folder, and a stand-in for kelve's model that answers each of its jobs in its shape (`crates/server/tests/common/model.rs`), with the same words as the end-to-end tests' (`web/e2e/model-answers.json`). It checks every task and the character's file in `content/` and runs Standard Co.'s flow through every course, reads the lexer's golden files, drives every agent's real events through `kelve moment` (`crates/cli/tests/moment.rs`), and writes the web app's types (`web/src/api/gen`) from `core::views`, `core::sandbox` and `core::model`. `web/e2e` starts kelve beside a stand-in model answering both providers' endpoints (`web/e2e/model.ts`, reached through `KELVE_MODEL_URL`), with a stand-in agent that runs kelve's hook as each agent does (`web/e2e/agent.ts`) and a stand-in browser that keeps each sign-in link kelve opens it with (`KELVE_BROWSER`), and tests it in a browser, as people use it (`web/e2e/tests`, the whole loop in `loop.spec.ts`). `web/e2e/looks` takes a screenshot of every state of every screen (`src/example/states.ts`), drawn from the example, and compares each with the one committed, in Playwright's Linux image; `web/e2e/timing` times move A's frames by themselves.
