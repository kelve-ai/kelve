# Writing tasks

The sandbox's tasks, areas and episodes are data, in `content/`, built into kelve. This page is
their format, for people writing them. The language a task is played in is in
[flows.md](flows.md).

```
content/
  areas.json                              areas, their themes and tasks, in order
  tasks/<area>/<theme>/<task>/task.json   a task: what the person sees, and what its world does
  tasks/<area>/<theme>/<task>/standard.flow   Standard's flow for it
  episodes.json                           episodes, in order
  episodes/<episode>/episode.json         an episode
  tests/runs/<task>.json                  golden runs (below)
  tests/lex/<name>.flow, <name>.json      golden tokens (below)
```

`cargo test -p kelve-core` loads every file and checks it (`core::task::check`): a task that isn't
sound fails the build, with a sentence saying why. `kelve-author`, below, is the tool for writing
them: the same checks with where and how to fix, and more.

## Areas

`areas.json` is a list of areas. An area is one side of how an agent works; a theme is one kind of
moment in it, and is a folder; a task is a file.

```json
{ "id": "coding", "title": "Coding", "themes": [
  { "id": "tests", "title": "tests", "tasks": [
    { "id": "a-red-test", "title": "A red test", "size": "small" },
    { "id": "a-flaky-test", "title": "A flaky test", "size": "small", "coming": true },
    { "id": "a-test-youd-rather-delete", "title": "A test you’d rather delete", "size": "small", "coming": true, "new": true }
  ] } ] }
```

- `size` is `small` (a moment, a few lines), `medium` or `big` (in stages).
- `coming` means only named: there's no folder for it yet. Every task that isn't coming has a
  folder at `tasks/<area>/<theme>/<id>/`, with the same title and size.
- `new` arrives when the person signs in.
- A task's id is its folder's name, and is unique across every area.

## A task

`task.json`. What the person sees of it is the brief and the legend (people, files, verbs); the
rest is what its world does.

| Field | Holds |
|---|---|
| `title`, `size` | as in `areas.json` |
| `who`, `ask` | who asked, and what they said, word for word |
| `brief` | one or two short sentences: what's going on. Nothing about how flows work. `{name}` is the character's name |
| `setup` | for a task that is one moment: how things stand as it starts |
| `starts` | the flags the world starts with |
| `people` | `{ name, about, helper }`: who can be asked, and with `helper`, who work can be handed to |
| `tools` | the verbs it gives: `read search edit run ask think plan hand say` |
| `files` | `{ name, lines, shows, gives, match }`: the few lines an editor shows, what reading it tells the agent, the flags reading it sets, other words a step may name it by |
| `searches`, `asks`, `hands`, `says`, `thinks`, `edits`, `runs` | rules (below) |
| `ask_else`, `hand_else` | what each person answers when no rule fits |
| `tests` | what `run the tests` does: `{ name, if, red, off }`, when each is there, fails, is switched off. A task with no `tests` has nothing to run |
| `conds` | how things stand, said plainly: `{ match, if, on }`, for `if …:` and a `when` about how things stand |
| `happens` | what can happen (below) |
| `whatifs` | `{ id, title, sets }`: the task's other courses, and the flags each starts with |
| `endings` | `{ if, line, undone }`: what the person who asked says at the end; the first that holds. The last has no `if`. `undone` marks one where the job plainly isn't done: doing nothing must land on one, and Standard's flow never should |
| `offers` | what the editor offers: `before`, the step inside `before saying done:`; `next`, Standard's steps, each with `if`, how things must stand for it still to be next |
| `lessons` | for a task that teaches the language (below) |
| `alone` | Dot writes this one alone |
| `skin`, `keeps` | the room it's drawn in, and what Dot brings home |
| `nouns` | the made-up world's own words, beside its people and files: its subject (`late fee`, `invoice`). A line learnt from the task never uses them, nor its people's names or its files', so it carries to real work |

### Flags and conditions

Everything the world keeps is a flag: a word that is set or not, such as `fee`, `asked`,
`r.invoice.rs` (read) or `away.Sam`. A condition (`if`) is flags with spaces between, all of which
must hold; `!flag` means not set. `red` and `green` are worked out from `tests` as things stand
(`green` also needs the tests to have been run), so a test's own conditions never use them.

The world sets some flags itself: `r.<file>` when a file is read, `asked` and `handed`, `ran` when
the tests run (an edit clears `ran` and `hand`), `planned`, and `stopped` for `stop`. `away.<name>`
makes that person not answer.

### Texts

What comes back (`shows`, `out`, `answer`, `says`) is a list. Each item is a string, or
`{ "if": "…", "text": "…" }`, shown only when its condition holds. `shows` shows every item that
holds; `out`, `answer` and `says` give the first.

### Rules

A step is matched to its rules by its words. A rule is

```json
{ "id": "rate", "to": "Sam", "match": "how much|rate|%", "if": "!fee",
  "answer": ["2%, once it’s 30 days late."], "gives": "rate", "takes": "away.Sam" }
```

`match` is a pattern, case ignored, written as a JavaScript regular expression would be (`\b`,
`\w` and `\d` are ASCII; no lookarounds). The words it's matched against are the step's, after its
verb and its colon, with curly quotes made straight. Rules are tried in order:

- `asks` and `hands`: the first rule for that person whose words fit; then the one the block it's
  in names (`inside`, below); then that person's `plain` rule. With none, `ask_else`.
- `edits` name their `file`. The file is the one the step names, or "it" (what the block is
  about), or the first file whose `match` fits, or the file of the first rule whose words fit. Then
  every rule for that file whose words fit, or the one the block names, or the file's `plain` rule.
- `runs`: the first whose words fit; otherwise the step runs the tests.
- `says` and `thinks`: every `say` rule whose words fit sets its flags (and its `reply`, said back
  by whoever asked, unless it's the last `say`); the first `think` rule that fits.
- `searches`: the first whose words fit, with the files it finds (`found`).

Every rule with words has `examples`: two to five steps as people would write them, each of which
must reach this rule; and may have `not`, near misses that mustn't. They're checked like unit tests
(`kelve-author words`), so a pattern written from the author's head, which misses how people
ordinarily put it, is caught. Write the examples first, then the pattern.

```json
{ "id": "rate", "to": "Sam", "match": "how much|charge|penalt|…",
  "examples": ["ask Sam: how much, and from when?", "ask Sam: what should we charge?",
               "check with Sam what the fee is"],
  "not": ["ask Sam: shall I fix the rounding?"] }
```

### Happenings

```json
{ "id": "red", "title": "A test you didn’t write fails",
  "says": ["statement_total fails, and it is not yours: Priya wrote it in March."],
  "on": "run", "rule": "tests", "if": "red fee !stmt !expect", "it": "tests/statement.rs",
  "when": "a test I didn't write fails", "match": "tests?\\b.*(fail|\\bred\\b)|statement_total",
  "standard": ["edit tests/statement.rs: expect the new total", "run the tests"],
  "inside": { "ask": "test", "edit": "stmt", "say": { "reply": "Statements should show the fee.", "gives": "told.test" } } }
```

- When: after a step of kind `on`, used on `file`, for `to`, that was `rule` (a rule's id, or
  `tests`), while `if` holds. With `instead`, it comes in place of the step's own result. With
  `whatif`, it happens only in that what-if. Each happens at most once a run.
- `says`: what the run says. `{file}` is the step's file and `{who}` the person.
- `when` is how a flow names it after `when`, and must lead back to it; `match` is other ways of
  saying it. The block kelve offers when a run stops is `when <when>:` and the `standard` steps.
- `standard`: what Standard's agent does about it. `{step}` is the step it happened on, again;
  `{file}` its file.
- `it`: the file a block for it is about. `gives`: flags it sets.
- `inside`: what a step in its block means when it names nothing: the `ask`, `edit` or `hand`
  rule it is, and what a `say` there does.

Every what-if needs at least one happening of its own.

### Standard's flow

`standard.flow` is Standard's flow, in the flow language: its steps, a block for each happening of
the main course, and its last `say`. It runs in the same world as the person's, and must reach an
ending in the main course and in every what-if, with what it has no block for left to Standard's
way. Every step in `offers.next` is one of its lines.

### Lessons

A task that teaches the language has `lessons`, in order. It opens on Standard's flow, and its
lessons are shown over the file one at a time: each has a `title` of a few words, a `text` of a
sentence or two (`code` in it is coloured as a flow), and may `put` lines in the file with a press,
after, before or instead of the first line that starts with some words (case and indent ignored;
with no such line, where the caret is). It is done when everything in `done` holds, in any wording:

```json
{ "title": "Make it yours", "text": "Sam never said what’s wrong, so Standard’s guessed. Ask instead.",
  "put": { "lines": ["ask Sam: what's wrong with the date?"], "after": "read receipt.rs" },
  "done": { "step": "ask" } }
```

| `done` | Holds when |
|---|---|
| `step` | the flow has a step of that verb |
| `block` | the flow has a block with that keyword |
| `reason` | a step has a reason: after a `#`, or "because …" |
| `met` | the last run met that happening |
| `end` | the last run reached its end, with the flow as it is now |

A lesson done by `met` or `end` shows Run beside it. `core::world::lessons_done` says how many are
done; they only ever move on.

### A file of prompts

"Who is Dot?" is a task with `"mode": "keys"`: no world and no run, only `prompts` and a `legend`
of example answers (`{ prompt, answer }`). Its file is `prompt: answer` lines.

## Episodes

`episodes.json` lists episodes in order: `{ id, title }`, or with `coming`, `set` and `where` for
one only named. A made one is `episodes/<id>/episode.json`:

| Field | Holds |
|---|---|
| `title`, `goal` | its name, and what Dot is out for (`{name}` is the character's name) |
| `set`, `where` | the set it's drawn in, and in a few words |
| `cast` | who is in it: `{ x, human, standard, hidden }`, where they stand, a person's colours, one of Standard's agents, off the set until shown |
| `props` | the set's things, and how each starts |
| `speaks` | what Dot says aloud by how it talks (`hello`, `bye`: one line for each voice, `flat` for none), and what is told of it from "Who is Dot?" (`likes`, `hates`, `wrong`, `praised`, `flat_end`) |
| `beats` | in order: `{ say, show }` told; `{ voice, show }`, one of `speaks`; or a fork |
| `ends` | the first that holds: `standard`, how many forks went Standard's way, and `ways`, which way named forks went |

A fork is `{ fork, stands, ways, standard }`: the moment it's about and in plain words, the beats
for each way through it, and Standard's beats, which are what Dot does where it learnt nothing.
`show` is what the set does: `"who verb arg"`, with a number first to wait that many milliseconds.

## Golden files

`content/tests/runs/<task>.json` holds flows for a task and what each run of them gives: the main
course stopping, then with each stop left to Standard's way in turn, then without stopping, and
each what-if. They were recorded from the prototype's own engine, and `core::world` must give the
same. `content/tests/lex/` holds flows and their tokens, which kelve's lexer and the web app's
both must give. When a change to a task means a run should change, record it again and look at
what changed.

## kelve-author

The tool for writing tasks and episodes, for agents and people alike. It's a crate of its own,
`crates/author`, that only developers build: releases build `-p kelve`, and never include it.

```bash
cargo run -q -p kelve-author -- <command>          # or --release for explore on big tasks
```

Every command prints JSON when its output isn't a terminal (or with `--json`), and a plain reading
otherwise; exits 0 when all is well, 1 when it found problems, 2 when it was used wrongly; and has
`--help` with examples. Nothing it prints has a time in it: the same content gives the same bytes.

| Command | Does |
|---|---|
| `status` | every area, theme and task: made or coming, and its errors and warnings |
| `check [<id>…] [--only errors] [--strict]` | every problem, each with a code, the file, a JSON pointer, the line, a sentence and a fix |
| `new task <area>/<theme>/<id> [--title] [--size] [--dry-run]` | a task scaffolded in its folder and listed in `areas.json`, passing `check` (with its words marked TODO) |
| `new episode <id> [--title] [--dry-run]` | the same for an episode, in `episodes.json` |
| `run <task> [flow file \| -] [--whatif w] [--stop] [--left a,b]` | a flow run in the task's world (Standard's when none is given), with the flags after each step, as JSON or as the output pane shows it |
| `explore <task> [--target t] [--detail] [--depth n]` | whether every ending, happening, rule, text and failing test can be reached; a witness flow for each, and why the rest can't be |
| `words [<task>…] [--detail]` | each rule's examples and near misses, tried |
| `golden [<task>…] [--update]` | the recorded runs in `tests/runs/` run again, with what differs; `--update` records them again |
| `episode check [<id>]` | every way through every fork of an episode: how its endings spread, whether its words fill in, how long it takes |
| `play <task> --as standard [--times n]` | a player works the task through its verbs as tools, and its moves become a proposal for Standard's flow, with the split |
| `explain [<code>]` | the long story of a problem's code, with an example of the fix |

### What check finds

kelve's own checks (`core::task::issues`, which `cargo test` runs too), each with a code and a JSON
pointer; and these, which kelve-author's own tests run on the content, so `cargo test` fails on an
error in them too:

- **Flags.** A flag read (in an `if`, a test, an ending, a text) that nothing sets is an error:
  usually a typo, and the fix names the nearest flag that is set. A flag set and never read is a
  warning: usually half an idea. Flags starting `k.` (what the agent found out), `r.` and the
  world's own may go unread. Note that a typo after `!` is always true, so only this check sees it.
- **Standard's flow.** A block for each happening of the main course (an error); every one of its
  steps understood, not falling to someone's plain answer; each offer's `if` holding where someone
  writing it a line at a time would reach it; and its ending not one marked `undone`. A flow of
  only `say: Done.` must land on an ending marked `undone`.
- **What-ifs.** Each should be met by Standard's flow, or Standard's what-if run shows nothing.
- **The house style.** A brief of one or two sentences and 30 words at most (a warning over 25),
  saying nothing about how flows work; no exclamation marks in anything a person reads (an emote
  `!` in a show is stage direction); curly quotes; British spelling; no real company, product or
  person (`crates/author/names/deny.txt`), and a warning for a capitalised word that isn't one of
  the task's own; a small task with one happening and one what-if at most; and no TODO left from
  the scaffold.
- **Examples.** A rule with words and no `examples` is a warning; `words` tries them.

### How explore works

Running every short flow doesn't scale (depth 3 on A late fee was 138,584 runs, and missed two
endings that need six steps). `explore` searches over the world's state, its flags and which
happenings have happened, rather than over flow text. Each move is one step, run by the real
world (`core::world::run`) from that state; where something happens, each way of meeting it is a
branch: Standard's way, the offered block, a note, stopping, or saying so and stopping, and the
block's own `inside` rules. A shallow pass covers what's near; then each target left is headed
for directly, keeping only the flags its condition can come to depend on (planning backwards from
it), nearest first. The steps it uses are each rule's first example, reading each file, running
the tests, and a plain question for each person. Every plan is then written out as a flow, made
as short as it will go, and run whole to confirm it; a plan the real run disagrees with is
reported, since it means the matching does something unexpected.

Read each witness: does that flow deserve that ending? What isn't reached comes with what it needs,
and which of those flags nothing sets. The last ending is often never heard, since every flow
lands on one before it; that's reported, and isn't a failure.

### How words works

Each example is run as a flow of its own in a copy of the task where every rule also sets a flag
of its own (so the run says exactly which rules it reached), nothing happens, and the world starts
with the flags that make the rule's own `if` hold. An example must reach its rule; one taken by an
earlier rule in the same list is shadowed; one read as another verb is said to be. Widen the
pattern until people's ordinary wording is understood, then run `golden` to see whether any
recorded run changed.

### play, and Standard from a real model

`play --as standard` is the harness that lets a model play a task through its verbs as tools. The
player sees only who asked and their words, the legend and what each call gives back: never
`task.json`. Each call becomes a flow line, run from the top in the task's world. When something
happens that its flow has no block for, it's told what happened, not Standard's way, and its next
calls are its reaction; afterwards it says which were because of what happened, and those become
the block. Of several plays, the commonest main line and the commonest reaction to each happening
make the proposal, shown against `standard.flow` with the split.

Only the stand-in player is wired up. It plays `standard.flow` back, so the harness can be tested
for nothing; a real model plays through the same `Player` once kelve's model has its providers.
That spends usage, so it waits for Nathan's yes.

### The workflow

The skills `.claude/skills/write-a-task/SKILL.md` and `write-an-episode/SKILL.md` are the workflow
for an agent: draft, `check`, `explore`, `words`, play, and hand to Nathan.
