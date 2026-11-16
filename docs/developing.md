# Developing kelve

## Start here

From the repo root:

```bash
bun dev/kelve.ts up
```

That's all of kelve on your computer: the app, with an example project, and a stand-in for kelve's own model, on ports of their own, with a store of their own. It opens your browser on it, signed in. None of it is yours or real, none of it needs a key, and nothing costs anything. Change the web app and the page reloads; start `up` with `--watch` and kelve rebuilds when its Rust changes. Before you say you're done, run the checks in [AGENTS.md](../AGENTS.md).

## Why it's this way

So you never touch the kelve you use, or a model you pay for, and it runs the same on any computer. The sandbox gives kelve a small payments service for an agent to work in (`dev/example`), and the stand-in model the end-to-end tests use (`web/e2e/model.ts`).

## What you need

- Rust (stable) and [Bun](https://bun.sh).
- Docker, for the screenshot tests.

## The sandbox

`up` builds kelve if anything changed, starts the stand-in model, kelve and the web app, and opens your browser on it. Ctrl C, or `bun dev/kelve.ts down` from another terminal, stops it all. `--keep` keeps the store from last time.

| Port | What |
|---|---|
| 4697 | the stand-in for kelve's model, both providers' |
| 4698 | kelve itself, with a fresh store in `.sandbox/` |
| 4699 | the web app, with hot reload, in front of kelve |

`KELVE_DEV_PORT` moves them all: kelve on it, the model on the port below, the web app on the port above. The example project is `.sandbox/ledger`: a small payments service, as a git repository. Logs are in `.sandbox/`. `bun dev/kelve.ts link` opens your browser on the sandbox again, signed in.

## The loop, by hand

Arriving, naming and the tour play on the sandbox's first open, and end in its first task. Change a task's flow and Try it (⌘↵); kelve asks for a key to learn from it: any key will do, since its model is the stand-in, and only one with `wrong` in it is turned away. Without your yes to start an agent, Try it runs the stand-in model in kelve's own agent; the end-to-end tests run a stand-in for Claude Code (`web/e2e/claude.sh`). What it learnt is in the quarters, and given to the agent from then on. Then be the agent (below), and read its session in the log.

## Being the agent

The best way to try a change to anything an agent touches is to be the agent yourself.

- **The hook.** Be the agent's hook, one of Claude Code's events at a time, in the example project: a message, a file read, a turn's end.

  ```bash
  bun dev/kelve.ts moment '{"hook_event_name":"UserPromptSubmit","prompt":"No, exit 1 on a bad argument"}'
  bun dev/kelve.ts moment '{"hook_event_name":"PostToolUse","tool_name":"Read","tool_input":{"file_path":"src/retry.rs"}}'
  bun dev/kelve.ts moment '{"hook_event_name":"Stop"}'
  ```

  They're all one session of the agent's; `SANDBOX_SESSION` names another. Each goes in the session's log, and while the persona has lines or a character, they come as they apply; with neither, nothing does.
- **Your own agent.** `bun dev/kelve.ts mcp` prints the line that gives your own coding agent the sandbox's kelve, for Claude Code `claude mcp add kelve-sandbox …`. An agent working on kelve itself can do the same, to try what it changed.
- **Its settings.** The sandbox has a Claude Code folder of its own (`.sandbox/claude`) and a home of its own for other agents' settings (`.sandbox/home`), so kelve's hook there never touches yours.

## The example

`dev/example/` is one small project: `base/` is the ledger, and `make.ts` makes it a git repository for the sandbox. The app's own example, what it shows with no server, is `web/src/example/`.

## Every state, and how it looks

With the sandbox up, `#/states` shows every state of every screen, drawn from the example with no server: light and dark side by side, at a phone's width on a toggle, with every string each shows listed under it. It's how a change to how anything looks, or to its words, is reviewed. Every screen also works at `#/example/...` with no server, and `#/example/kit` shows every control.

The same states are screenshot and compared with those committed in `web/e2e/looks/screenshots`. Fonts draw differently on each system, so they're taken in Playwright's own Linux image, here as in CI, which needs Docker:

```bash
cd web && bun run build && bun run looks
```

After a change meant to show, take them again with `bun run looks --update-snapshots`, look at what changed, and commit them.

Move A, the room lifting off the card, is timed by itself, frame by frame, after a change to a move: `bun run timing`.

## Settings

kelve reads these from the environment as it starts. Everything else is set in the app.

| Variable | What it does |
|---|---|
| `KELVE_URL` | Where you open kelve. Links are made from it, and kelve answers at its host. Default `http://kelve.localhost:4600`, or `kelve.localhost` on the port in `KELVE_BIND`. Browsers send any name under `.localhost` to the computer they run on. kelve also answers at `localhost` on its port. |
| `KELVE_BIND` | The address kelve listens on. Default `127.0.0.1:4600`. |
| `KELVE_DATA` | Where kelve keeps its files: its store, its sealing key, its log and reports of what went wrong. Default the folder the secret is in: `~/.config/kelve`, or `kelve` under `XDG_CONFIG_HOME`, or under `%APPDATA%` on Windows. |
| `KELVE_STORE` | The store's file. Default `kelve.db` in the data folder. |
| `KELVE_SECRET_KEY` | 64 hex characters (`openssl rand -hex 32`). Seals the key for kelve's model before it's kept. When it isn't set, kelve makes one the first time, in `KELVE_DATA/secret.key`. |
| `KELVE_SECRET_FILE` | Where the secret the command line uses lives. Default `~/.config/kelve/secret`, or under `XDG_CONFIG_HOME`, or `%APPDATA%` on Windows. |
| `KELVE_CLAUDE_DIR` | Claude Code's folder, whose `settings.json` gets kelve's hook. Default Claude Code's own `CLAUDE_CONFIG_DIR`, or `~/.claude`. |
| `KELVE_AGENTS_HOME` | The home folder other agents' settings are in, for kelve's hook in them. Default your home folder. |
| `KELVE_MODEL_URL` | Where kelve's own model is reached, for both providers, instead of Anthropic's and OpenAI's own addresses: a stand-in, for tests and developing kelve. |
| `KELVE_AGENT_PATH` | The `PATH` a run of Try it gives the person's agent. Default their login shell's. Tests point it at stand-ins. |
| `KELVE_BIN` | The kelve a run of Try it calls for its hook and MCP server. Default this one. |
| `KELVE_UPDATES` | Where kelve asks, once a day, whether a newer version is out. Default GitHub's newest release of kelve, as the installer uses; a kelve built from a checkout doesn't ask. `off` stops it, and `kelve update` still works when you run it. An address asks there instead, in the shape of GitHub's API: for a mirror, or for tests. |
| `KELVE_BROWSER` | A command kelve opens each sign-in link with, in place of your system's browser: for the tests. |
| `RUST_LOG` | How much kelve logs, like `info` or `kelve_server=debug`. |

kelve's data folder, its secret and its sealing key can be read only by you: kelve makes them that way, and won't use a secret others can read. On Windows, your profile folders are private by default; kelve doesn't set an access list of its own yet.

## Using kelve from source

To use a kelve built from this checkout day to day, install it:

```bash
cd web && bun install && bun run build && cd .. && cargo install --path crates/cli --locked
```

then `kelve stop`, so the next `kelve` starts the new one.

## Checks

Everything CI runs, from the repo root, is in [AGENTS.md](../AGENTS.md).
