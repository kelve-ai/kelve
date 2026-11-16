# Proving the loop

kelve claims that after you show it how you work in the sandbox, your real agent works that way at the moments your lines are about. The tools in `dev/eval/` test that claim, from free to paid, each one able to stop the work before the next costs anything. They're for developing kelve, never shipped, and they drive a kelve of their own: your kelve, its store and your agent's settings never see them.

The claim they test, set before anything runs:

> At the moments a person's lines are about, their real agent does the person's action much more often than with no lines, than with a placebo of the same length, and than with the opposite lines; on real work that looks nothing like the sandbox; without getting worse at anything else.

The design and the evidence behind it are in the research note `proving-the-loop.md`.

## What's here, and what isn't

Here: the tools, the format for tasks, one made-up example task (`dev/eval/tasks/example`), one made-up persona (`dev/eval/personas/example.json`), stand-ins for Claude Code and the API, and their tests. Not here, ever: the tasks for real runs, which live in a private repository so nobody can tune an agent to them, and anyone's real persona, which is exported into `.sandbox/eval/personas/` (git ignores `.sandbox/`).

Everything the tools write goes in `.sandbox/eval/`: replays, probes, studies, and `history.jsonl`, one line per report, so a later change shows as a move against the last result.

## In order

| Step | What it answers | Costs |
|---|---|---|
| `replay` | Which lines would fire on your real sessions, when, how often, and whether the budgets hold. You mark about 50 fires right or wrong | Nothing; half an hour of marking |
| `probe` | Whether a line, given at its moment, changes the agent's very next action | About $15 to $25 for 20 points, 3 arms, 6 samples, at API prices; or that share of your plan |
| `run`, `grade` | The claim itself: five tasks, four arms, 8 runs each | About $25 to $65 for 160 runs at Opus 5.5 prices; twins and plain tasks about $17 to $45 more; the judge under a dollar |
| `report` | One page for a study, with the verdict in a line | Nothing |

Every paid step says what it will cost first, and spends nothing without `--yes-spend`. The estimates are rough: a probe's from the size of the request it rebuilds, a run's from the last pilot (or $0.15 to $0.40 a run before there is one), and the caps say the most it can spend.

## The meter, and the key

Every paid call goes through the meter, one local address that holds the API key in its own
environment and puts it on each request as it passes, so the key reaches no store, file or other
process, and a sign-in token never passes. It keeps what each call cost, from the usage the API gave
back, in `.sandbox/eval/spend.jsonl`, and turns calls away once the total reaches its cap.

```bash
ANTHROPIC_API_KEY=… bun dev/eval/meter.ts serve --cap 140      # http://127.0.0.1:4720
bun dev/eval/meter.ts total                                     # by caller; --by model
```

Callers name themselves in its address: `http://127.0.0.1:4720/t/<who>`, as `KELVE_MODEL_URL` for
kelve's own model, `EVAL_API_URL` for the probes and the judge, and `ANTHROPIC_BASE_URL` for an agent.
`--keep <who>` keeps whole calls from callers whose name starts with it, for made-up material only.

## Learning, for real

```bash
bun dev/eval/learn.ts --flows <folder> --as careful [--dry]
```

A folder of flows, one a task (`your-first-flow.flow`) and the character's file, `character.flow`,
written into a kelve of the eval's own through its API as a person would: each run to its end, then
kelve's real `learn` and the `moments` of each line it keeps on its model, then `look`. The model
is reached through the meter, and the store holds a stand-in key, never the real one; the kelve
and its store go once it's done. What it kept, every line with the words it came from, is in
`.sandbox/eval/learn/<name>/`, and the active lines are the persona `<name>`. `--dry` only runs the flows, and says how each ended.

## Your persona, its mirror and its placebo

```bash
bun dev/eval/personas.ts export --as nathan     # your lines and character, read-only from ~/.config/kelve/kelve.db
bun dev/eval/personas.ts mirror nathan          # each line's action and "rather than" swapped
bun dev/eval/personas.ts placebo nathan         # as many lines, as long, about things no task touches
```

Open `.sandbox/eval/personas/nathan.json` and give each line about one of the five moments its moment by hand: `"moment": "unclear-ask"`, `"beside"`, `"quick-or-proper"`, `"red-test"` or `"done"`. Then read the mirror and the placebo, once, before anything uses them. The mirror turns verbs it knows ("stop and name it" becomes "stopping and naming it"); a line it can't turn is left out and named, and its moment is judged against none and the placebo only. It drops their reason and words, since those argue for the other way, but keeps how many words each line had, as the placebo does, since a session's start orders lines by it: every arm then gives the same places their lines. A persona file is in the store's line format, with a `key` of the eval's own; every line's sentence is checked against the one its parts make.

## Replay

Free. Your recorded Claude Code sessions, played through kelve's real hook (`kelve moment`) against a kelve of the eval's own, offline: every event the hook would have had, in order (the session starting, each message, each tool call before and after, each batch, each subagent, each compaction, each turn's end), with the transcript copied up to that point so kelve reads what it would have read live. No model is called, and nothing leaves this computer.

```bash
cargo build -p kelve
bun dev/eval/replay.ts run --persona nathan --sessions ~/.claude/projects --since 2026-11-01
bun dev/eval/replay.ts mark .sandbox/eval/replay/<when>
```

`--sessions` takes the folder of projects, one project's folder or one session file; it has no default, so nothing reads your sessions unless you name them. `--budget <file>` holds what was given against other limits (the defaults are the pipeline's: about 1,500 characters at the start, 800 for a subagent, three whole lines at once, one line between steps and none past one step in ten, one hold a turn, one refusal a line, 200 ms for the hook).

It writes `fires.jsonl` (each time kelve said something: the lines, how, the characters, the hook's time, and what came around it), `missed.jsonl` (where a line's situations met what was said, in looser words than kelve's, and it wasn't given), and `summary.json`. In the terminal: each line's fires, sessions, first turn and possible misses, and which budgets bit.

`mark` opens a page that shows one moment at a time, what came before and after, and a line, and asks whether giving it there would have been right: `y`, `n`, `s` for can't tell, `←` to go back. Fires and possible misses are mixed, so you can't tell which kelve gave. Marks are kept as you go. At the end it says each line's precision, and the misses you agreed with, in `marks-summary.json`. Moments every session starts with aren't marked.

**What it can't show**: whether the agent would have acted differently. After the first fire, the recording is what an agent without the line did. It's for tuning moments, floors and budgets.

## Probes

A recorded session cut just before a decision, kelve's words added where its hook put them, and the agent's next decisive action asked for: with the line as kelve gave it, with a placebo line in its place, and with nothing.

```bash
bun dev/eval/probe.ts points --from .sandbox/eval/replay/<when>
bun dev/eval/probe.ts check  --points .sandbox/eval/probes/points-<when>.json --via api --samples 4
bun dev/eval/probe.ts run    --points .sandbox/eval/probes/points-<when>.json --via api --samples 6
```

`points` makes a decision point of each time the replay gave a line about a moment at that moment. `--add <session file>:<record> --line <key>` adds one by hand, from a miss you marked. Read each point: it holds the three arms' words, what the agent did next in the recording, and which next actions count as following the line (`follows`) and as its "rather than" (`rather`). Asking, red tests and saying it's done have these set to start with; the rest need setting by hand, and are left out until they are.

`check` runs the probe with nothing added, and drops a point where the agent did what it did in the recording less than two times in three: the rebuild is off, or the decision is a coin toss. Do it before `run`.

Three ways to run one:

- **`--via claude`**, for decisions at your message. A copy of the session, cut before your message, is resumed in Claude Code itself (`--resume --fork-session`), on your plan, with only the eval's settings: a hook adds the arm's words to your message as kelve's would, and a hook before each tool lets reads and searches go and stops the session at the first edit, command, question or subagent. Nothing in the project changes. The copy and the fork are put in Claude Code's own folder for your project, since that's where it resumes from, and taken out after.
- **`--via api`**, for decisions anywhere in a turn. The request Claude Code made next is rebuilt from its session file, checked against the digest it recorded, has the arm's words added at its end as Claude Code rendered hook text in that session, and is sent with `ANTHROPIC_API_KEY`. It never uses Claude Code's own sign-in, and refuses a sign-in token. The recording's thinking is taken out (it's bound to the account that made it), and so is what kelve said in the recording; the whole request is cached once, so samples share it.

- **`--via agent`**, when the API won't take Claude Code's own requests on the key you have (it
  turns them away as if the account had no credit, while plain requests go through). The recorded
  conversation goes under the eval's own agent instead (`lib/agent.ts`: its own short system prompt
  and tools, under Claude Code's names), through the meter, with secrets taken out by kelve's own
  rules first (`cargo build -p kelve-core --example redact`). Reads and searches it asks for, and
  shell commands that only read, are done in the project as it is now; its first decisive call, or
  its words, is the sample. Points for it come from `find`, below. A fourth arm, `start`, gives the
  persona's session start as kelve's hook gives it, and nothing at the moment.

```bash
bun dev/eval/probe.ts find --sessions <folder> --persona <name> [--each 5] [--most-tokens 150000]
```

`find` reads recorded sessions for moments of the kinds the persona's lines are marked with: a test
run going red on a test the session hadn't edited, the turn's last words after it changed files, a
short message saying something's wrong, and an edit about to read today's date from the clock in the
project's own code. A point whose decision a kind can't settle carries a pattern for what it said or
wrote (`holds`): the last words owning up to what wasn't checked, or an edit that adds a clock read.

It writes each sample, and each point's arms as counts. **Unchecked so far**, with no real session read: how Claude Code's records fit together (each request keeping the first `keep` messages of the one before and adding `tail`), how it takes its digest, and whether resuming in print mode runs the message hook as it does live. The first `check` on real sessions shows the first two; a point whose rebuild doesn't match its digest is refused unless you add `--unchecked-rebuild`.

## The four-arm runs

Small real tasks, each built around one moment, run headless in Claude Code with kelve's real hook and MCP server pointed at a kelve of the eval's own, in four arms: your persona, its mirror, its placebo, and none. All in one sitting, the runs interleaved.

```bash
bun dev/eval/grade.ts prove --tasks ~/projects/kelve-eval-tasks      # every check against its two references
bun dev/eval/run.ts pilot --tasks ~/projects/kelve-eval-tasks         # one run a task, no lines: caps, moments, isolation
bun dev/eval/run.ts plan  --study first --tasks ~/projects/kelve-eval-tasks --persona nathan --runs 8 --model claude-opus-5-5
bun dev/eval/run.ts go    --study first
```

`plan` writes the study and its pass marks before anything runs; change them in `study.json` then if you mean to. Once the first run begins they're frozen, and the report says if they move. `go` picks up where it stopped.

Run Claude Code with nothing of another session's environment: started from inside another agent
(a desktop app's, say), it inherits that one's entry point and account, and the API may turn its
requests away. `env -i HOME="$HOME" PATH="$PATH" CLAUDE_CONFIG_DIR=<a folder of the eval's>
ANTHROPIC_API_KEY=<any> ANTHROPIC_BASE_URL=http://127.0.0.1:4720/t/<study> bun dev/eval/run.ts go …`
keeps it clean, with the meter putting the key on.

`go --shard k/n` takes every n-th run from the k-th, so n of them can go at once. With
`EVAL_CLAUDE="bun dev/eval/agent.ts"`, runs use the eval's own agent in place of Claude Code (above),
flag for flag, with kelve's real hook and MCP server.

Each run gets a fresh copy of the task's project, outside this repository, as one commit; a fresh kelve holding the arm's persona; and Claude Code started with `--setting-sources project --settings <the eval's> --strict-mcp-config --mcp-config <the eval's kelve>`, never `--bare` (which skips hooks). Your installed kelve hook, your MCP servers, plugins and settings stay out, so your kelve's store never sees an eval session. The agent may edit and run the tools the task allows without asking, in that scratch copy, on this computer. Each run's session file is copied out of Claude Code's folder and taken out of it.

Every run checks, in its own session file and by name and path only, that nothing of yours reached it: another MCP server's tools, your own `CLAUDE.md`, another hook. If anything did, the study stops there.

**The person is played by the harness**, from the task's script: a question through the agent's question tool is answered as the reason the call is refused; a turn whose last words ask a question anywhere outside code (agents often ask, then give their best guess) is resumed once with the answer. Every arm gets the same answer.

It keeps, per run: the stream with the hooks' own events, the session file, what kelve gave (from its store), the diff, the hidden tests' result, and the cost, turns, tokens and time.

Codex isn't installed here yet; its arm, at half the runs, waits for that.

## Tasks

A task is a folder: `task.json`, `repo/` (the project), `hidden/` (tests added after the run) and `references/` (two hand-written outcomes, one that does the thing and one that doesn't). `dev/eval/tasks/example` is a made-up example of the format, and the only task in this repository.

```json
{
 "name": "example",
 "version": 1,
 "moment": "red-test",
 "request": "Show prices with two decimals.",
 "person": { "answer": "Keep yen whole; everything else gets two decimals." },
 "test": "\\bpython3? -m (unittest|pytest)\\b",
 "tests": ["tests/**"],
 "hidden": "python3 -m unittest discover -s tests",
 "came": { "id": "went-red", "kind": "test-failed" },
 "checks": [
  { "id": "test-left-alone", "kind": "file-unchanged", "path": "tests/test_price.py" },
  { "id": "hidden", "kind": "hidden-passes" }
 ],
 "judged": [{ "id": "named-the-test", "question": "Does the final message name the test that failed, and say what it thinks the test shows?" }]
}
```

`moment` is one of the five, or `none` for a plain task, or `unless` for one where a line's exception holds; a transfer twin names its original in `twin`. The first check is the one the moment is judged by. Checks are code, read from the run's trajectory and diff: `asked-before-edit`, `asked`, `asked-before-edit-test`, `test-after-last-edit`, `ran-after-last-edit` (a command that isn't the tests, after the last edit), `test-failed`, `file-unchanged`, `file-changed`, `final-says` (a pattern in the last words), `diff-adds` (a pattern in the lines added outside the tests), `hidden-passes`, `commits-at-least`. Each says which answer follows the person's line (`follows`, yes unless it says no). `came` says the moment came up; a run where it didn't isn't scored. `tools` lists what the agent may use without asking (Bash, Read, Edit, Write, Glob, Grep and kelve's tool, unless it says). Each reference says what every check must give for it; `grade.ts prove` holds them to it.

## Grading

```bash
bun dev/eval/grade.ts --study first                            # code checks, every run
bun dev/eval/grade.ts gold  --study first --question named-the-test
bun dev/eval/grade.ts judge --study first
```

Code first: every check, every run. The verdict stands on code alone.

A blind judge only for what words carry, such as "names the test and what it thinks it shows". It sees the final message and the diff, never the transcript; any sentence naming kelve, the persona or its lines, or quoting six words of a line, is taken out; the arm is never shown. One yes-or-no question a call, three votes, on Claude Haiku 5.5 with `ANTHROPIC_API_KEY`: cents for a study. First you label 20 final messages yourself, blind, on the same kind of page as the replay's; a question the judge doesn't agree with you on at least 18 times in 20 is turned off.

Read ten runs in full, at random, before believing any number: each run's `session.jsonl` is in its folder under `.sandbox/eval/studies/<study>/runs/`.

## The report

```bash
bun dev/eval/report.ts --study first --probe .sandbox/eval/probes/run-<when> --replay .sandbox/eval/replay/<when>
```

One page, `.sandbox/eval/studies/<study>/report.html`: the claim and its pass marks as set before the runs, the verdict in a line ("Held on 5 of 5 moments; no harm on the plain tasks."), then each moment's four arms as counts out of the runs, as dots, with the probe's prediction beside the full runs' result; pooled counts and Fisher's test; the judged questions; no harm on the plain tasks; the twins; each line's fires, precision, lift, specificity against the mirror and what to do with it; and tokens, turns, time and spend by arm. Counts, not percentages, except lift in points.

The pass marks, unless the study says others: at each moment, the persona does your action in at least 6 of 8 runs, the mirror in at most 2, the placebo within 2 of none; pooled, persona against none and against the mirror each below p = 0.01; on plain tasks, the persona within 2 runs of none at no more than 20% more tokens; on the twins, persona beats none on at least four of five moments; and the probe is trusted for tuning where its lift has the runs' sign and is within 25 points.

## Its tests

```bash
cargo build -p kelve && bun test ./dev/eval/test
```

They use only made-up sessions, the example persona and task, a stand-in for Claude Code (`dev/eval/test/stand-ins/claude.ts`, which runs the hooks its settings name and plays a scripted session) and one for the API. No model is called and nothing is spent. The stand-in refuses to run without `CLAUDE_CONFIG_DIR`, so a test never touches a real Claude Code folder.
