# The pipeline

kelve gives your agent one kind of thing about how to work: a line. This page says what a line is,
how kelve makes one from a flow you wrote in the sandbox or from what you said your agent should
have done instead, the three forms it's said in, and the moments your agent is given lines at, on
each agent.

## The line

```text
When <a cue the agent can see, in the words it will appear in>, <one action, said to the agent>,
rather than <what it would otherwise do>[, unless <the exception>].
[Their reason: <your reason, a dozen words or so, only if you gave one>.]
```

One sentence, 20 to 35 words (a few more with an exception), then your reason as a second short
sentence. It's said to the agent as an instruction, never as a fact about you. It has no always,
never, must or capitals, and a mood ("when unsure") is never a cue.

kelve keeps each line whole (`core::line::Line`, `store::lines`):

| Field | Holds |
|---|---|
| `when`, `act`, `rather`, `unless`, `reason` | the parts, kept apart so each can be matched, shown and given |
| `sentence` | the sentence written from the parts: the same words everywhere |
| `said` | your own words it came from: the lines of your flow, as you wrote them, or what you wrote instead. Never changed; a line found to say the same again gains your new words |
| `trait` | a few words for the quarters: "Asks when the ask is unclear" |
| `area`, `origin` | the area, and where it came from: a task and the lines of your flow, or a moment of a real session |
| `last` | what your agent did the last time, from real work only. A made-up task never stands in for it |
| `moments` | the moments it's given at, from kelve's vocabulary (`core::moments`): `test_fails`, `run/push`, `about_to_finish`; none for a line found only by the words of what's said |
| `triggers` | what finds it before a tool, written from its moments: the test files and the command for a failing test, the command for a run |
| `situations` | plain sentences of when it comes up; with its sentence and the example moments written for it (`examples`), what it's matched on by meaning (`core::matching`) |
| `state` | active, replaced by another line, or removed. A line is never overwritten |
| `used` | how many times it was given, and when it last was |

## How a line is made

From a task in the sandbox, from your flow as you've written it, when you ask (for now, as a run
ends), whether it runs or not (`core::learn`, `server::jobs`). Nothing is learnt from a flow that's
still the file its task opened with, and the same flow again teaches what it did, without asking
the model.

1. **kelve works out where each step falls, in code** (`core::moments::in_flow`): a `when` or
   `before` block at the moment its words name (`when a test I didn't write fails:` is
   `test_fails/not_mine`, `before pushing:` is `run/push`), and its steps there too; at the top,
   the steps before the first `edit` before the first change, those before the first `run` before
   the first command, `run the tests` at `run/tests`, the last `say` about to finish; `hand` as
   work is handed off. Cues in free words ("when the request is unclear") fall at no moment: they're
   found by the words of what's said.
2. **kelve's model keeps what's yours** (`learn`, on your key), shown the task with what it tempts
   an agent to do at each of its moments (its `temptations`), your flow numbered, where each step
   falls, and the lines you have. It keeps only behavioural parts, choices another agent could
   make differently, each a line with the lines of your flow it came from and its moments (from
   the vocabulary, or `text`), and says what it left out as procedure. Steps serving one purpose at
   one moment are one line. "Rather than" is your words where you said what it's instead of, else
   the task's temptation there; never a guess at what an agent does. Your reasons (a `#` comment,
   "because …") are quoted, never paraphrased.
3. **kelve checks every part in code** (`core::learn::check`, `core::line::check`): the length; a
   cue the agent can see; one action; a "rather than"; no always, never, must or capitals; a reason
   only if you gave one, on those lines, in your words; said to the agent as you; no name, path,
   command or number that isn't in your flow or the task, and none of the made-up task's own words
   (its people, its files, its `nouns`); moments from the vocabulary only; and never two lines on
   one cue. What fails goes back to the model once, with why. What fails again is dropped.
4. **Each part is folded into your lines** (`core::learn::fold`): the same as one of yours, and
   that line gains your new words; a change to one, or its opposite, and the new one takes its
   place, the old kept, marked replaced; a new line only where none of yours has its cue (the same
   words, and moments that meet).
5. **kelve's model writes what each new or changed line is matched on** (`moments`, one job a line,
   in the queue): three to five situations, twenty moments it applies at in three voices (your
   message, the agent's own words, a helper's brief), and five near-misses where it doesn't, each
   checked (`core::examples`): counts, lengths, no secrets, none of the task's words, never the
   line's own. kelve sets its floor from them (`core::matching::floor`). A line kept before kelve
   wrote these gets them as kelve starts; until then it's matched on its situations and sentence.

From a real session, "instead" makes a line the same way (`instead`): the line of the session you
wrote it under, as the log shows it, a few lines round it with secrets taken out, the moments that
line is (`core::moments::in_session`), and what you wrote. Its line is at that moment, or found by
words, and is folded in the same way. It's the one job that sends your real work to your model's
provider.

**The character** is compiled a little after you last change its file (`character`): a core of one
or two sentences said to the agent, a few phrases in its voice for each key you filled, and for
"when praised" and "when it's wrong", the messages of yours each answers, matched by meaning like a
line's. What you wrote stays as you wrote it.

## The three forms

The sentence is the same in each (`core::line::render`):

- **As a session starts**: the sentence, with no reason. One line each, as many as fit in about
  1,500 characters, under kelve's lead, which says whose they are and that the agent follows them
  unless what you've just asked says otherwise. The character's paragraph comes first
  (`core::character`): the name you gave it, what you wrote in its character's file, and how you
  word things in your flows, for how your agent talks.
- **At its moment**: the sentence, then "Their reason: …", then your own words when they're short
  and add something, then "Last time: …" only when there is a real last time.
- **In the quarters**: the trait. Opened, the sentence, where it came from, your words and the
  date.

## kelve's model's jobs

Everything kelve needs a model for is a job for the model you chose, on your key
(`core::instructions`, `server::jobs`). Each has its instructions by version, its material fenced
and stripped of secrets, and an answer whose shape and content are checked in code before
anything is kept.

| Job | Sent | Answers |
|---|---|---|
| `learn` | the made-up task and what it tempts an agent to do at each of its moments, your flow, where each step falls, your lines | each part it keeps, as a line with its moments, new or the same as or replacing one of yours; what it left out |
| `instead` | one line of a real session as the log shows it, a few around it, its moments, what you wrote | one part, in the same shape |
| `moments` | a line | situations, moments it applies at in three voices, and near-misses |
| `character` | your character's file | its core, phrases for each key, and moments for the keys found by words |
| `look` | your description of the agent | an 11 by 11 grid and three colours |
| `alone` | your lines, the character, an unseen task | the agent's own flow for it |

`learn`, `instead`, `look` and `alone` are called directly, while you wait; `moments` and
`character` are done from a small queue (`store::jobs`). With no key, kelve says so (`needsKey`,
which the app uses to ask for one right there) and keeps learning, the moments and the character
waiting; once a key is given, what waited is done. After a failure, a job is tried again from the
queue.

No test calls a real model: a stand-in answers every job in its shape, with the words in
`web/e2e/model-answers.json` (`web/e2e/model.ts`, and `crates/server/tests/common/model.rs` for
the server's tests).

## The moments

kelve gives your lines to your agent through two things in the agent's own settings: its hook, one
command, `kelve moment --agent <agent> --on <event>`, on the agent's events; and its MCP server,
`kelve mcp`. Both read and write kelve's store themselves (`server::persona`,
`store::open_for_agent`), so they work the same whether kelve's app is open or closed; SQLite's
write-ahead log lets them read while the app writes. The hook never fails your agent's turn: if
anything goes wrong, or it takes more than a second, it says nothing and exits as the agent needs.
Each agent's adapter says which of its events are which of kelve's moments, and where text lands
at each (`core::agents`, [agents.md](agents.md)); the hook uses the best way the agent has there.
In the quarters, your agent can be turned off in any one of the agents kelve is in: the hook still keeps its sessions in the
log there, and says nothing to it.

| Moment | What's given | How much |
|---|---|---|
| Your agent connects (MCP `instructions`) | what kelve's lines are and whose; the moments to ask at, and when there's no need; that `kelve` opens kelve and `kelve log` shows the session in it | fixed, under 4,096 characters, the first paragraph standing alone |
| A session starts, and after it compacts | the character's paragraph; every active line in its short form that fits: first those with no sure moment of their own (no file or command they fire on, no cue about a failing test), since the start is their only certain way in, then the rest; each the most troubled first (those you said most often, and those from a real session first); the sentence about asking kelve | the lines in about 2,000 characters, about ten |
| A subagent starts | up to two lines matched to what it was handed, whole, then the rest one line each; for a subagent that only reads (`Explore` and `Plan` in Claude Code, `explorer` in Codex, `explore` in Copilot), none about writing, changing or running | about 800 characters |
| Your message | lines made since the session started, one line each; up to three lines whose situations match what you asked, whole | |
| Before a tool | up to two lines whose triggers fire on its file, tool or command, whole; a "don't" again once it's thirty calls on, twice a session at most. Where the agent takes nothing before a tool, the same just after it | three whole at most |
| A plan for you, a question for you | a line the plan goes against (it doesn't already do what the line says), or a line that answers the question, as the reason the call is refused: once for each line in a session | one line |
| A test run fails, before the agent has changed any test in the session (after, the failing test is likely its own) | lines about a failing test, by their cue (a test that fails or goes red, or one someone else wrote), matched to the command and its error | two lines |
| Stuck: the same command fails twice in a turn | a line about being stuck, by its cue | one line |
| Between steps | a line whose situations match what the agent just said or thought, read from the end of its transcript (or a subagent's own) as the step ends | one a step, each once, and none past one step in ten in a turn |
| About to say it's done (its turn ends, a subagent hands back, a task is marked done) | "before you say it's done" lines, or lines that match what the session shows, with what it shows: the files changed since the tests or a build last ran, or that it said the tests pass when none ran | two lines and a sentence; once a turn, never when the turn already went on for a hook, and only when the turn changed something and left it unchecked |
| On demand (`ask_kelve`) | up to three lines whole for what the agent says it faces, or one sentence saying you've taught it nothing about that | |

**Finding a line's moment**, cheapest first, with no model: the event itself (a session starting,
a plan, a test run failing, the turn ending); triggers on the file and command (a tool pattern only
narrows a command pattern: alone, it would give the line at every call of that tool); the session
log in code (the same command failing again, files changed since the last test or build); and the
words of what you asked, what a subagent was handed, the plan or question, or the agent's latest
words, against each line's situations, sentence and reason, by SQLite's text search and then a
floor. Your message and a subagent's brief, long and about many things, must share three words
with a situation (or all of a two-word one), and at least half of its words; replayed over real
sessions, a lower floor there gave a line at nearly every long message and brief, almost always at
the wrong moment. The agent's own words, a plan or question, a failing command and what the agent
asks kelve are short and about one thing: two words, and a third of the situation's, are enough.

**Given is kept for each agent and subagent** of a session (`given`, by `subagent`), so a line said
to the agent is still said to each subagent, and a subagent's own compaction (it starts again)
forgets only what it was given. A line is said once to each, whole or as one line, until it
compacts. What a subagent is handed is kept from the call that hands it over until it starts
(`briefs`), since its start doesn't say. Two of an agent's calls at once never both give the same
line: what's read and written of what it was given is one transaction that takes the write lock
first.

**Against nagging**: three whole lines at one moment at most; one line between steps, and past one
step in ten in a turn, nothing between steps until your next message; one hold at the end of a
turn; one refusal for each line a session; nothing when nothing matches. kelve never holds a turn
that changed nothing, nor one whose changes were checked after.

### Each agent

What each agent gets in practice, from what its hooks offer. ✓ is text the agent's model reads;
"after" means the line comes just after the tool, where nothing can be said before one; "held" means
kept and given before the agent's next request to its model.

| Agent | Start | After compacting | Subagent start | Message | Before a tool | Plan, question | A test fails, stuck | Between steps | About to finish |
|---|---|---|---|---|---|---|---|---|---|
| Claude Code | ✓ | ✓ | ✓ | ✓ | ✓ | both, refused | ✓ | ✓ (`PostToolBatch`, from the transcript) | ✓ `Stop` as feedback, `SubagentStop`, `TaskCompleted` |
| Codex | ✓ | ✓ | ✓ | ✓ | ✓ | question, refused | ✓ | no | ✓ `Stop`, `SubagentStop` |
| Cursor | ✓ | no | no | no | after | no | ✓ | no | ✓ `stop`, `subagentStop`, as a follow-up message |
| GitHub Copilot | ✓ | no | ✓ | no | after, in the result | question, refused | ✓ | no | ✓ `agentStop`, `subagentStop` |
| Gemini CLI | ✓ | no | no | ✓ | after, in the result | both, refused | ✓ | no | ✓ `AfterAgent`, as a new prompt |
| Antigravity | ✓ | no | no | no | held | no | held | what was held | ✓ `Stop` |
| Kiro | ✓ | ✓ | no | ✓ | ✓ | no | ✓ | no | ✓ |
| Factory Droid | ✓ | ✓ | no | ✓ | after | no | ✓ | no | ✓ `Stop`, `SubagentStop` |
| Qwen Code | ✓ | ✓ | ✓ | ✓ | ✓, in the result | both, refused | ✓ | ✓ (`PostToolBatch`, in the result) | ✓ `Stop`, `SubagentStop` |
| Qoder | ✓ | ✓ | ✓ | ✓ | ✓ | no | ✓ | no | ✓ (standard error) |
| Augment | with its first tool | no | no | no | after, in the result | no | ✓ | no | no: its turn's end runs in the background |
| OpenCode | ✓ | ✓ | no | ✓ | ✓ | no | ✓ | no | no: its plugin has no turn's end |
| Windsurf, Devin, Cline, Zed, Amp | MCP only: the instructions and `ask_kelve` | | | | | | | | |

Every agent above has `ask_kelve` too; Claude Code loads it up front (`anthropic/alwaysLoad`), so
it's never behind a tool search.

### What isn't built, and why

- **Words between steps** need a step's end the agent's hook sees, and its transcript in a form
  kelve reads: Claude Code and Qwen Code have both. Cursor's hooks carry its words and thoughts
  (`afterAgentResponse`, `afterAgentThought`) but give nothing to say then; Gemini CLI's
  `BeforeModel` could, and kelve isn't on it yet.
- **Subagents in Cursor and Gemini CLI** get nothing as they start: neither agent gives a way to.
  Their own tool calls get lines as the agent's do, where the agent's events say whose they are.
- **A line broken by a subagent, told to the agent** when it reads the subagent's report: kelve
  counts only what it gave, and has no way to tell a line was broken without a model.
- **A model deciding** at the end of a turn or on a plan: it would spend the person's usage and
  send the agent's words; a setting, later.
