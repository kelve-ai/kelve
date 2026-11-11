# Developing kelve

## Start here

From the repo root, with [kelve-graph](#what-you-need) checked out beside it and Docker running:

```bash
bun dev/kelve.ts up
```

> kelve is now the persona loop alone ([persona.md](persona.md)). The sandbox's story, verified runs and kelve.ai below are from the kelve before it, and are taken out with its code: to try the loop, give the sandbox a key for kelve's model in Settings (a stand-in's does), and be the agent ([Being the agent](#being-the-agent)).

Open the link it prints at the end. Then, in another terminal:

```bash
bun dev/kelve.ts story
```

That's all of kelve on your computer: the app, with an example project, kelve.ai itself (kelve-graph, with its Postgres, the benchmark's runner and its gateway), and an agent playing the whole story while you watch. None of it is yours or real, and in its default mode none of it needs a key or costs anything. Change the web app and the page reloads; start `up` with `--watch` and kelve rebuilds when its Rust changes. Before you say you're done, run the checks in [AGENTS.md](../AGENTS.md).

## Why it's this way

kelve does nothing on its own. It needs work handed over, the person's coding agent to do its jobs, and, for verified scores and a page, kelve's hosted service. The sandbox gives it each: a small payments service whose change is handed over (`dev/example`), kelve.ai run from its own source, signing you in as a local person since there's no GitHub or Google here, and an agent that answers kelve's jobs from what it was given to know. So you never touch the kelve you use, your own skills, the real kelve.ai, or a model you pay for, unless you ask for one, and it runs the same on any computer. The same example is every screen in the states gallery and every test, so what you see in the sandbox is what the tests check.

## What you need

- Rust (stable) and [Bun](https://bun.sh).
- Docker, for kelve.ai's Postgres and its runs, and for the screenshot tests.
- kelve-graph, the hosted service, checked out beside this repo as `../kelve-graph` (or set `KELVE_GRAPH_DIR`), with kelve-bench, the benchmark's open method, beside both as `../kelve-bench` (or set `KELVE_BENCH_DIR`). Without it, `up` says so and runs the stand-in for kelve.ai instead (`kelve-graph-stand-in`), which fakes sign-in, runs and pages in memory.
- kelve-site, if you want kelve.ai's site too, as `../kelve-site` (or `KELVE_SITE_DIR`), with its packages installed (`bun install` there). It's run if it's there.
- For the browser tests, Chromium and WebKit, once: `cd web && bunx playwright install chromium webkit`.

## The sandbox

```bash
bun dev/kelve.ts up              # stand-in mode: no keys anywhere
bun dev/kelve.ts up --real       # real models, on your key
bun dev/kelve.ts status          # what's running, and where
bun dev/kelve.ts down            # stops all of it, as Ctrl C in up's terminal does
```

`up` builds what's changed, then starts each part in order, saying what it started, and prints one link that signs your browser in. It builds the benchmark's images the first time (`bench/build.sh` in kelve-graph; `--images` builds them again after you change kelve-graph or kelve's hook). `--keep` keeps the stores from last time; `--watch` rebuilds and restarts kelve when its Rust changes. Logs are in `.sandbox/`: `kelve.log`, `graph.log`, `runner.log`, `gateway.log`, `web.log`, `site.log`.

| Port | What |
|---|---|
| 4699 | **the web app**, with hot reload: open this one |
| 4698 | kelve itself, with a fresh store in `.sandbox/` and skills of its own in `.sandbox/skills` (`KELVE_SKILLS`), never yours |
| 4697 | **kelve.ai**: `kelve-graph serve`, with sign-in, pages (`/@you`, a score's own `/s/…`), scores and verified runs |
| 4696 | its Postgres, in Docker (compose project `kelve-dev`, from `dev/compose.yaml`) |
| 4695, 4694 | the runner's gateway, its admin and its proxy, which holds the model's key; the runner reaches it from Docker through its forwarder, `kelve-dev-forwarder` |
| 4693 | the stand-in model, in stand-in mode |
| 4700 | kelve.ai's site, when kelve-site is there: its dev server (on 4701) behind a door that sends `/@…`, `/s/…` and `/b/…` to kelve.ai, as Firebase does |

`KELVE_DEV_PORT` moves them all: kelve on it, kelve.ai on the port below, the web app on the port above. The example project is `.sandbox/ledger`: a small payments service, as a git repository, whose last commit is the change "Calls to the bank that are safe to retry".

### Two modes

**Stand-in, the default.** No keys anywhere: `up` takes every model's key out of what it starts. Verified runs use the example bank, `dev-rust-0` (two small Rust tasks), the stand-in agent, which makes a partial fix, or the whole one when the `standin-expert` skill reaches it through the real delivery path, the stand-in model behind the gateway, and the stand-in judge, with 4 standard runs and 2 with your skills a task. A run takes a few minutes and ends with a real result: better on both tasks with `standin-expert`, no better without it. Two tasks are too few to be sure, so it always says no clear difference rather than verified; that takes 5 tasks or more. It costs nothing.

**`--real`.** Real Claude Code on `rust-1` (made live in the sandbox's database alone, while it's still being built), on Sonnet 5.5. kelve.ai's side, the standard runs and the judging, goes on one of two things, given only to the gateway and the runner, as they start, and never written anywhere:

- **Your Claude plan.** A token from `claude setup-token`, in `~/.config/kelve-bench-token` (or `CLAUDE_CODE_OAUTH_TOKEN`). The provider takes that token only from Claude Code, so here the judge is Claude Code too, run for each question with no tools, no settings and nothing of yours (`KELVE_BENCH_JUDGE=claude-code`). When the plan's limit is reached, trials wait for it to reset and carry on. The judge is then the same family as the agent, which the runner warns of.
- **An API key.** `ANTHROPIC_API_KEY`, which wins if both are there. It costs money, and `up` says how much, working from the profile's estimate. Judging is within $25 a day.

You give your own API key or token for your own runs in the app, as anyone would: this kelve.ai takes a subscription, since it's yours alone. `--ci` makes it 4 standard runs a task instead of 20, which shows that it works but isn't a score to rely on.

`bun dev/kelve.ts trial [task] [--skills <folder>]`, with `up --real` going, runs one real trial of a `rust-1` task, in its container and through the gateway, and prints what it used and each hidden check. Nothing is kept. Use it to try the agent, its image or a skill for the price of one trial.

To learn whether a skill raises a real agent's score on a bank, with none of this running, kelve-graph has one command: `kelve-graph bench experiment <bank> <profile> <skill folder>`. It needs only Docker, the benchmark's images and a key or a Claude plan's token, runs each task without a skill, with the placebo and with the skill, and writes a report. `--dry-run` prints the plan and its cost first (kelve-graph's `docs/bench.md`, kelve-bench's `docs/experiment.md`).

**Three batches a bank, and a writing bank.** For each bank and profile the runner keeps three batches of standard runs: calibration, which sorts each task's checks into blind spots a standard agent has (what a score counts), scoring, which every score is measured against, and placebo, the standard agent with a placebo skill (`kelve-bench/skills/placebo`), whose gain says what having a skill at all is worth. Under `--ci` each is as small as the plan's standard runs. `dev-writing-0`, one release-notes task on the text image (`kelve-bench-text:1`, built by `bench/build.sh`), exercises the check kinds for work that isn't code: `constraint`, `outcome`, `source`, a `test` that's a command, and `judge`. The stand-in's modes now include `leak`, `grader`, `regress` and `cold-hook` (its profile has no hook), each a check that the screen, the guard, the headline and the delivery check hold. The sandbox's door sends `/b/…`, a bank's public page, to kelve-graph as it does `/@…` and `/s/…`.

### What to try first

1. **The story.** `bun dev/kelve.ts story`, with the app open on home. The example's agent, through `kelve mcp` and kelve's hook as Claude Code runs them, makes the ledger's change while you talk to it, corrects course when you correct it, and hands it over; kelve asks it for the debrief, and it writes it. You keep the work, committing it; kelve keeps it as a past task to check skills on, as it does each recent commit in the projects it knows, and the story keeps it at once, as the end-to-end tests do. Then the story plays you: it answers kelve's one question about the work with the agent's draft, which becomes a part of your skill, and its check starts by itself, the agent redoing that work with and without it. One more is offered, and it asks the agent to draw a party hat. Watch home, the question, Skills and Your agent fill up. `--live` prints each job.
2. **A verified score.** `bun dev/kelve.ts hosted skills` gives your sandbox agent skills to send, one of them `standin-expert`. In Your agent, choose Get a verified score, and sign in: kelve.ai's page "Sign in as a local person" stands in for GitHub and Google, so type a name (the same name is the same account). Give a key (in stand-in mode any will do, but `sk-refused`, which is turned away as a provider would), confirm, and watch the run go task by task; `runner.log` and `bun dev/kelve.ts status` show its trials in Docker. Share the score, and open its own link, at `http://127.0.0.1:4697/s/…`. Then, in Your agent, choose your page's address and publish the page, and open it, at `http://127.0.0.1:4697/@you`: the score you shared is on it.
3. **Be the agent yourself**, below.

Signing in as a local person is kelve-graph's `KELVE_GRAPH_DEV_SIGNIN=on`, which it refuses unless it listens on loopback alone. The older way, the stand-in for kelve.ai, is still there when kelve-graph isn't, and the end-to-end tests use it.

`bun dev/kelve.ts agent` is the shorter story: the example's agent hands its change over, as it was committed, writes its debrief and does every job kelve keeps for it; its question is on home.

## Being the agent

The best way to try a change to anything an agent touches is to be the agent yourself: hand work over, write your account, and watch the app. One MCP call at a time, exactly as an agent makes them:

```bash
bun dev/kelve.ts call hand_over '{"base":"main","path":"'$PWD'/.sandbox/ledger"}'
```

`hand_over` says the number of what it handed over; take your account with it as `for`:

```bash
bun dev/kelve.ts call next_job '{"for":1}'
```

Write it as its instructions say, in the shape it gives, and hand it in, where `answer.json` is `{"job": 1, "for": 1, "answer": {…}}`:

```bash
bun dev/kelve.ts call hand_in @answer.json
```

The account is the agent's one job: kelve's model does the rest, once the sandbox has a key for it. `bun dev/kelve.ts tools` lists the tools as an agent sees them. Or give your own coding agent the sandbox's tools: `bun dev/kelve.ts mcp` prints the line that adds them, for Claude Code `claude mcp add kelve-sandbox …`. An agent working on kelve itself can do the same, to try what it changed.

- **The hook.** Be the agent's hook, one of Claude Code's events at a time: a message, a file read, a turn's end.

  ```bash
  bun dev/kelve.ts moment '{"hook_event_name":"UserPromptSubmit","prompt":"No, exit 1 on a bad argument"}'
  bun dev/kelve.ts moment '{"hook_event_name":"PostToolUse","tool_name":"Read","tool_input":{"file_path":"src/retry.rs"}}'
  bun dev/kelve.ts moment '{"hook_event_name":"Stop"}'
  ```

  They're all one session of the agent's; `SANDBOX_SESSION` names another. Each goes in the session's log, and while a persona is on, its rules come as they apply; with none on, nothing does.
- **A verified run, with the stand-in for kelve.ai** (no kelve-graph beside this repo). Sign in from Your agent or Settings, Account: the stand-in sends the browser straight back. It takes any key starting `sk-test`, as an API key or a subscription's token. A run moves on a task each time its page asks; `hosted finish <run>` finishes it at once, `hosted taken <address>` gives an address to someone else, and `hosted runs <n>` sets how many runs a day. With kelve-graph, runs move by themselves, in Docker, and it allows 20 a day.
- **Turning on the hook.** The sandbox has a Claude Code folder of its own (`.sandbox/claude`) and a home of its own for other agents' settings (`.sandbox/home`), so turning on kelve's hook never touches yours.
- `bun dev/kelve.ts link` signs a browser in again.

## Someone new

```bash
bun dev/kelve.ts newcomer
```

To try kelve's onboarding as someone new meets it: they ask their agent to install kelve, it does and sets it up, and the first thing they open shows kelve. This serves the installer (`install.sh`) and this kelve, packed as a release, on 4692, beside a stand-in hosted service. Then it prints the line that makes another terminal theirs: a kelve on 4690 with a store of its own, and a Claude Code of their own (`.newcomer-claude`), so yours are never touched. Log that Claude Code in once, the first time; it stays logged in, and kelve's connection and hook in it start again each run. In it, ask: "Install kelve from http://127.0.0.1:4692/install.sh". Then start it again, so it has kelve's tools, and ask it: "Open kelve."

`--agent` has that Claude Code install kelve unattended, then checks what it set up: kelve installed, connected, and its hook.

`--check` runs the weekly check of the whole path (`web/e2e/newcomer`, `.github/workflows/newcomer.yml`) against the release served here, with no model and no keys: the installer installs kelve into a fresh home and runs `kelve setup` with no terminal; Claude Code's own command makes the connection; a stand-in agent starts kelve through it, hands the example's change over and writes its debrief; and a browser signs in with that kelve's own link and sees the debrief arrive. It needs `claude` on the `PATH`, logged in or not, and ports 4680 and 4681. Each week it runs against GitHub's latest release instead, with the installer kelve.ai serves, and its summary says which step broke. `NEWCOMER_INSTALLER` downloads the installer from elsewhere, such as `https://kelve.ai/install.sh`.

## The example

`dev/example/` is one small project, used everywhere: by the sandbox, the end-to-end tests and the app's own example.

- `base/` and `change/`: the ledger as it was, and the files its change touched. `change.json` says the change's commit message, and the title and line its agent gives.
- `agent.ts` and `loop.ts`: the example's agent, answering kelve's jobs: its debrief of the change, research, explanations, what it learns and what it draws.
- `bin/claude`: the example's stand-in for Claude Code, which kelve starts for a skill check's runs in the sandbox and the end-to-end tests (`KELVE_RUN_PATH` puts it first on a run's PATH, and both give kelve the yes setup would). As a run it follows each part in its copy's `.claude/skills` with a comment naming it, which is what the example's signal looks for; as a judge it can't tell. So pressing Check runs real pairs, and never starts your own agent or spends your plan. Asked whether it's signed in (`claude auth status`), it says yes, unless there's a file `signed-out` in the folder its login shell names (`KELVE_STAND_IN_DIR`: `.sandbox/shell/stand-in` in the sandbox), which is how to try a check waiting for a sign-in; and started with what marks an agent's session, it says it isn't logged in, as a real one would, so the end-to-end tests, which start kelve as an agent's session does, fail if any of that reaches a run. `KELVE_STAND_IN_SECONDS`, set when you run `up`, makes each run take longer, to watch it go.
- `bin/login-shell`: the example's stand-in for your login shell, which kelve asks for the environment a check's runs start with (`shell.ts` puts it in a folder of the sandbox's, or a test's, with a profile beside it, and gives it to kelve as `SHELL`). So neither the sandbox nor the tests ever run your own profile.
- `make.ts`: makes the ledger as a git repository, for the sandbox and the tests.
- `web/src/example/example.json`: the app's own example, every answer the app asks kelve for, recorded by `bun dev/kelve.ts example` from a fresh sandbox. Run it again after changing the example or what the app asks for.

## Every state, and how it looks

With the sandbox up, `#/states` shows every state of every screen, drawn from the example with no server: light and dark side by side, at a phone's width on a toggle, with every string each shows listed under it. It's how a change to how anything looks, or to its words, is reviewed. Every screen also works at `#/example/...` with no server, and `#/example/kit` shows every control.

The same states are screenshot and compared with those committed in `web/e2e/looks/screenshots`. Fonts draw differently on each system, so they're taken in Playwright's own Linux image, here as in CI, which needs Docker:

```bash
cd web && bun run build && bun run looks
```

After a change meant to show, take them again with `bun run looks --update-snapshots`, look at what changed, and commit them.

The README's pictures, in `.github/assets`, are some of those states taken at twice the pixels, so they stay sharp on dense screens and in GitHub's narrow column, and compressed. `web/e2e/pictures` says which. After a change to what they show, take them again, look at each, and commit them:

```bash
cd web && bun run build && bun run pictures
```

## How fast it is

Work handed over should open at once. To see how long kelve takes over what the app asks for, on a change as large as you like:

```bash
cargo build --release -p kelve && KELVE_BIN=target/release/kelve bun dev/speed.ts --change="against HEAD~25"
```

It starts a kelve of its own, with a fresh store, is handed the change, and times each file's diff the first time and again, the change itself, and settings. `--dir` times another repository, and `--files` how many of its files (30). Nothing is done by an agent: the times are kelve's own. Measure a release build, as people run: a debug build is many times slower.

## Using kelve from source

To use a kelve built from this checkout day to day, install it:

```bash
cd web && bun install && bun run build && cd .. && cargo install --path crates/cli --locked
```

then `kelve stop`, so the next `kelve open` starts the new one. It uses kelve.ai (`https://graph.kelve.ai`) for verified scores and your page, as a release does. To use another hosted service, such as one you run yourself, stop kelve and start it with that service's address:

```bash
kelve stop && KELVE_GRAPH_URL=https://graph.example.com kelve open
```

Each address has its own store in kelve's data folder, so its own sign-in: sign in once on each, and going back to one finds it as it was.

## Checks

Everything CI runs, from the repo root, is in [AGENTS.md](../AGENTS.md).
