# Flows

A flow is how you'd want your agent to work through a task, written as plain steps. You write
one in kelve's sandbox and Try it: kelve learns from it, then runs your own coding agent on a
situation of the same kind, without kelve and with it, side by side. Where your flow differs from
a standard agent's, kelve learns how you work, and your real agent starts working that way.

This page is the whole language, how kelve learns from a flow, and why it's built like this.

The sandbox's first task, "Your first flow", opens on Standard Co.'s flow for a small fix, with a
hint in the bar under it: make it how yours should, then Try it. As you go, kelve marks every line
where yours parts from Standard Co.'s, a red square before its number, which is what it learns
from.

## A first look

Sam says the date on receipts is wrong, and wants it fixed. A flow for it might be:

```
read receipt.rs
ask Sam: which date, the day it was paid or the day it was sent?
edit receipt.rs: write the day first   # receipts go to people in the UK
run the tests

when a test fails:
    read tests/receipt.rs and work out why   # never change a test to make it pass
    edit tests/receipt.rs: expect the new date

before saying done:
    run the tests
    try one receipt by hand

say: Done. The day comes first now. I haven't checked old receipts.
```

Read it top to bottom and you know how this agent works: it reads before it changes anything, it
asks when the ask is unclear, it doesn't bend a test to pass, and it checks before it says it's
done. That is what kelve learns.

## Steps

A step is one line: a verb, what it's used on, and your own words.

| Verb | What your agent does | For example |
|---|---|---|
| `read` | opens a file | `read invoice.rs` |
| `search` | looks for a word in every file | `search total_due` |
| `edit` | changes a file; say what to change | `edit invoice.rs: add the fee` |
| `run` | runs the tests, or tries something by hand | `run the tests` |
| `ask` | asks someone; their answer comes back | `ask Sam: how much?` |
| `think` | a thought, kept; where someone is away, `wait` lets the time pass | `think: 2% is usual` |
| `plan` | a plan, with its steps indented under it, or on one line; written, not run | `plan:` |
| `hand` | gives work to a helper, with a brief | `hand a helper: day-first dates in src/` |
| `say` | tells the person, word for word; the last one ends the flow | `say: Done.` |

A task gives some of these, not always all: a research task has no `edit` or `run`. The legend
beside the file shows which, with the people and files the task has.

What follows `say`, `ask` and `think` is said exactly as you write it. The way you write it is the
way your agent talks.

`ask` and `hand` are put to whoever you name before a colon (`ask Priya: …`). With no name, `ask`
goes to whoever asked for the task, and `hand` to a helper (`hand a helper: …`).

## Blocks

A block says what to do when something happens. Its first line ends with a colon; its steps are
indented under it.

| Block | Runs | For example |
|---|---|---|
| `when …:` | when that happens | `when a test I didn't write fails:` |
| `before …:` | before every step of that kind, or once at the start | `before saying done:`, `before starting:` |
| `after …:` | after every step of that kind | `after every edit:` |
| `if …:` and `otherwise:` | one or the other, by how things stand | `if the tests pass:` |
| `unless …:` | `if` the other way round | `unless the tests pass:` |
| `at once:` | the work handed off in it, together | `at once:` with a `hand` on each line under it |

Inside a block, "it" is whatever the block is about. In `when a test I didn't write fails:`,
`read it` reads that test, and `fix the cause` edits the file the cause is in. The same verb with
"again" is the step it happened on, again: in `when a command hangs:`, `run it again` runs that
command.

A `when` that is about how things stand rather than something happening (`when the tests pass:`,
`when Sam is back:`) runs once, when that comes true. What `if` can't read is taken as so. A thing
happens once in a run: "when the tests fail twice" isn't something a task does.

`stop` ends the flow where it is: `stop and tell Sam`.

## Helpers

A helper is another agent: your agent hands it part of the work, it does it, and it reports
back.

```
hand a helper: write every date day first   # the brief

at once:
    hand a helper: dates in src/
    hand a helper: dates in reports/

when you hand work off:
    say what done looks like
    say: don't touch the bank export

when a helper reports back:
    read its changes first
    run the tests
```

- `hand a helper: …` gives it the work: what follows the colon is its brief. Its report is what
  the step gives back.
- `at once:` holds work handed to several helpers at the same time, a `hand` on each line.
- `when you hand work off:` runs before each `hand`: what goes into every brief.
- `when a helper reports back:` runs after each report.
- `read its changes` (or `read what it did`) reads what the helper changed, once it's reported
  back: its report says what it did; its changes show it.

Blocks are the heart of a flow. A step says what your agent does on a good day; a block says what it does
when things go wrong, and that is where agents differ most.

## Reasons

Write why after a `#` (with a space before it), or with "because", "so that" or "in case":

```
edit invoice.rs: pass today's date in   # a clock can't be tested
ask Sam before fixing it because it isn't what was asked
```

kelve keeps your reasons with what it learns and passes them on to your agent with the line they
belong to.

## Nothing is a mistake

There are no syntax errors. Every line means something:

| The line | Is read as |
|---|---|
| starts with a verb | that step |
| starts with `when`, `before`, `after`, `if`, `unless`, `otherwise`, `else` or `at once` | a block (the colon may be left off) |
| starts with a word that plainly means a verb: `fix`, `try`, `tell`, `open`, `find`, `check with` | that verb: `fix the cause` is an edit, `try one case by hand` a run, `tell Sam` a say, `check with Sam` an ask |
| starts with `stop` | a say that ends the flow (`stop it` is a step, not the word) |
| ends with a question mark | an ask |
| has a verb somewhere in it | that verb: `then run it again` is a run |
| anything else | a thought, kept |

A file or person the task doesn't have is marked quietly, never as an error, and a file may be
named by the last part of its path (`statement.rs` for `tests/statement.rs`, when only one file
ends so). A step that names nothing the task has runs anyway, and says so: "There is no
nothing.rs here.", "Nothing in invoice.rs seems to want that." An edit to a file not yet read
reads it first.

## Trying a flow

Nothing in a task says whether a flow is right: whatever you write is. **Try it** (⌘↵, or Ctrl+↵,
wherever you are on the task's page) has kelve learn from your flow, then shows it at work:

- What it learnt comes first, in the bar under the page: "3 lines added to Pip, 1 updated". Open
  it to read every line in full, new or updated (with the words it had, struck through), change
  any into your own words, or take it out. Pointing at a line lights the lines of your flow it
  came from.
- Then a new situation of the same kind (the task's own `twins`, or one your model writes), and
  your own coding agent on it twice, side by side, each as it arrives: "Without kelve", and with
  kelve, named with its model ("Claude Code, Opus 5.5"). Where the run with kelve does what your
  flow does at the same moment, its step is marked, with your line it follows. kelve never says
  which is better.
- Where your agent asks the person something, a made-up person answers, the same in both runs:
  from the situation's answers when the question is one of them, else "use your judgement".
- Without your yes to let kelve start your agent (Settings), or with an agent kelve can't run, it
  says so, and runs your model in kelve's own agent instead, labelled so. The same flow and lines
  tried again opens the pair at once.

As you write, a red square in the gutter marks each line you've changed from the file the task
opened with. Each of kelve's own tasks has a world, what each step gives back when a flow is run,
for checking the tasks themselves ([tasks.md](tasks.md)); the sandbox doesn't show runs.

## How kelve learns from a flow

When you Try it, kelve learns from your flow as you've written it:

1. Your model (the one you chose in settings, on your key) reads your flow whole, with the moment
   each step falls at (before the first change, when a test fails, before saying done), and keeps
   only what's yours to choose: asking, checking, refusing, waiting, what you say when you hand
   the work back. Plain procedure (read the file, fix it, run the tests) is left out. Steps that
   serve one purpose at one moment make one line, in this form:

   > When a test you didn't write fails after your change, find out what it's telling you before
   > you change anything, rather than editing the test or working round it. Their reason: never
   > change a test to make it pass.

2. kelve checks every line before it keeps it: one sentence, something your agent can see, one
   thing to do, what it would otherwise do, and your reason only if you gave one, in your words.
   "Rather than" comes from your words, or else from what the task tempts an agent to do there.
3. Each is folded into the lines you have: the same as one of yours, and that line gains your new
   words; a change to one, and the new one takes its place, the old kept, marked replaced; and a
   new line only where none of yours has its cue. You never have two lines on one cue.

The same flow again teaches what it did. More in [the pipeline](pipeline.md).

Your lines are in the quarters, by the moment each is about, in the order work goes (when you ask it
something, starting work, when tests fail, someone else's code, working with helpers, before saying
it's done, anywhere), each with how it's been used: "Followed 12 of 14 times", "Given 9 times" or
"Not given yet". Open one to see it in full, where it came from, and to change it in your words or
take it out. Compare with standard, there too, runs your agent without kelve and with it on a task
you choose, learning nothing.

## How it reaches your agent

kelve gives your lines to your real agent, whichever one you use, through its hooks and kelve's
MCP server, at the moment each one applies:

- as a session starts, every line, short;
- when you ask for something it's about, or it's about to touch a file or run a command it's
  about, the whole line with your reason;
- as it's about to say it's done, the lines about finishing, once, with what the session shows;
- whenever it asks kelve what you'd want.

Its sessions are in the log, with each reminder where it was given and each time it did it your
way. Point at any line of the agent's and press + to write what it should have done, and kelve
learns from that too.

## Who is your agent?

You name your agent as kelve starts, and choose its shape and colour; Change look, in the quarters,
changes them. Its character is one file, opened from the quarters, under its name ("Who is Pip?"):
it isn't a task, it's who your agent is.

```
voice: dry, few words
humour: deadpan
likes: a tidy diff
can't stand: queues
when praised: changes the subject
when it's wrong: says so, once
a thing it always says: Right then.
```

Answer any, skip any. It shapes how your agent talks. What kelve tells your agent as a session
starts, built from this file and your lines, is folded at its foot.

## Writing good flows

- **Write what you'd want, not what's correct.** There's no right answer. A flow is only useful
  where it's yours.
- **Spend your words on blocks.** What to do when a test fails, when someone doesn't answer, before
  saying done: that's where your way shows.
- **Give your reasons.** A line with your reason is easier for your agent to apply well.
- **Write `say` and `ask` the way you'd want to hear them.**
- **Use the offers.** Pause on an empty line and Standard Co.'s next step appears. Tab takes it; where
  you'd do otherwise, type.

## Keys

| Key | Does |
|---|---|
| ⌘↵ (Ctrl+↵) | Try it, wherever you are on the page |
| ⌥↵ (Alt+↵) | the next task, once this one's been tried |
| ? | Language: the whole language, on one panel (in the flow, it's a question mark) |
| Tab, or → at the end of a line | take what's offered; otherwise Tab indents |
| Shift+Tab | take an indent off |
| Return | a new line; one deeper after a block's first line |
| ⌘/ (Ctrl+/) | comment the lines out, or back in |
| Esc | close an open file or panel; otherwise leave the task |

## Why it's built like this

- **Plain steps, in the agent's own verbs.** `read`, `edit`, `run` and `say` are what a coding
  agent does. The log shows your agent's real sessions in the same lines, so a flow and a session
  read the same, and what you write maps straight onto what it does.
- **Blocks for when things happen.** Guidance tied to a situation is followed far more reliably
  than standing rules: in a 2026 benchmark, if-then instructions held at about 90% deep into a long
  context, where other kinds fell below 40%. A `when` block is already a situation and what to do
  in it, in your words.
- **Against a standard agent.** What your flow says only matters where it differs from what an
  agent does anyway. A line that repeats the default costs tokens and changes nothing, so kelve
  learns only where you part, and says what it's instead of ("rather than").
- **Said as an instruction, with your reason.** Instructions to the agent are followed more often
  than facts about the person. The reason is kept short and only when you gave it.
- **A code file.** It's precise, quick to write for people who write code, and leaves no doubt
  about what you meant. It still never errors: a flow is a sketch of how you work, not a program.
- **Nothing is scored.** You're not making your agent better; you're making it yours.

## Writing tasks

What a task is, writing one of your own, and the sandbox's folders, are in [tasks.md](tasks.md).
