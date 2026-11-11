# Developing kelve

## Start here

From the repo root:

```bash
bun dev/kelve.ts up
```

Open the link it prints at the end. Then, in another terminal:

```bash
bun dev/kelve.ts story
```

That's all of kelve on your computer: the app, with an example project, a stand-in for kelve's own model, and an agent walking the loop while you watch: it works on the example, hands the work over and writes its account, kelve's model finds what it decided, you correct a decision, and it becomes a rule in your persona. None of it is yours or real, none of it needs a key, and nothing costs anything. Change the web app and the page reloads; start `up` with `--watch` and kelve rebuilds when its Rust changes. Before you say you're done, run the checks in [AGENTS.md](../AGENTS.md).

## Why it's this way

kelve does nothing on its own. It needs work handed over, the person's coding agent to write its account, and a model of its own on a key. The sandbox gives it each: a small payments service whose change is handed over (`dev/example`), the stand-in model the end-to-end tests use (`web/e2e/model.ts`), given a key as you would in Settings, and an agent that writes its account from what it was given. So you never touch the kelve you use, or a model you pay for, and it runs the same on any computer. The same example is in the states gallery and the tests, so what you see in the sandbox is what the tests check.

## What you need

- Rust (stable) and [Bun](https://bun.sh).
- Docker, for the screenshot tests.

## The sandbox

`up` builds kelve if anything changed, starts the stand-in model, kelve and the web app, gives kelve's model the stand-in's key, and prints one link that signs your browser in. Ctrl C, or `bun dev/kelve.ts down` from another terminal, stops it all. `--keep` keeps the store from last time.

| Port | What |
|---|---|
| 4697 | the stand-in for kelve's model, both providers' |
| 4698 | kelve itself, with a fresh store in `.sandbox/` |
| 4699 | the web app, with hot reload, in front of kelve |

`KELVE_DEV_PORT` moves them all: kelve on it, the model on the port below, the web app on the port above. The example project is `.sandbox/ledger`: a small payments service, as a git repository, whose last commit is the change "Calls to the bank that are safe to retry". Logs are in `.sandbox/`.

`bun dev/kelve.ts agent` is the shorter story: the example's agent hands its change over, as it was committed, and writes its account; what it decided is on home once kelve's model has read it.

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

The account is the agent's one job: kelve's model, the stand-in, does the rest. `bun dev/kelve.ts tools` lists the tools as an agent sees them. Or give your own coding agent the sandbox's tools: `bun dev/kelve.ts mcp` prints the line that adds them, for Claude Code `claude mcp add kelve-sandbox …`. An agent working on kelve itself can do the same, to try what it changed.

- **The hook.** Be the agent's hook, one of Claude Code's events at a time: a message, a file read, a turn's end.

  ```bash
  bun dev/kelve.ts moment '{"hook_event_name":"UserPromptSubmit","prompt":"No, exit 1 on a bad argument"}'
  bun dev/kelve.ts moment '{"hook_event_name":"PostToolUse","tool_name":"Read","tool_input":{"file_path":"src/retry.rs"}}'
  bun dev/kelve.ts moment '{"hook_event_name":"Stop"}'
  ```

  They're all one session of the agent's; `SANDBOX_SESSION` names another. Each goes in the session's log, and while a persona is on, its rules come as they apply; with none on, nothing does.
- **Turning on the hook.** The sandbox has a Claude Code folder of its own (`.sandbox/claude`) and a home of its own for other agents' settings (`.sandbox/home`), so turning on kelve's hook never touches yours.
- `bun dev/kelve.ts link` signs a browser in again.

## The example

`dev/example/` is one small project, used everywhere: by the sandbox, the end-to-end tests and the app's own example.

- `base/` and `change/`: the ledger as it was, and the files its change touched. `change.json` says the change's commit message, and the title and line its agent gives.
- `agent.ts`: the example's agent, writing its account of the change.
- `bin/claude`: the example's stand-in for Claude Code, which kelve starts for a comparison's runs in the sandbox and the end-to-end tests (`KELVE_RUN_PATH` puts it first on a run's PATH, and both give kelve the yes setup would), so a comparison never starts your own agent or spends your plan. Asked whether it's signed in (`claude auth status`), it says yes, unless there's a file `signed-out` in the folder its login shell names (`KELVE_STAND_IN_DIR`); and started with what marks an agent's session, it says it isn't logged in, as a real one would, so the end-to-end tests, which start kelve as an agent's session does, fail if any of that reaches a run.
- `bin/login-shell`: the example's stand-in for your login shell, which kelve asks for the environment a run starts with (`shell.ts`). So neither the sandbox nor the tests ever run your own profile.
- `make.ts`: makes the ledger as a git repository, for the sandbox and the tests.
- `web/src/example/example.json` and `persona.ts`: the app's own example, what it shows with no server.

## Every state, and how it looks

With the sandbox up, `#/states` shows every state of every screen, drawn from the example with no server: light and dark side by side, at a phone's width on a toggle, with every string each shows listed under it. It's how a change to how anything looks, or to its words, is reviewed. Every screen also works at `#/example/...` with no server, and `#/example/kit` shows every control.

The same states are screenshot and compared with those committed in `web/e2e/looks/screenshots`. Fonts draw differently on each system, so they're taken in Playwright's own Linux image, here as in CI, which needs Docker:

```bash
cd web && bun run build && bun run looks
```

After a change meant to show, take them again with `bun run looks --update-snapshots`, look at what changed, and commit them.

## Using kelve from source

To use a kelve built from this checkout day to day, install it:

```bash
cd web && bun install && bun run build && cd .. && cargo install --path crates/cli --locked
```

then `kelve stop`, so the next `kelve open` starts the new one.

## Checks

Everything CI runs, from the repo root, is in [AGENTS.md](../AGENTS.md).
