<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo/lockup-dark.svg">
    <img src="brand/logo/lockup.svg" width="147" alt="kelve">
  </picture>
</h1>

<h3 align="center">Make your coding agent work the way you do.</h3>

<p align="center">Show it how you'd work through small tasks. kelve gives your agent the difference, at the moments it applies,<br>whichever coding agent you use.</p>

<p align="center">
  <a href="https://kelve.ai">kelve.ai</a> &nbsp;
  <a href="https://kelve.ai/docs/">Docs</a>
</p>

## What it is

- **The sandbox.** Small made-up tasks, in folders: kelve's own, and any you or your agent write (`kelve task guide`). Each opens on how Standard Co.'s agent would work through it, as a flow of plain steps, `read`, `ask`, `edit`, `run`, `say`, with blocks for when things go wrong; you change it to how yours should, and run it to see what happens. Nothing is right or wrong, and nothing is scored. ([Flows](docs/flows.md), [tasks](docs/tasks.md).)
- **Your persona.** Where your flow differs from Standard Co.'s on the same task, kelve keeps a line: when this happens, do that, rather than the other, with your reason. You name your agent, and give it its character. Both are in the quarters.
- **The pipeline.** kelve's hook gives your lines to your real agent as it works: as a session starts, when you ask for something one is about, before it touches a file or runs a command one is about, and once before it says it's done. ([The pipeline](docs/pipeline.md).)
- **The log.** Your agent's sessions, read as flows, with each reminder where it was given. Under any line, write what it should have done instead, and kelve learns from that too.

kelve works best with Claude Code: your lines reach it at every moment they're for, and it's the agent kelve has been tried with most. Codex, Kiro, Qwen Code and Qoder get your lines at most moments; Cursor, GitHub Copilot, Gemini CLI, Antigravity, Factory Droid, Augment and OpenCode at some, as their hooks let kelve. Any other agent that speaks MCP gets them only when it asks kelve. ([Every coding agent](docs/agents.md).)

## What's yours stays yours

- **Your persona and your sessions never leave your computer.** They're in one file there, and nowhere else.
- **kelve's own model is yours, on your key**: Anthropic or OpenAI, chosen in settings. It's sent made-up tasks and what you wrote about them; your real work only when you write what your agent should have done instead, and then one moment of it, with secrets taken out.
- **Nothing runs** from your projects, and kelve never starts your agent.
- **Open source.** Apache 2.0. Read every line of it.

## Start

Ask your agent:

```
Install kelve from kelve.ai/install.sh
```

The installer connects your agents with `kelve setup`, then opens kelve. After that:

| | |
|---|---|
| `kelve` | opens kelve in your browser, signed in, starting it if it isn't running |
| `kelve log` | opens your agent's newest session |
| `kelve setup` | connects your agents again; `--undo` takes out everything it put in |
| `kelve update` | updates kelve to its newest version |
| `kelve status`, `kelve stop` | whether kelve is running; stops it |

Or ask your agent to "open kelve". kelve stops by itself once no tab has been open on it for 15 minutes.

<details>
<summary>Install it yourself</summary>

<br>

Run the installer in a terminal. It checks what it downloads against the release’s checksums, then sets kelve up with `kelve setup`, asking what it needs.

macOS and Linux, into `~/.local/bin`:

```sh
curl -fsSL https://kelve.ai/install.sh | sh
```

Windows, into `%LOCALAPPDATA%\kelve\bin`, added to your PATH:

```powershell
irm https://kelve.ai/install.ps1 | iex
```

From source, with Rust and Bun:

```sh
git clone https://github.com/kelve-ai/kelve
cd kelve/web && bun install && bun run build && cd ..
cargo install --path crates/cli --locked
kelve setup
```

Then run `kelve`.

</details>

## Docs

- **[kelve’s docs](https://kelve.ai/docs/)**, on kelve.ai: installing kelve, using it with your agent, and what it does with your work. To start: [install](https://kelve.ai/docs/install/), [connect your agent](https://kelve.ai/docs/connect/) and [what goes where](https://kelve.ai/docs/what-leaves/).
- [Flows](docs/flows.md), [the pipeline](docs/pipeline.md) and [every coding agent](docs/agents.md); [writing tasks](docs/tasks.md).
- [How kelve is built](docs/architecture.md), [developing it](docs/developing.md), with its settings, and [releasing it](docs/releasing.md).
- [Contributing](CONTRIBUTING.md), [working on kelve with agents](AGENTS.md) and [reporting a security problem](SECURITY.md).

## License

Apache 2.0 ([what it allows](docs/license.md)). The kelve name and logo aren’t covered by it: [using them](brand/README.md). Questions: hello@kelve.ai.
