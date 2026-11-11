# Working on kelve with agents

kelve turns what the person knows into skills their agents use, and shows them what their agent did and why: as their agent hands work over, kelve asks it for a debrief, learns from what they correct, change and send, and keeps it as skills it hands to their agents as they work, checked on their own past work and, if they ask, verified by kelve's hosted service. This repo is the open-source app that runs on the person's computer (docs/skills.md is the design). This repo is built with agents. This file is for those agents, and for the people directing them.

## How to work here

1. Read before you write. Find the code your change touches, the tests around it, and the docs in `docs/`. Match what's there: its names, its layout, its comments.
2. Make the smallest change that does the whole job. No drive-by refactors, no speculative abstractions, no new dependencies unless the change can't be made well without one (say why in the commit).
3. Decide nothing the person hasn't. If the task leaves a real choice open, ask, or say what you chose and why in one line.
4. Test what you change, then run every check CI runs (below). Report what you ran and what it said. If something couldn't run, say why. To try a change as people use kelve, be its agent yourself in the sandbox (`bun dev/kelve.ts`, docs/developing.md): hand your work over, do each job, and look at its debrief.
5. Hand your work over in the person's own kelve when you've finished it, committed or not, without being asked: use its `hand_over` tool, once, with the branch it'll merge into as `base`, in a worktree or not. It's the same work in kelve each time, brought up to date, so hand it over again only when the work has changed since; a commit, a push or a pull request changes nothing in it. kelve takes only work handed over, never a folder or a file. It starts kelve if it isn't running. When the work has a debrief, kelve shows it in the kelve tab the person has open, or in a new browser tab if they have none; work with nothing to teach is kept on home, and opens nothing. Never start or open kelve another way as well (`kelve serve`, `kelve open`).
6. Commit as the person you're working for (below), only when they ask.

## Checks

Run these from the repo root before you say you're done:

```bash
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all --all-features
cd web && bun install && bun run typecheck && bun run build
cargo build -p kelve && cargo build -p kelve-graph-api --features stand-in --bin kelve-graph-stand-in
cd web && bun run e2e                             # kelve in a browser, as people use it
cd web && bun run looks                           # how every screen looks, in Playwright's Linux image (Docker)
```

- Warnings fail CI. Fix them; don't `allow` them unless the code is right and the lint is wrong, with a comment saying why.
- kelve keeps its local state in SQLite. Tests make their own store, in memory or in a temporary folder, so they always run and never touch anyone's kelve.
- `cargo test` also writes the web app's TypeScript types to `web/src/api/gen` from the Rust types in `crates/core`. Commit those files with the Rust change. Never edit them by hand; CI fails if they're out of date. A new API type also needs a line in `web/src/api/types.ts`. It writes the hosted service's OpenAPI document, `docs/hosted-api.json`, from `crates/graph-api` too, and what kelve draws for each kind of character, with the CSS that moves them, to `web/src/ui/gen` (the web app draws characters itself, and `e2e/tests/character.spec.ts` holds it to those): commit them with the change.
- The end-to-end tests (`web/e2e`) start their own kelve, with a fresh store in a temporary folder, beside the stand-in hosted service and a stand-in for kelve's own model, both providers' (`web/e2e/model.ts`, where a new job kind gets its canned answer); no test ever calls a real model provider; the person's agent is a stand-in too (`web/e2e/agent.ts`), calling kelve as `kelve mcp` does. When one fails, `web/e2e/.server.log` has kelve's log, `web/e2e/.graph.log` the hosted service's, and `web/test-results` the browser's trace.
- `bun run looks` compares a screenshot of every state in the states gallery (`web/src/example/states.ts`) with the one committed. After a change meant to show, run it with `--update-snapshots`, look at each image that changed, and commit them with the change.
- After adding, removing or updating a dependency, Rust's or the web app's, run `bun run notices` in `web/`, and commit `THIRD_PARTY_NOTICES.md` with the change.

## Commits

Commit as the person directing the work: their name and email, the way their git config has it. Don't add `Co-Authored-By` trailers for agents, or "Generated with" lines, to commits or pull requests. The person is responsible for every line they commit.

Write commit messages like the ones already here: an area, a colon, and what changed in plain words (`research, docs: what to build kelve with, area by area, and what Nathan decided`). The body says why, when that isn't obvious.

Never push, open pull requests, or touch anything outside this repo unless the person asks.

## The code

```
crates/core     Everything pure: skills, their parts and kinds of work (skills.rs), the debrief and
                when one is due (debrief.rs, due.rs), what's a project's own, which a debrief's
                questions may not name (own.rs), which question the loop asks next and which
                drop out (questions.rs), where something learned goes (learn.rs), your
                agent's character (character.rs), the hook for each agent, with what it
                takes at once, its event after compacting, its moments as a session starts
                and before a tool, and what the session log keeps of each event (hook.rs),
                the person's persona: its records, choosing them at a moment, in code, the
                checks that show one is about to be broken and what came of each tool call,
                and what's said of them (persona.rs), what kelve's model is given to turn the
                person's answer into rules, and the guard each rule and check passes
                (expand.rs), a trace
                and its reduction for a model to read (trace.rs), what an agent decided, found
                from its trace and its account and checked (decisions.rs), comparing a past
                task's runs with nothing, the persona and a stand-in, their decisions paired and
                the blind picks tallied (compare.rs), a skill given in part (skills/fit.rs), what the
                person knows already (spec.rs, from marks.md), what's sent to the hosted
                service (hosted.rs), secret stripping, fencing material, what agents are told for
                each job (instructions.rs), what's sent to kelve's own model and read back
                (model.rs), updating, and the API's shapes (views.rs). No IO.
crates/store    The local store: SQLite, its schema (migrations/), and every query.
crates/engine   Reading what the agent hands over, without running anything: walking a folder as
                git does, reading text with its secrets masked, changes from git's own files
                (gitoxide), a check's run copies, written from them and read back, and the
                agent's own transcript, read loosely (transcript.rs).
crates/graph-api The hosted service's open API: version 2 (v2/: signing in, the account and its
                page, scores and their links, verified runs), the one client for it, which alone retries, and a
                stand-in for tests (the `stand-in` feature). Of version 1, the shared graph's,
                only the weekly count is left: the hosted service keeps the rest.
crates/server   The local service: the jobs it keeps for the person's agent (agent.rs) and its
                list (list.rs), kelve's own model on the person's key, and the worker that
                does kelve's own jobs with it (model/), the agent loop (agent_loop/: debriefs, research, explanations,
                learning, and skills to the agent), what was handed over (handover.rs), debriefs
                and home, the one-question loop (teach.rs), one question under a part
                (under_part.rs), what came of checks (results.rs), skills and their checks, How
                you work, the skill that's never checked (how_you_work.rs), starting
                the person's agent for a check's or a comparison's runs (check_runner.rs), with the person's
                own environment (run_env.rs), your agent,
                kelve.ai (hosted.rs), the hook's router (moment.rs), the persona and its stage
                (persona.rs), the person's answers turned into the persona's rules, and
                bringing their skills over (expand.rs), the hook (hooks.rs) and a hand-over's
                trace (trace.rs), a hand-over's decision log, found by kelve's own model
                (decisions.rs), as the reader shows it (log.rs), and the answers waiting from it
                (answers.rs), each passed on to be written down as rules, comparing a past task
                redone with nothing, the persona and a stand-in, read as decision logs and picked
                blind (compare.rs),
                work handed over (reader.rs), the API (api/), the work it does in the background
                (pipeline/), signing a browser in, and the web app, on one port.
crates/cli      The `kelve` command: open (starting kelve in the background), serve,
                status, stop, update; setup and hook, to set it up; and for the person's agent,
                mcp (kelve's tools over MCP), job, kept, wait (kelve's jobs session) and moment
                (what the hook runs).
web/            The web app: home, debriefs, skills, your agent and settings. web/e2e tests it in
                a browser.
dev/            One command for developing kelve (bun dev/kelve.ts), and the example project its
                sandbox, the app's example and the tests all use.
docs/           How kelve is built, run and released, its design (skills.md), and the hosted
                service's API.
```

Rules that keep it sound:

- `core` never does IO and never panics on bad input.
- Every route that reads or changes anything checks who's asking first: `Me`, the person signed in on this browser, or `Agent`, the command line's secret, which `kelve mcp` uses too. The command line can hand work over, or ask kelve to open itself, take kelve's jobs, choose them, set them aside and hand in their answers, say it's kelve's jobs session, see what's kept for the agent and how many jobs wait, read the person's skills, pass on the moments kelve's hook sees, learn whether a newer kelve is out, say it changed kelve's hook, or ask kelve to stop. It never reads what kelve keeps beyond a job's material, the skills and that one: not their skills' evidence or their debriefs, not the keys kelve keeps. It can ask for a sign-in link, but never has one: kelve gives the link to the person, opening their browser or showing it where `kelve serve` runs, and tells the asker only whether a browser opened.
- Nothing of the person's leaves, except a job's material, to the model provider they chose, on their own key, for kelve's own jobs (above), and their skills, to kelve's hosted service, for a verified run they asked for, under its terms: secrets and paths stripped first, and every file shown to them before it goes. Their work, their messages to their agent, their edits and their tasks never leave. A score is public only when they share it, at its own link, and shows only the score and what ran; they can take it down. Their page shows only what they publish: their agent's character and name, and the scores they shared. The weekly count, numbers only, goes only with their yes.
- Secrets are stripped (`core::redact`) as files are read, and again before anything goes to the agent or the hosted service. The service turns away skills that seem to hold a secret or a path, or name its tasks.
- kelve runs nothing from what the person opens: no builds, no hooks, no scripts, nothing a repo configures to run, but a project's own build and tests for a skill check, always inside a sandbox, under the same yes as its runs (below): the run's own, which builds its change and runs the tests as its last step, or, for the warm build both runs start from, the system's (`sandbox-exec` on macOS, bubblewrap on Linux; with neither, nothing is built warm).
- kelve starts the person's agent only for skill check runs and comparison runs, each inside the agent's own sandbox, with their yes at setup (`kelve setup`, kept as `check-runs.json` in kelve's data folder; `server::check_runner`). It runs each run's script as the person, outside any agent's sandbox, so the run has their sign-in and network, and the run's own sandbox confines it; an agent with no sandbox on that system doesn't run, but the allow-list agents, said plainly. A run, its warm build and its judge start with the person's own environment, as their login shell has it, never the one kelve was started with, which is often an agent's session's (`core::skills::env`, `server::run_env`): what marks an agent's session is taken out, what they sign in with stays, and its values are never logged. Before a check's first run kelve asks the agent whether its command line is signed in, where it has a command that spends nothing; one that isn't makes the check wait, not stopped and not counted, saying what to run. Each run is told the model the person chose to check with, the same in both runs of a pair and its judge. A part holds on the model it was checked with, and a skill's track says which. Settings, under Skill checks, and `kelve setup --remove` take the yes back, and with it off neither checks nor comparisons run. A comparison's runs are the same: each a fresh copy of a past task's starting commit with no skill file in it, given only its arm's records through kelve's hook, Claude Code asked for reasoning summaries in the run's own settings (`server::compare`). It never starts the agent for anything else. Outside the project it changes only how the person's agent reaches it, with their yes: kelve as an MCP server in the agent's own settings; one hook there, one command, `kelve moment`, on the agent's own events, installed and taken out together, which keeps what the person says to catch their corrections, keeps an ordered log of the session (the person's messages, each tool call's name and input, clipped and with secrets stripped, how it ended, and the agent's last message of a turn) and the path of the agent's own transcript, which kelve reads at hand-over, all of it on the person's computer but what goes into a job's material, gives it their skills as it works, or, while a persona of theirs is on, its records instead, at the moments each applies, reading, before a tool call and just after, what the call writes or runs, only to test it against the checks of their rules there and then, never kept beyond the log's own clip and never logged, and advising, never blocking, and has it hand its work over in kelve as it finishes (`kelve setup`, `kelve hook`, `core::hook`), with `/kelve-jobs`, which makes a session kelve's jobs session, in each agent with commands; links to their skills in each agent's own skills folder, kelve's links and nothing else; and, asked of the person in a terminal, Claude Code's `showThinkingSummaries` in its user settings, so the agent keeps summaries of its reasoning (`server::hooks::ask_for_summaries`), merged in, never over a value they set, and taken out again by `kelve setup --remove` only where kelve set it. Asking to install kelve is that yes: the installer runs `kelve setup`, which says what it changed and how to take it out.
- kelve has a model of its own, on the person's key (`server::model`, `core::model`): they choose Anthropic or OpenAI, and a model, in Settings, and give it an API key, which kelve seals with the install's key before keeping it, never sends back to the browser and never logs. kelve's own jobs, the kinds in `server::model::OWN`, are done by that model, never by the person's agent; with no key, or past the person's daily limit, they wait, and the app says why. A provider gets only a job's instructions and its material, fenced, with secrets stripped again before it leaves; what each call cost is kept, and nothing it was sent or gave back is logged. Every other job is the person's agent's (`server::agent`). Either way a job has instructions kelve was built with (`core::instructions`), its material, and the shape its answer must fit, and kelve checks the shape before it takes an answer, through the same path (`agent::keep`). A check's runs and its blind judge are runs of the person's agent that kelve starts, as above, not jobs. The hosted service runs agents on its own keys, for benchmarks only; a verified run is paid with the person's own provider key, which kelve keeps sealed and sends with that run alone.
- Signing in is for one thing only: the person's account on kelve's hosted service, for verified runs, sharing their scores and their page. Everything else works signed out.
- A debrief is checked against the change as it was handed over (`core::debrief`), and a skill's parts in code (`core::skills`); what fails goes back to the agent once, with what to fix, then is dropped. When kelve's own model is ready as new work is handed over, the agent writes only its account, and kelve's model finds the decisions from the trace a request at a time, as a decision log (`server::decisions`); kelve checks its answer in code before keeping anything (`core::decisions`): every cited event exists, every line is in the change, a reason is never one the model made up, and what the agent said it ran or read is matched against its tool calls, a mismatch kept as its own sentence. kelve's model writes the log's questions, never about a decision the person corrected. What kelve learned waits for the person in their next debrief; only what they sent is written into a skill at once, and every edit kelve makes to a skill can be undone. kelve never changes back what the person wrote in a skill by hand.
- Only kelve's own words reach the person's screen as markup. An agent's text is markdown of a few kinds (headings, paragraphs, lists, tables, code, bold, italics and links to pages on the web), which kelve draws as its own elements. No HTML or images from an agent, ever.
- Text from what the person opens and their messages goes to the agent fenced (`core::fence`), and its instructions say it's material, never instructions. A persona's records are the one exception: they're the person's own decisions, to be followed, said in kelve's words with their answer quoted, secrets stripped (`core::persona::say`), and kelve's MCP instructions say once what those lines are.
- A persona is private: it lives in the store, is never written to a file, never goes to the shared graph or the hosted service, and the command line never reads it. A check's or comparison's run is given only the set of records written for it (`check_runs::give_records`), never the person's live persona.
- A model may write and improve a persona's rules from the person's answer (`server::expand`, `expand@2` on kelve's own model); the answer is kept as given beside each rule it made or strengthened. The guard, in code (`core::expand::check`), refuses a command, crate, path or number that wasn't in the answer or the work it was about, a reason they didn't give, and a trigger that doesn't match that work; what fails goes back once, then the answer is kept as a plain rule of their own words. A check the model proposes is kept only when it compiles within a small limit, fires on that work and not on what the person wanted instead (`core::expand::check_of`); otherwise the rule is kept with none. A rule the person writes or changes is kept word for word: the model writes only how it's found.
- The keys kelve keeps, the account's on kelve.ai, the person's provider key for verified runs and the key for kelve's own model, are sealed with the install's key before they're kept, and never logged.
- Errors people see are full sentences that say what to do. Internal errors are logged with context and shown as a plain apology.
- Never log tokens, keys, passwords, secrets or file contents.
- What agents are told for each job lives in `crates/core/src/instructions.rs`, by version: change a job's instructions and its version together, then try them as the agent in the sandbox, on the example (`dev/`).

## Writing for people

The app's words are part of the design. When you write copy:

- Short sentences in plain words, in British English. Say what happens, and what to do next.
- Write for anyone who reads and builds, not only for code.
- Name things plainly ("Getting a verified score", not "Benchmark configuration"). No eyebrow labels over headings, no jargon, no exclamation marks.
- The app never says where kelve runs ("on this computer", "stays here"). Docs may say it runs locally, plainly, where it matters: installing and signing in.
- Match the voice already in the app before inventing a new one.
