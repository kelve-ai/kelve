<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo/lockup-dark.svg">
    <img src="brand/logo/lockup.svg" width="148" alt="kelve">
  </picture>
</h1>

<h3 align="center">Everyone gets the same agent. Make yours better.</h3>

<p align="center">Teach your agent what you know, in a debrief after each piece of work. Then put it up against a standard agent.<br>It runs on your computer, with the agent you already use.</p>

<p align="center">
  <a href="https://kelve.ai/demo/#/example"><b>Try the example</b></a> ·
  <a href="https://kelve.ai">kelve.ai</a> ·
  <a href="https://kelve.ai/docs/">Docs</a>
</p>

Ask your agent:

```
Install kelve from kelve.ai/install.sh
```

Works with Claude Code, Codex, Cursor and other agents.

---

Everyone gets the same agent. What you know that it doesn't is what makes yours better than anyone else's. kelve catches it as you work, keeps it as skills, and checks that each part changes what your agent does.

## A debrief of every piece of work.

When your agent hands its work over, kelve asks it for a debrief, while it still remembers why. A short summary leads you to the code. Then it goes through how your agent went about the work, one choice at a time: why this library, data structure or migration, and what else it could have done. Under each is its question for you, and a page to write on. Teach it what to do next time, start a line with `?` to ask it first, or click a term to ask about it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/debrief-dark.png">
  <img src=".github/assets/debrief-light.png" width="880" alt="A debrief in kelve: a short summary of what the agent did, then one choice at a time, with the agent's question and a page to write on, and the code on the facing side.">
</picture>

The code sits beside it, at three distances: these lines, the whole file, or all files. Phrases in the prose lead to their lines, each choice sits beside the lines it holds, and anything you changed after it was handed over is marked as yours.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/change-dark.png">
  <img src=".github/assets/change-light.png" width="880" alt="The debrief at full width: its files down the side, the file whole with what changed, and each choice beside its first line.">
</picture>

## Skills from what you correct.

kelve catches what you tell your agent while it works, and what you change in its work after it hands over, and brings them to your next debrief, to teach or leave. What you teach goes into a skill as you wrote it, and nothing else does: how you like it, how you do something, or what a project needs. They're standard `SKILL.md` files, yours alone, and you can edit them as you like.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/skills-dark.png">
  <img src=".github/assets/skills-light.png" width="880" alt="A skill in kelve: how you like your Rust, part by part, each with what showed it and whether it's been checked.">
</picture>

## Every agent gets them.

kelve's hook hands your skills to your agent at the moment they help: your general ones as a session starts, a kind of work's the first time it touches that kind of file. Once kelve keeps decisions from your answers, it gives those instead, each where it applies. With your yes, they go in each agent's own skills folder too, so they work wherever you do.

## Each part is checked.

A part earns its place by changing what your agent does. kelve has your agent redo one of your past tasks twice, with the part and without, and compares what each did. With your yes at setup, kelve starts your agent for these runs itself, and for comparing runs with and without the decisions it keeps, and for nothing else, each inside the agent's own sandbox, on your plan. A part that makes no difference can go; one your agent still gets wrong is reworded. Fits you does the same with all your skills against none, and you pick the one you'd rather keep, blind.

## A score you can show.

On kelve.ai, your agent with your skills runs against a standard agent, the same one as it comes from its provider, on tasks nobody sees in advance, with hidden tests and a fixed judge. The score is yours to share at its own link, or keep private, and to show on your agent's own page, beside its character, if you publish one.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/agent-dark.png">
  <img src=".github/assets/agent-light.png" width="880" alt="Your agent in kelve: its character, what it knows, part by part, and how well it fits you.">
</picture>

## Yours, on your computer.

- **Nothing of yours leaves,** but what kelve's own jobs need, to the model provider you chose, on your key, and your skills, to kelve.ai, for a verified run you ask for, with secrets and paths stripped and every file shown to you first. Your work, your messages and your edits never leave.
- **A model only on your key.** Your agent does most of kelve's work, on the plan you already have; kelve's own jobs use the model you choose, on your API key, with a daily limit you set.
- **Nothing to sign up for.** You need an account on kelve.ai only for verified scores and your page.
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

The first time, kelve opens on one question about the latest work your agent did in Rust, Python or TypeScript, so you teach it straight away. After that, one comes as it hands over work. To have one for any work, ask it:

```
Debrief this in kelve.
```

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
- [The design](docs/skills.md), [how kelve is built](docs/architecture.md), [developing it](docs/developing.md), [its settings](docs/self-hosting.md) and [releasing it](docs/releasing.md).
- [Contributing](CONTRIBUTING.md), [working on kelve with agents](AGENTS.md) and [reporting a security problem](SECURITY.md).

## License

Apache 2.0 ([what it allows](docs/license.md)). The kelve name and logo aren’t covered by it: [using them](brand/README.md). Questions: hello@kelve.ai.
