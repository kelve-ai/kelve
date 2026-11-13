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
sound fails the build, with a sentence saying why.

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
| `endings` | `{ if, line }`: what the person who asked says at the end; the first that holds. The last has no `if` |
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

A task that teaches the language has `lessons`, in order. Each adds its `comments` to the file
(each starting with `#`) once the one before is done, and is done when everything in `done` holds,
in any wording:

```json
{ "comments": ["# Not sure what Sam means? Ask: ask Sam: …"], "done": { "step": "ask" } }
```

| `done` | Holds when |
|---|---|
| `step` | the flow has a step of that verb |
| `block` | the flow has a block with that keyword |
| `reason` | a step has a reason: after a `#`, or "because …" |
| `met` | the last run met that happening |
| `end` | the last run reached its end |

`core::world::lessons_done` says how many are done.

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
