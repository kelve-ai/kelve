---
name: write-a-task
description: Write or change one of kelve's own sandbox tasks in content/ (a task file with a world), checked with kelve-author. Use when asked to draft, fix or extend a built-in task, its rules and their examples, its happenings, its what-ifs or Standard Co.'s flow. For a task of the person's own, `kelve task guide` is the guide.
---

# Writing a task

A task is a small made-up situation and a starting flow; kelve's own have a world a person plays
by writing a flow, whose rules decide what each step gives back. Nothing in it says whether a
flow is right. A task that "works" in the author's head can still fail people quietly: their
ordinary wording isn't understood, something can't be reached, or Standard Co. is a straw man.
kelve-author finds those. Use it at every step, and act on what it says.

Read first: `docs/tasks.md` (the format, and kelve-author's section), `docs/flows.md` (the
language), and the tasks made (`content/tasks/…`). Then see what's made:

```bash
cargo run -q -p kelve-author -- status
```

Every command prints JSON when piped (or with `--json`), exits 0 when all is well, 1 when it
found problems and 2 when it was used wrongly. `kelve-author explain <code>` tells the long story
of any problem's code. For `explore` on a big task, `cargo run -q --release -p kelve-author --`
is ten times faster.

## 1. Scaffold

```bash
kelve-author new task "<folder>/<id>" --title "…" --size small --dry-run
kelve-author new task "<folder>/<id>" --title "…" --size small
```

It writes the task's file, `content/tasks/<folder>/<id>.json`, and lists it in `sandbox.json`
after the last task in its folder. It already passes `check`; its words are TODOs, which `check`
warns of until they're written. Run twice, it changes nothing.

## 2. Draft

In this order:

1. **The situation**: a few short sentences: what's going on. Nothing about how flows work.
   British English, no exclamation marks, curly quotes.
2. **People and files**: who can be asked (and who is a helper, in the world's `helpers`), the
   files, a few lines each, and in the world what reading each tells (`shows`), with the flags
   it sets (`gives`).
3. **Moments**: the moments of kelve's vocabulary it brings up, each with its temptation.
4. **Rules, examples first.** For each thing a person might do, write two to five `examples`:
   steps as people would ordinarily write them, with the verb (`ask Sam: what should we charge?`,
   `check with Sam what the fee is`, `edit invoice.rs: add the late fee`). Then write the
   `match` pattern that takes them all, and `not` for near misses. Plain answers (`plain: true`)
   catch what no pattern takes.
5. **Happenings and what-ifs**: what can happen, on which step, and what Standard Co.'s agent
   does about it. Every what-if needs a happening of its own. A small task has one happening and
   one what-if at most.

Never name a real company, product, person or place; never write
an exclamation mark in anything a person reads.

## 3. Check until it's sound

```bash
kelve-author check <id> --json
```

Fix every error by its `fix` field: each has a `code`, a `file`, a JSON pointer (`at`) and a
`line`. Read the warnings, and fix those that are right; if one is wrong, say so to Nathan rather
than working round it. Never silence a check.

## 4. Explore

```bash
kelve-author explore <id>
```

Every happening, rule, text and failing test should be reached, each with a witness flow. Read
each witness and ask: is that how someone would reach it? What isn't reached comes with what it
needs and which flags nothing sets. "Planned, but the run disagrees" means the matching does
something you didn't expect: run the witness (`kelve-author run <id> witness.flow`) and look.
`--target rule:asks/what` explores one; `--detail` shows every witness.

## 5. Words

```bash
kelve-author words <id>
```

Every example must reach its rule. A miss says what the step reached instead (or nothing, and
what the person said back): widen the pattern, or narrow the rule that took it. Then think of
more ordinary ways of saying each thing, as different people would (terse, chatty, unsure, a
question, a command), and add those that matter as examples. A person who asks a sensible
question and is told "I'll leave that with you" learns the sandbox doesn't listen.

After widening patterns, run `kelve-author golden` to see whether a recorded run changed; if it
should, `kelve-author golden <id> --update`, and read what changed.

## 6. Standard Co.'s flow

Never write Standard Co.'s flow (the task's `flow`) from what you know of the task: you've read
its world, so you'll write either a paragon or a straw man. Until it's played, write a placeholder (the scaffold's,
or a plain flow a standard agent would write without thinking twice) and say it is one.

`kelve-author play <id> --as standard` is the harness that has a fresh model play the task
through its verbs, seeing only the ask, the legend and what comes back. Only its stand-in is
wired up today (it plays the task's `flow` back). Playing with a real model spends usage: ask
Nathan first, always.

`check` says when Standard Co.'s flow has no block for a happening of the main course, or
doesn't reach its end.

## 7. Hand it to Nathan

He judges by playing. Run every check in `AGENTS.md`, then show him the task in kelve, with what
`check`, `explore` and `words` said, the witnesses that surprised you, and anything you weren't
sure of. Commit only when he asks.
