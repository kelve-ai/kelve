<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo/lockup-dark.svg">
    <img src="brand/logo/lockup.svg" width="148" alt="kelve">
  </picture>
</h1>

<h3 align="center">See what your agent decided. Teach it how you decide.</h3>

<p align="center">kelve lays out the decisions in every piece of work your agent hands over, turns your corrections into rules it's given as it works, and tests whether they help.<br>It runs on your computer, with the agent you already use.</p>

<p align="center">
  <a href="https://kelve.ai">kelve.ai</a> ·
  <a href="https://kelve.ai/docs/">Docs</a>
</p>

Ask your agent:

```
Install kelve from kelve.ai/install.sh
```

Works with Claude Code, Codex, Cursor and other agents.

---

## What your agent decided.

kelve's hook keeps a log of each of your agent's sessions, on your computer. When your agent hands its work over, it writes a short account of the decisions it made, and kelve's own model, on your key, reads the log beside it and lays out the work as a decision log: your requests, what your agent did between them, and only the decisions worth a look, with what else it could have done and why. Where its account doesn't match what it did, kelve says so: "It said it ran the tests. The trace shows no test command."

## Your corrections become rules.

Say a decision was right, or correct it in your own words; or answer one of the few questions kelve asks of the log. kelve's model writes what you said down as a rule, a sentence in your voice, and keeps your words beside it. It never adds a command, a path or a number you didn't say or the work didn't show. Your rules are a persona: change one by typing over it, add one, remove one, and have more than one.

## Given as your agent works.

kelve's hook gives your agent your rules at the moment each applies: as a session starts, as you ask for something, and just before it edits a file or runs a command that a rule is about. It advises; it never blocks. With no persona on, it gives nothing.

## Tested, blind.

Comparing redoes one of your past tasks with your agent: with nothing, with your rules, and with a stand-in's rules of the same size. You pick the decision you'd rather have at each difference, without knowing which run was which, and then kelve tells you.

## Yours, on your computer.

- **Nothing of yours leaves,** but what each of kelve's own jobs needs, to the model provider you chose, on your key, with secrets taken out. Your rules never leave.
- **A model only on your key.** Until kelve has one, home asks for it. Your agent's one job is its short account.
- **Nothing to sign up for.**
- **Open source.** Apache 2.0. Read every line of it.

## Start

Ask your agent:

```
Install kelve from kelve.ai/install.sh
```

Start it again if it needs to, and ask it:

```
Open kelve.
```

Give kelve a key for its model in Settings. Then, each time your agent hands work over, what it decided shows on home.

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

Then start a new session with your agent, so it has kelve’s tools, and ask it: “Open kelve.”

</details>

## Docs

- **[kelve’s docs](https://kelve.ai/docs/)**, on kelve.ai: installing kelve, using it with your agent, and what it does with your work. To start: [install](https://kelve.ai/docs/install/), [connect your agent](https://kelve.ai/docs/connect/) and [what goes where](https://kelve.ai/docs/what-leaves/).
- [The design](docs/persona.md), [how kelve is built](docs/architecture.md), [developing it](docs/developing.md), [its settings](docs/self-hosting.md) and [releasing it](docs/releasing.md).
- [Contributing](CONTRIBUTING.md), [working on kelve with agents](AGENTS.md) and [reporting a security problem](SECURITY.md).

## License

Apache 2.0 ([what it allows](docs/license.md)). The kelve name and logo aren’t covered by it: [using them](brand/README.md). Questions: hello@kelve.ai.
