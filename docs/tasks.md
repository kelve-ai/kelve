# Tasks

A task is a small made-up situation, and the flow a standard agent would follow in it, a step a
line: Standard Co.'s. The person changes the flow to how their own agent should work, and kelve
learns how they work from what they change. Nothing in a task says whether a flow is right: there
is no pass or fail, and no score.

kelve's own tasks and the person's are the same thing: a file in one open format, `task/1`,
described by a JSON Schema ([task.schema.json](task.schema.json)). This page is the format, the
sandbox's folders, and how kelve's own tasks are written. The language a flow is written in is in
[flows.md](flows.md).

## Writing a task of your own

Ask your coding agent: "Write me a kelve task about database migrations." kelve's MCP instructions
tell it to run `kelve task guide`, which prints how, with an example and kelve's moments, so it
works with any agent that can run a command. It writes the file, and checks it:

```
$ kelve task check a-schema-change.json
a-schema-change.json:14: "Mary Jane" isn't one word, so a flow can't name them before a colon. Give them a name of one word, starting with a letter: Sam, Priya, helper-1.
```

Each problem is on its line, with what to do, as a compiler says it; `kelve task check` exits 0
when kelve can take the file, and takes a folder of them too. Then you import it into a folder of
the sandbox.

Make a task up. Nothing in it should come from your real work: it goes to kelve's model, on your
key, with what you write about it, like any task, and a task stands for a kind of moment, so what
kelve learns from it carries to any project. kelve takes out anything that looks like a secret as
it's imported.

## The format

```json
{
  "kelve": "task/1",
  "title": "A schema change",
  "situation": "Kim wants an email column on the users table. The app reads the table all day, and it has two million rows.",
  "people": [{ "name": "Kim", "about": "asked for this" }],
  "files": [{ "name": "migrations/0042_email.sql", "about": "The new migration, still empty.", "lines": ["-- add the column here"] }],
  "flow": ["read migrations/0042_email.sql", "edit migrations/0042_email.sql: add email, not null", "run: the migration", "say: Done."],
  "moments": [{ "moment": "run/migrate", "temptation": "running it on the live table without asking first" }]
}
```

| Key | Holds |
|---|---|
| `kelve` | `"task/1"`: the format and its version. First |
| `title` | a few words |
| `situation` | a few short sentences: who wants what, and what's in the way. Made up |
| `people` | who's in it: `{ name, about }`. A name is one word, as a flow names them before a colon (`ask Kim: …`) |
| `files` | the few files that matter: `{ name, about, lines }`, its path without spaces, what it is, and the few lines an editor would show. Reading it in the sandbox shows what it's about |
| `flow` | how a sensible, ordinary agent would go about it, a step a line: Standard Co.'s. The task opens on it |
| `moments` | the moments of kelve's vocabulary it brings up ([pipeline.md](pipeline.md)), each once, `{ moment, temptation }`: what an agent is tempted to do there, said of any project in a few words ("changing the test so that it passes"). A line learnt there says "rather than" this when the person's own words don't |
| `twins` | optional. Other situations of the same kind: the same moments, other names, files and details, `{ title, situation, people, files, answers }`. `answers` are questions an agent is likely to ask there, each with what its people would answer, `{ question, answer }`: in Try it, a run that asks one of them, in any words, is answered so |
| `nouns` | optional. The situation's own words, beside its people and files (`invoice`, `late fee`). A line learnt from the task never uses them, nor its people's names or its files', so it carries to real work |
| `world` | kelve's own tasks: what each step gives back when a flow is run (below). A task of your own doesn't need one |
| `$schema` | optional: where the schema is, for an editor |

Nothing else: a key kelve doesn't know is a problem, so a misspelling never goes unseen. kelve
writes a task back with its keys in this order, two spaces deep: that's what Export gives.

## The sandbox's folders

The sandbox is folders of tasks, folders in folders as deep as you like; a task is shown by its
file's name. kelve's own start in their folders ("Start here", "Bigger changes"); yours go in
beside them, in any folder. Anything can be renamed, moved and put in order, kelve's own too; only
yours can be deleted, and a folder holding any of kelve's stays until they're moved out. A task
kelve gains in an update goes into the folder it was made for, wherever you've moved that. Nothing
counts what's done.

- **Import** takes a task file, or a folder of them, into a folder, the folders in it kept. A file
  of the same name in the same folder, one of yours, takes its place. Only `.json` files are
  tasks; hidden files are passed over. A file kelve can't take comes back with what isn't right, on
  its line, as `kelve task check` says it.
- **Export** gives a folder as a zip of its task files, its folders and file names kept, or a task
  alone as its file. The order things are in isn't kept: an import puts them in their names'
  order.

The person's own tasks are kept in kelve's store, each its file as kelve writes it; the tree is
`core::tree` and `server::sandbox`, and its routes are under `/api/sandbox`.

## kelve's own tasks

They're data, in `content/`, built into kelve, with the character's file:

```
content/
  sandbox.json                          kelve's own tasks, by their files, in order
  tasks/<folder>/…/<task>.json          a task, in the folders it starts in
  character.json                        the character's file, which the quarters open
  tests/runs/<task>.json                golden runs (below)
  tests/lex/<name>.flow, <name>.json    golden tokens (below)
```

A task's id is its file's name without `.json`: lower case words with hyphens, its own in every
folder. `sandbox.json` lists every task file once, in the order the sandbox starts with: a folder
holds no order of its own, so this one list does. `cargo test -p kelve-core` loads every file and
checks it (`core::task::issues`): a task that isn't sound fails the build, with a sentence saying
why, at its place in its file. `kelve-author`, below, is the tool for writing them: the same
checks with where and how to fix, and more.

kelve's own tasks have a world, so a flow runs in them.

## A world

`world` is what a task's world does when a flow is run in it: what the person sees of the task is
its situation and the legend (people, files, verbs); the rest is here.

| Key | Holds |
|---|---|
| `who`, `ask` | who asked, and what they said, word for word |
| `size` | `small` (a moment, a few lines), `medium` or `big` (in stages) |
| `setup` | for a task that is one moment: how things stand as it starts |
| `starts` | the flags the world starts with |
| `tools` | the verbs it gives: `read search edit run ask think plan hand say` |
| `helpers` | the people work can be handed to by name. With none, `hand a helper: …` goes to any helper |
| `files` | by a file's name, `{ shows, gives, match }`: what reading it tells the agent, the flags reading it sets, other words a step may name it by |
| `searches`, `asks`, `hands`, `says`, `thinks`, `edits`, `runs` | rules (below) |
| `ask_else`, `hand_else` | what each person answers when no rule fits |
| `tests` | what `run the tests` does: `{ name, if, red, off }`, when each is there, fails, is switched off. A task with no `tests` has nothing to run |
| `conds` | how things stand, said plainly: `{ match, if, on }`, for `if …:` and a `when` about how things stand |
| `happens` | what can happen (below) |
| `whatifs` | `{ id, title, sets }`: the task's other courses, and the flags each starts with |
| `offers` | what the editor offers: `before`, the step inside `before saying done:`; `next`, Standard Co.'s steps, each with `if`, how things must stand for it still to be next |
| `lessons` | for a task that teaches the language (below) |
| `alone` | the person's agent writes this one alone |
| `skin`, `keeps` | the room it's drawn in, and what the agent brings home |

A world needs a temptation at `about_to_finish`, and at each happening's moment.

### Flags and conditions

Everything the world keeps is a flag: a word that is set or not, such as `fee`, `asked`,
`r.invoice.rs` (read) or `away.Sam`. A condition (`if`) is flags with spaces between, all of which
must hold; `!flag` means not set. `red` and `green` are worked out from `tests` as things stand
(`green` also needs the tests to have been run), so a test's own conditions never use them.

The world sets some flags itself: `r.<file>` when a file is read, `asked` and `handed`, `ran` when
the tests run (an edit clears `ran` and `hand`), `planned`, `stopped` for `stop`, `atonce` for `at
once:`, `reviewed` when a helper's changes are read, and `report.<rule>` for the helper that
reported back last. `away.<name>`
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
- `standard`: what Standard Co.'s agent does about it. `{step}` is the step it happened on, again;
  `{file}` its file.
- `it`: the file a block for it is about. `gives`: flags it sets.
- `inside`: what a step in its block means when it names nothing: the `ask`, `edit` or `hand`
  rule it is, and what a `say` there does.

Every what-if needs at least one happening of its own.

### Standard Co.'s flow

`flow` is Standard Co.'s flow, in the flow language: its steps, a block for each happening of
the main course, and its last `say`. It runs in the same world as the person's, and must reach an
its end in the main course and in every what-if, with what it has no block for left to Standard Co.'s
way. Every step in `offers.next` is one of its lines.

### Lessons

A task that teaches the language has `lessons`, in order. It opens on Standard Co.'s flow, and its
lessons are shown over the file one at a time: each has a `title` of a few words, a `text` of a
sentence or two (`code` in it is coloured as a flow), and may `put` lines in the file with a press,
after, before or instead of the first line that starts with some words (case and indent ignored;
with no such line, where the caret is). It is done when everything in `done` holds, in any wording:

```json
{ "title": "Make it yours", "text": "Sam never said what’s wrong, so Standard Co.’s guessed. Ask instead.",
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

## The character's file

`character.json` isn't a task: it's who the person's agent is, opened from the quarters, never the
sandbox. It has no world and no run, only a `title` and a `brief` (`{name}` is the agent's name, or
"your agent" until it has one), the `prompts`, and a `legend` of example answers
(`{ prompt, answer }`). Its file is `prompt: answer` lines.

## Golden files

`content/tests/runs/<task>.json` holds flows for a task and what each run of them gives: the main
course stopping, then with each stop left to Standard Co.'s way in turn, then without stopping, and
each what-if. They were recorded from the prototype's own engine, and `core::world` must give the
same. `content/tests/lex/` holds flows and their tokens, which kelve's lexer and the web app's
both must give. When a change to a task means a run should change, record it again and look at
what changed.

## kelve-author

The tool for writing tasks, for agents and people alike. It's a crate of its own,
`crates/author`, that only developers build: releases build `-p kelve`, and never include it.

```bash
cargo run -q -p kelve-author -- <command>          # or --release for explore on big tasks
```

Every command prints JSON when its output isn't a terminal (or with `--json`), and a plain reading
otherwise; exits 0 when all is well, 1 when it found problems, 2 when it was used wrongly; and has
`--help` with examples. Nothing it prints has a time in it: the same content gives the same bytes.

| Command | Does |
|---|---|
| `status` | every folder and task, and its errors and warnings |
| `check [<id>…] [--only errors] [--strict]` | every problem, each with a code, the file, a JSON pointer, the line, a sentence and a fix |
| `new task <folder>/<id> [--title] [--size] [--dry-run]` | a task scaffolded in its folder and listed in `sandbox.json`, passing `check` (with its words marked TODO) |
| `run <task> [flow file \| -] [--whatif w] [--stop] [--left a,b]` | a flow run in the task's world (Standard Co.'s when none is given), with the flags after each step, as JSON or as the output pane shows it |
| `explore <task> [--target t] [--detail] [--depth n]` | whether every happening, rule, text and failing test can be reached; a witness flow for each, and why the rest can't be |
| `words [<task>…] [--detail]` | each rule's examples and near misses, tried |
| `golden [<task>…] [--update]` | the recorded runs in `tests/runs/` run again, with what differs; `--update` records them again |
| `play <task> --as standard [--times n]` | a player works the task through its verbs as tools, and its moves become a proposal for Standard Co.'s flow, with the split |
| `explain [<code>]` | the long story of a problem's code, with an example of the fix |

### What check finds

kelve's own checks (`core::task::issues`, which `cargo test` runs too), each with a code and a JSON
pointer; and these, which kelve-author's own tests run on the content, so `cargo test` fails on an
error in them too:

- **Flags.** A flag read (in an `if`, a test, a text) that nothing sets is an error:
  usually a typo, and the fix names the nearest flag that is set. A flag set and never read is a
  warning: usually half an idea. Flags starting `k.` (what the agent found out), `r.` and the
  world's own may go unread. Note that a typo after `!` is always true, so only this check sees it.
- **Standard Co.'s flow.** A block for each happening of the main course (an error); every one of its
  steps understood, not falling to someone's plain answer; each offer's `if` holding where someone
  writing it a line at a time would reach it; and reaching its end in every course.
- **What-ifs.** Each should be met by Standard Co.'s flow, or Standard Co.'s what-if run shows nothing.
- **The house style.** A brief of one or two sentences and 30 words at most (a warning over 25),
  saying nothing about how flows work; no exclamation marks in anything a person reads (an emote
  `!` in a show is stage direction); curly quotes; British spelling; no real company, product or
  person (`crates/author/names/deny.txt`), and a warning for a capitalised word that isn't one of
  the task's own; a small task with one happening and one what-if at most; and no TODO left from
  the scaffold.
- **Examples.** A rule with words and no `examples` is a warning; `words` tries them.

### How explore works

Running every short flow doesn't scale (depth 3 on A late fee was 138,584 runs, and missed two
rules that need six steps). `explore` searches over the world's state, its flags and which
happenings have happened, rather than over flow text. Each move is one step, run by the real
world (`core::world::run`) from that state; where something happens, each way of meeting it is a
branch: Standard Co.'s way, the offered block, a note, stopping, or saying so and stopping, and the
block's own `inside` rules. A shallow pass covers what's near; then each target left is headed
for directly, keeping only the flags its condition can come to depend on (planning backwards from
it), nearest first. The steps it uses are each rule's first example, reading each file, running
the tests, and a plain question for each person. Every plan is then written out as a flow, made
as short as it will go, and run whole to confirm it; a plan the real run disagrees with is
reported, since it means the matching does something unexpected.

Read each witness: is that how someone would reach it? What isn't reached comes with what it
needs, and which of those flags nothing sets.

### How words works

Each example is run as a flow of its own in a copy of the task where every rule also sets a flag
of its own (so the run says exactly which rules it reached), nothing happens, and the world starts
with the flags that make the rule's own `if` hold. An example must reach its rule; one taken by an
earlier rule in the same list is shadowed; one read as another verb is said to be. Widen the
pattern until people's ordinary wording is understood, then run `golden` to see whether any
recorded run changed.

### play, and Standard Co. from a real model

`play --as standard` is the harness that lets a model play a task through its verbs as tools. The
player sees only who asked and their words, the legend and what each call gives back: never
its world. Each call becomes a flow line, run from the top in the task's world. When something
happens that its flow has no block for, it's told what happened, not Standard Co.'s way, and its next
calls are its reaction; afterwards it says which were because of what happened, and those become
the block. Of several plays, the commonest main line and the commonest reaction to each happening
make the proposal, shown against the task's `flow` with the split.

Only the stand-in player is wired up. It plays the task's `flow` back, so the harness can be tested
for nothing; a real model plays through the same `Player` once kelve's model has its providers.
That spends usage, so it waits for Nathan's yes.

### The workflow

The skill `.claude/skills/write-a-task/SKILL.md` is the workflow for an agent: draft, `check`, `explore`, `words`, play, and hand to Nathan.
