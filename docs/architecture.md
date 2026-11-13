# How kelve is built

kelve makes your coding agent work the way you do. kelve 0.2.0 is being built in steps: a sandbox of small tasks where you write how your agent works through each one as a flow, the persona kelve keeps of where your flow differs from Standard's, and the pipeline that gives those lines to your real agent at the moments they apply. This page says how the open-source app is put together today, and where each part of 0.2.0 will live.

## The app

This repo is everything that runs on the person's computer: the `kelve` command, the local service, and the web app. It needs nothing else but the model provider the person gives a key for, which gets only a job's material ([the pipeline](pipeline.md#kelves-models-jobs)): made-up tasks and what they wrote about them, and for "instead" one moment of a real session, with secrets stripped. Their persona and the log of their agent's sessions go nowhere else.

## The crates

| Crate | What it holds |
|---|---|
| `crates/core` | Everything that's pure: the flow language (`flow/`), tasks and their world (`task.rs`, `world.rs`); the line, its parts, its check and its three forms (`line.rs`); the partings between a person's run and Standard's (`learn.rs`); the character and its paragraph, its look and its voice (`character.rs`); choosing and staging lines and the character at a moment (`persona.rs`); every coding agent kelve works with, one adapter each (`agents/`, `docs/agents.md`); what the hook reads and the session log keeps of each event (`hook.rs`); a session's events as kelve reads them (`session.rs`); kelve's model's providers and models, how a key is shown and checked, and the shape of a request and its answer (`model.rs`); what the model is told for each job, by version, and the shape each answer must fit (`instructions.rs`); secret stripping (`redact.rs`), fencing material (`fence.rs`), text (`text.rs`), times (`time.rs`), reports of problems (`problems.rs`), updating (`update.rs`), and the API's shapes (`views.rs`). No IO, and nothing panics on bad input. |
| `crates/store` | The local store: one SQLite file, its schema (`migrations/0001_kelve.sql`), and every query, grouped by what it's about. |
| `crates/engine` | Reading the agent's own transcript of a session, loosely, a reader for each form an agent writes: Claude Code's, Codex's, Gemini CLI's, Copilot CLI's, Qwen Code's and Cursor's (`transcript/`): a shape it doesn't know is skipped, never an error. It runs nothing from what it reads. Nothing calls it yet: the log of step 8 will. |
| `crates/server` | The local service: the persona as kelve's hook and MCP server give it, reading and writing the store themselves, and as the app shows it (`persona.rs`), kelve's hook in each agent's settings (`hooks.rs`) and the agents connected (`agents.rs`), kelve's own model on the person's key (`model/`) and its jobs (`jobs.rs`), the content built into kelve (`content.rs`, from `build.rs`), the work it does in the background and what waits for a key (`pipeline/`), reports of what went wrong (`problems.rs`), newer releases (`updates.rs`), signing a browser in (`auth.rs`), the API (`api/`), and the web app (`web.rs`), on one port. |
| `crates/cli` | The `kelve` command: `open`, `serve`, `status`, `stop` and `update`; `setup`, to connect the person's agent and add kelve's hook, and `setup --undo`, to take everything out; and for the person's agent, `mcp` (kelve over MCP: its instructions and `ask_kelve`) and `moment` (what kelve's hook runs), neither of which needs kelve's service running. |
| `web/` | The web app, in React: settings, and a home that says kelve 0.2.0 is being built. `web/e2e` tests it in a browser. |

Where 0.2.0 puts each new part, as the build goes on:

```
crates/core     agents/ (one adapter per coding agent), session.rs (a session's events read as
                flow lines)
crates/store    instead, first-run state
crates/engine   session files, a reader for each agent's
crates/server   the rest of the web app's API, the hook and MCP endpoints
crates/cli      setup, moment, mcp, serve, open, status, stop, update
```

## Running kelve

kelve is the `kelve` command, with the web app inside it. Installing it runs `kelve setup`, which connects the person's agent (Claude Code, Codex, Cursor or Gemini CLI) to `kelve mcp`, adds kelve's hook to its settings, and, in a terminal, asks to turn on Claude Code's reasoning summaries. `kelve setup --undo` takes out everything it put in. The agent starts `kelve mcp` itself: it gives the agent kelve's instructions (what the lines are and whose, when to ask, and that `kelve` and `kelve log` open kelve), and one tool, `ask_kelve`, which answers from the store.

`kelve open` starts kelve when none answers, in the background, as `kelve serve --background` in a process group of its own, so closing the terminal leaves it running. Its log goes to `kelve.log` in its data folder. `kelve stop` asks it to stop. People open kelve at `KELVE_URL`, else `kelve.localhost` on `KELVE_BIND`'s port. The settings kelve reads from the environment are in [developing.md](developing.md#settings).

Once a day kelve asks GitHub for its newest release (`server::updates`); Settings, About, says when there's one. `kelve update` puts it in place ([releasing](releasing.md)). A newer kelve brings its hook in the agent's settings up to date as it starts.

## The local store

One SQLite file in kelve's data folder, `kelve.db` (`config::STORE`), in WAL mode, migrated as kelve starts (`crates/store/migrations`), with a copy put aside first when there are migrations to run. kelve 0.2.0 starts it afresh: a store an older kelve made, from 0.1.x or the v2 branches, is moved aside, untouched, as `kelve.0.1.db` beside it, and a fresh one made (`store::open_current`); `kelve status` says so once, with how to delete it. Keys a person gave an older kelve aren't carried over. It keeps:

| Tables | What |
|---|---|
| `instance`, `secrets` | Settings, and the key for kelve's own model, sealed with the install's key. |
| `sign_in_links`, `browser_sessions` | Signing a browser in, as hashes. |
| `jobs` | Background work, debounced by key, retried with a growing wait: the hourly tidy, and kelve's model's jobs that couldn't be done while the person waited, those waiting for a key (`for_key`) and those tried again after a failure. |
| `held_for_agent` | What an agent that can't be given text at the moment gets at its next call. Kept a day. |
| `briefs` | What a subagent was asked, from the call that hands it the work until it starts. Kept a day. |
| `session_events`, `session_transcripts` | The session log, kept a month: each session's events in order as the hook saw them (the person's messages, each tool call with its input clipped and secrets stripped, how it ended and the first lines of an error, the agent's last message of a turn, compactions), each with the folder the agent was in and, for a subagent's, its id; and where its agent keeps its own transcript. |
| `persona` | The persona: its name, its character as they wrote it in "Who is Dot?", and its look, with what they described. |
| `lines`, `lines_text`, `given` | Its lines (`core::line::Line`), never overwritten; the words of each for SQLite's text search; and what each session's agent and each of its subagents was given, when, how and at which of its tool calls, the character included. |
| `flows`, `runs` | The person's flow for each task as last typed, and the agent's own for a task it wrote alone; each run that reached its end, and what's still to learn from it. |
| `voices` | What the agent says in each episode, in its voice, for the character as it was then. |
| `updates` | The newest release kelve heard of. |

Times are milliseconds since 1970, UTC, so they compare as numbers.

## kelve's model

kelve has a model of its own, on the person's key (`server::model`, `core::model`): in Settings they choose Anthropic or OpenAI and a model, and give it an API key, which kelve seals with the install's key before keeping it, never sends back to the browser and never logs. Checking the key asks the provider about the model, which costs nothing.

Its jobs (`core::instructions`, `server::jobs`) are learning lines from a finished run, a line from what the person wrote instead, when each line applies, drawing the agent, its voice in an episode, and its own flow for an unseen task ([the pipeline](pipeline.md)). Each is called directly while the person waits, its material fenced and stripped of secrets again before it leaves, its instructions first so the provider caches them, and the provider holds the answer to the job's JSON Schema; kelve checks it again in code, asks once more saying why when it doesn't fit, and keeps nothing that fails twice. Nothing kelve sends or gets back is logged, only the job, a status and the tokens it took. With no key, the API answers 428 with `needsKey`, and the job waits in `jobs` until one is given; after a failure it's tried again from there.

## The hook

kelve's hook, `kelve moment --agent <agent> --on <event>` (`cli::moment`), runs on each agent's own events, for twelve agents, beside kelve's MCP server, which five more have alone (`core::agents` declares each one's events as kelve's moments and how each is answered, `core::hook` reads them; `server::hooks` puts both in and takes them out; `docs/agents.md`). It opens the store itself (`store::open_for_agent`), whether kelve's app is open or not, and gives up and says nothing rather than hold the agent up or fail its turn. At every event, the session log (`core::hook::step`, `store::session_log`): the person's message, each tool call and how it ended, with the folder the agent was in and, for a call in a subagent, its id, the agent's words where its hook gives them, each subagent's start and last message, the agent's last message as its turn ends, and where its transcript is. While the person's persona has active lines or a character, the hook gives them at the moments each applies, as [the pipeline](pipeline.md#the-moments) says, and keeps what each agent and subagent was given (`core::persona`, `server::persona`). `kelve setup` finds the agents installed and connects them with one yes. With the person's yes, Claude Code keeps summaries of its reasoning (`showThinkingSummaries`), which its transcript then holds.

## When something goes wrong

kelve sends no report of a problem anywhere. When it panics, or its page meets an error, it keeps a short report in `problems/` beside its data (`server::problems`), at most 20, the oldest going first. Each is tidied first (`core::problems`): secrets stripped as everywhere, paths on the person's computer taken out, and a backtrace kept as function names only. Settings shows each report exactly as it's kept, with a link that starts an issue on kelve's repository filled in with it, which the person reads again on GitHub before posting, or not; or they forget it.

## Signing a browser in

kelve makes a one-time link that signs a browser in, and opens the person's browser with it; it's never shown in a terminal, and never given to whoever asked. `kelve open` asks for a new one. The command line shares a secret with kelve, in a file only its owner can read; with it, the command line can ask for a link, never have one.

## The tests

`cargo test` runs everything, with stores made in memory or in a temporary folder, and a stand-in for kelve's model that answers each of its jobs in its shape (`crates/server/tests/common/model.rs`), with the same words as the end-to-end tests' (`web/e2e/model-answers.json`). It also writes the web app's types (`web/src/api/gen`) from `core::views` and `core::model`. `web/e2e` starts kelve beside a stand-in model answering both providers' endpoints and each of kelve's jobs (`web/e2e/model.ts`, reached through `KELVE_MODEL_URL`), with a stand-in agent that runs kelve's hook as each agent does (`web/e2e/agent.ts`) and a stand-in browser that keeps each sign-in link kelve opens it with (`KELVE_BROWSER`), and tests it in a browser, as people use it (`web/e2e/tests`). `web/e2e/looks` takes a screenshot of every state of every screen (`src/example/states.ts`), drawn from the example, and compares each with the one committed, in Playwright's Linux image.
