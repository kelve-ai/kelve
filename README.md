<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo/lockup-dark.svg">
    <img src="brand/logo/lockup.svg" width="147" alt="kelve">
  </picture>
</h1>

<h3 align="center">Make your coding agent work the way you do.</h3>

<p align="center">kelve 0.2.0 is being built: small tasks where you show how you'd work, and your agent given the difference as it works.<br>It runs on your computer, with the agent you already use.</p>

<p align="center">
  <a href="https://kelve.ai">kelve.ai</a> ·
  <a href="https://kelve.ai/docs/">Docs</a>
</p>

## What it will be

- **The sandbox.** Small tasks, in areas. You write how your agent works through each one as a flow of plain steps, and see what happens.
- **The persona.** Where your flow differs from Standard's on the same task, kelve keeps a line: when this happens, do that, rather than the other.
- **The pipeline.** kelve gives those lines to your real agent, whichever coding agent it is, at the moments they apply, and shows you its sessions with each reminder in place.

## What works today

kelve's hook keeps a log of each of your agent's sessions, on your computer, and gives your agent your rules as they apply. Settings has kelve's model, on your key, and the agents connected. Everything else is being built.

## Yours, on your computer.

- **Nothing of yours leaves,** but what each of kelve's own jobs needs, to the model provider you chose, on your key, with secrets taken out. Your rules never leave.
- **Nothing to sign up for.**
- **Open source.** Apache 2.0. Read every line of it.

## Start

Ask your agent:

```
Install kelve from kelve.ai/install.sh
```

Then run `kelve open`. `kelve setup --undo` takes out everything setup put in.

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

Then run `kelve open`.

</details>

## Docs

- **[kelve’s docs](https://kelve.ai/docs/)**, on kelve.ai: installing kelve, using it with your agent, and what it does with your work. To start: [install](https://kelve.ai/docs/install/), [connect your agent](https://kelve.ai/docs/connect/) and [what goes where](https://kelve.ai/docs/what-leaves/).
- [How kelve is built](docs/architecture.md), [developing it](docs/developing.md), with its settings, and [releasing it](docs/releasing.md).
- [Contributing](CONTRIBUTING.md), [working on kelve with agents](AGENTS.md) and [reporting a security problem](SECURITY.md).

## License

Apache 2.0 ([what it allows](docs/license.md)). The kelve name and logo aren’t covered by it: [using them](brand/README.md). Questions: hello@kelve.ai.
