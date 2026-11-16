# Working on kelve with agents

kelve makes the person's coding agent work the way they do. In a sandbox of small tasks, they write how their agent works through each one as a flow; kelve keeps the choices in it that are theirs as lines, and those lines, with its name and character, which they give it in the quarters, are their agent's persona; kelve's hook gives the lines to their real agent, whichever coding agent it is, at the moments they apply; and the log shows its sessions with each reminder in place. This repo is the open-source app that runs on the person's computer. This repo is built with agents. This file is for those agents, and for the people directing them.

## How to work here

1. Read before you write. Find the code your change touches, the tests around it, and the docs in `docs/`. Match what's there: its names, its layout, its comments.
2. Make the smallest change that does the whole job. No drive-by refactors, no speculative abstractions, no new dependencies unless the change can't be made well without one (say why in the commit).
3. Decide nothing the person hasn't. If the task leaves a real choice open, ask, or say what you chose and why in one line.
4. Test what you change, then run every check CI runs (below). Report what you ran and what it said. If something couldn't run, say why. To try a change as people use kelve, use it in the sandbox (`bun dev/kelve.ts up`, docs/developing.md): write and run a task's flow, and be its agent yourself, sending its hook your events, then look at what it gives back and what the app shows.
5. Show the person your work in their own kelve when you've finished it, committed or not, without being asked: run `kelve log`, once. It opens the session you worked in, in their log, with each reminder their kelve gave you in its place, and starts kelve if it isn't running. Show it again only when the work has changed since. Never start or open kelve another way as well (`kelve serve`, a link of your own).
6. Commit as the person you're working for (below), only when they ask.

## Checks

Run these from the repo root before you say you're done:

```bash
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all --all-features
cd web && bun install && bun run typecheck && bun run build
cargo build -p kelve
bun test ./dev/eval/test                          # the tools that prove the loop, on stand-ins (docs/proving.md)
cd web && bun run e2e                             # kelve in a browser, as people use it, the whole loop among it
cd web && bun run looks                           # how every screen looks, in Playwright's Linux image (Docker)
cd web && bun run timing                          # move A's frames, timed by themselves, after a change to a move
```

- Warnings fail CI. Fix them; don't `allow` them unless the code is right and the lint is wrong, with a comment saying why.
- kelve keeps its local state in SQLite. Tests make their own store, in memory or in a temporary folder, so they always run and never touch anyone's kelve.
- `cargo test` also writes the web app's TypeScript types to `web/src/api/gen` from the Rust types in `crates/core`. Commit those files with the Rust change. Never edit them by hand; CI fails if they're out of date. A new API type also needs a line in `web/src/api/types.ts`.
- The end-to-end tests (`web/e2e`) start their own kelve, with a fresh store in a temporary folder, beside a stand-in for kelve's own model, both providers', answering each of its jobs in its shape (`web/e2e/model.ts`, with the words in `web/e2e/model-answers.json`, which the server's tests' stand-in uses too); no test ever calls a real model provider; the person's agent is a stand-in too (`web/e2e/agent.ts`), running kelve's hook as each agent does, and so is their browser, which keeps each sign-in link kelve opens it with (`KELVE_BROWSER`). When one fails, `web/e2e/.server.log` has kelve's log, and `web/test-results` the browser's trace.
- `bun run looks` compares a screenshot of every state in the states gallery (`web/src/example/states.ts`) with the one committed. After a change meant to show, run it with `--update-snapshots`, look at each image that changed, and commit them with the change.
- After adding, removing or updating a dependency, Rust's or the web app's, run `bun run notices` in `web/`, and commit `THIRD_PARTY_NOTICES.md` with the change.

## Commits

Commit as the person directing the work: their name and email, the way their git config has it. Don't add `Co-Authored-By` trailers for agents, or "Generated with" lines, to commits or pull requests. The person is responsible for every line they commit.

Write commit messages like the ones already here: an area, a colon, and what changed in plain words (`research, docs: what to build kelve with, area by area, and what Nathan decided`). The body says why, when that isn't obvious.

Never push, open pull requests, or touch anything outside this repo unless the person asks.

## The code

```
crates/core     Everything pure: the flow language (flow/); Try it, as far as it's pure (tries.rs), and
                whether the agent did what a line said (followed.rs); tasks as files in kelve's one open
                format, checked with their lines, the guide to writing one, and the character's
                file (task.rs, task/), and a task's world, where a flow runs (world.rs); the
                sandbox's tree of folders and tasks, importing and exporting them (tree.rs), and a
                zip of task files (zip.rs); the sandbox as the app shows it: a task's page, the character's file, what the editor
                offers at the caret, a flow beside Standard Co.'s (sandbox.rs, sandbox/); making lines
                from a flow and folding them into the persona's (learn.rs); the line, its check,
                its three forms and its group in the quarters (line.rs); the moments each line is matched on by meaning,
                and their check (examples.rs); the character, its name, its look and its voice
                (character.rs); every coding agent, one adapter each (agents/): its hook and
                MCP server in its settings, its events as kelve's moments, where text lands and
                how it's wrapped, its tools as verbs, its session files; what the hook reads of an
                event (hook.rs); kelve's vocabulary of moments a line is given at, the session's
                state they're read from, each event as its moments, and where each step of a flow
                or line of a session falls (moments.rs, moments/); a shell
                command read as its intents, through one table (command.rs); the one model built
                in, potion-base-8M, its files in model/ (embed.rs), and matching the words of a
                moment to lines and the character's keys by meaning with it (matching.rs); a session's events
                read as a flow (session.rs); choosing and
                staging what's said at each moment (persona.rs); kelve's model's providers and
                requests (model.rs), and what it's told for each job, by version, with each
                answer's shape (instructions.rs); secret stripping, fencing material, text, times,
                reports of problems, updating, and the API's shapes (views.rs). No IO.
crates/store    The local store: SQLite, its one schema (migrations/0001_kelve.sql), and every
                query: the persona and what each agent and subagent of a session was given
                (persona.rs), its lines and what was said instead (lines.rs), the session log
                (session_log.rs), what the hook keeps from one moment to the next (moments.rs),
                each try and its runs' sessions (tries.rs), whether a line was followed (followed.rs),
                the examples and floors matching by meaning reads (examples.rs),
                the sandbox's tree and the person's own tasks (sandbox.rs), flows and what
                they taught (flows.rs), and what waits for a key (jobs.rs). A store an
                older kelve made is moved aside as kelve.0.1.db.
crates/engine   The agent's own file of a session, read loosely, a reader for each form an agent
                writes (transcript/); the scripts a project names in its package.json and
                Makefile, read and never run (scripts.rs).
crates/server   The local service: the persona as the hook and MCP server give it, reading and
                writing the store themselves, and as the app shows it (persona.rs); each event as
                kelve's moments, from the session log (moments.rs); matching by meaning, with
                the bank of ordinary moments (matching.rs); connecting each
                agent (hooks.rs) and the agents connected, with the persona on or off in each
                (agents.rs); Try it, running the person's agent twice (tries.rs), and whether it
                followed each line (followed.rs); kelve's own model on the person's key (model/) and its jobs
                (jobs.rs); the content built in (content.rs); the sandbox's tree, kept up to
                date with kelve's own tasks, and every task in it (sandbox.rs); what waits for a
                key (pipeline/);
                the log's sessions read as flows, and noticing what the hook wrote while a tab is
                open (sessions.rs); reports of problems, newer releases, signing a browser in,
                the API (api/), and the web app, on one port.
crates/cli      The `kelve` command: kelve (and kelve open) and kelve log, serve, status, stop,
                update; setup and setup --undo, to put kelve in and take it out; and for the
                person's agent, mcp (kelve over MCP: its instructions and ask_kelve), moment
                (what the hook runs), and task guide and task check (writing a task of the
                person's own). None needs kelve's service running.
crates/author   kelve-author, for writing tasks with agents. Never shipped.
content/        kelve's own tasks, as task files in the folders the sandbox starts with, in
                sandbox.json's order; the character's file and the bank of ordinary moments, as
                data (docs/tasks.md); and the golden files the Rust and TypeScript lexers both
                read.
web/            The ship and its four rooms: the sandbox and its editor (src/editor/,
                src/screens/sandbox/), the quarters, where the character's file opens, the log
                and Outside (src/screens/), and settings; the art, on canvas (src/art/).
                web/e2e tests it in a browser.
dev/            One command for developing kelve (bun dev/kelve.ts), and the example project its
                sandbox uses; dev/eval/, the tools that prove the loop works (docs/proving.md).
                Never shipped.
docs/           How kelve is built, developed and released; flows, tasks, the pipeline, every
                coding agent, and proving it works.
```

Rules that keep it sound:

- `core` never does IO and never panics on bad input.
- Every route that reads or changes anything checks who's asking first: `Me`, the person signed in on this browser, or `Agent`, the command line's secret. The command line can say it changed kelve's hook, learn whether a newer kelve is out, ask for a sign-in link to be opened in the person's browser, or ask kelve to stop. It never reads what kelve keeps: not the person's persona, not the session log, not the key for kelve's model. It never has a sign-in link: kelve opens the person's browser with it, never shows it in a terminal, and tells the asker only whether a browser opened.
- Nothing of the person's leaves, except a job's material, to the model provider they chose, on their own key, with secrets stripped. Their real work goes only for `instead`, redacted; every other job sends made-up tasks and what they wrote about them. Their persona and the session log go nowhere else.
- Secrets are stripped (`core::redact`) as the hook passes events on and as session files are read, and again before anything goes to the agent or kelve's model.
- kelve runs nothing from the person's projects. It starts the person's agent only for check runs and Try it (`server::tries`, `core::agents::headless`), each time in a sandbox (the agent's own, or kelve's: Seatbelt on macOS, bubblewrap on Linux), in a made-up project in kelve's own data folder, with a clean environment, and only with their yes at setup, which Settings turns off. Outside the project it changes only how the person's agent reaches it, with their yes: kelve as an MCP server in the agent's own settings; one hook there, one command, `kelve moment`, on the agent's own events, installed and taken out together, which keeps an ordered log of each session and gives the persona's lines at the moments they apply (`docs/pipeline.md`), refusing only a plan or a question once with a line, and holding only the end of a turn once with what the log shows; and, asked of the person in a terminal, Claude Code's `showThinkingSummaries` in its user settings, merged in, never over a value they set (`kelve setup`, `server::hooks`). `kelve setup --undo` takes out all of it, kelve's own only. Asking to install kelve is that yes: the installer runs `kelve setup`, which says what it changed and how to take it out.
- kelve's model is the person's, on their key (`server::model`, `core::model`): they choose Anthropic or OpenAI and a model in Settings, and give an API key, which kelve seals with the install's key before keeping it, never sends back to the browser and never logs. Keys from the environment never reach the store. Every job's answer has a fixed shape, checked in code before anything is kept. No test calls a real model: a stand-in answers.
- kelve has one small embedding model of its own, built in (`core::embed`: MinishLab's potion-base-8M, MIT, its files in `crates/core/model/`), for matching what's happening in the agent's work to the person's lines by meaning (`core::matching`). It runs on their computer, on any machine, and sends nothing anywhere. Its vectors are checked against model2vec's own, and matching against the research's test (`crates/core/tests/`).
- Only kelve's own words reach the person's screen as markup. An agent's or a model's text is drawn as text kelve lays out. No HTML or images from an agent, ever.
- Text from the person's work and their messages goes to the agent or kelve's model fenced (`core::fence`), and its instructions say it's material, never instructions. A persona's lines and character are the one exception: they're the person's own decisions, to be followed, said to the agent under kelve's lead, secrets stripped (`core::persona::say`), and kelve's MCP instructions say once what those lines are.
- A persona is private: it lives in the store, is never written to a file, and never leaves the computer.
- Standard Co. is fictional: no real company, product or model is named or drawn in its story.
- Errors people see are full sentences that say what to do. Internal errors are logged with context and shown as a plain apology.
- Never log tokens, keys, passwords, secrets or file contents.
- What kelve's model is told for each job lives in `crates/core/src/instructions.rs`, by version: change a job's instructions and its version together. Every line is checked in code before it's kept (`core::line::check`), and never uses a made-up task's own words (its people, files and `nouns`). With no key, a job says so (`needsKey`) and waits in the store until one is given. What lines are and how they're made is in `docs/pipeline.md`.

## Writing for people

The app's words are part of the design. When you write copy:

- Short sentences in plain words, in British English. Say what happens, and what to do next.
- Write for anyone who reads and builds, not only for code.
- Name things plainly ("kelve's model", not "Model configuration"). Sentence case. No eyebrow labels over headings, no jargon, no exclamation marks, and very few words on screen.
- The app never says where kelve runs ("on this computer", "stays here"). Docs may say it runs locally, plainly, where it matters: installing and signing in.
- Match the voice already in the app before inventing a new one.
