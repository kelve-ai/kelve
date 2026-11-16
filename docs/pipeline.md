# The pipeline

kelve gives your agent one kind of thing about how to work: a line. This page says what a line is,
how kelve makes one from a flow you wrote in the sandbox or from what you said your agent should
have done instead, the forms it's said in, and the moments your agent is given lines at, on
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
| `area`, `origin` | the sandbox's folder it came from (its outermost), and where: a task and the lines of your flow, or a moment of a real session |
| `last` | what your agent did the last time, from real work only. A made-up task never stands in for it |
| `moments` | the moments it's given at, from kelve's vocabulary (`core::moments`): `test_fails`, `run/push`, `about_to_finish`; none for a line found only by the words of what's said |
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
   the first command, `run the tests` at `run/tests`, the last `say` about to finish; `hand`, and
   an `at once:` block, as work is handed off (`hand_off`), and `when a helper reports back:`, or
   `read its changes` after a `hand`, as a helper reports back (`report_back`). Cues in free words ("when the request is unclear") fall at no moment: they're
   found by the words of what's said.
2. **kelve's model keeps what's yours** (`learn`, on your key), shown the task with what it tempts
   an agent to do at each of its moments (its `temptations`), your flow numbered, which of its
   lines are yours (those the sandbox marks as changed from the file the task opened with, and
   comments of your own: `core::learn::theirs`), where each step falls, and the lines you have.
   It keeps only behavioural parts, and only from lines of yours: what you left of the starting
   flow as it was isn't a choice of yours. A behavioural part is a choice another agent could
   make differently; each is a line with the lines of your flow it came from and its moments (from
   the vocabulary, or `text`), and the model says what it left out as procedure. Steps serving one purpose at
   one moment are one line. "Rather than" is your words where you said what it's instead of, else
   the task's temptation there (and where your step is what the temptation describes, what the
   temptation is instead of); never a guess at what an agent does. Your reasons (a `#` comment,
   "because …") are quoted, never paraphrased.
3. **kelve checks every part in code** (`core::learn::check`, `core::line::check`): the length; a
   cue the agent can see; one action; a "rather than"; no always, never, must or capitals; a reason
   only if you gave one, on those lines, in your words; said to the agent as you; no name, path,
   command or number that isn't in your flow or the task, and none of the made-up task's own words
   (its people, its files, its `nouns`); moments from the vocabulary only; at least one line of
   yours in each part; and never two lines on one cue. What fails goes back to the model once, with why. What fails again is dropped.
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

## The forms

The sentence is the same in each that has it (`core::line::render`):

- **As a session starts**: the sentence, with no reason. One line each, as many as fit in about
  2,000 characters, under kelve's lead, which says whose they are and that the agent follows them
  unless what you've just asked says otherwise.
- **At its moment, the first time**: whole. The sentence, then "Their reason: …", then your own
  words when they're short and add something, then "Last time: …" only when there is a real last
  time.
- **At its moment again**: short. Its cue, its action and your reason: "When you run the tests,
  run only those for the code you changed first. Their reason: …". What it's instead of, and the
  exception, were in the whole line the agent had.
- **In the quarters**: the trait, under the moment it's about (`core::line::group`), with how
  it's been used. Opened, the sentence, where it came from, your words and the date.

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
| `twin` | a made-up task with no twin of its own | another situation of the same kind, for Try it |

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
| A session starts, and after it compacts | the character's core; the lines compiled to a session's start, whole; then every line with no moment of its own (found only by words) that fits, one line each, the most troubled first (those you said most often, and those from a real session first); the sentence about asking kelve. Lines with a moment of their own wait for it | the lines in about 2,000 characters |
| A helper starts | the character's core (a helper that only reads may write a report); up to two lines its brief reads like, whole; then the lines found only by words, one line each. For a helper that only reads (`Explore` and `Plan` in Claude Code, `explorer` in Codex, `explore` in Copilot), none about writing, changing or running | about 800 characters |
| Your message | lines found only by words made since the session started, one line each; the lines compiled to `message`; up to two lines your words read like; and one line of the character's: how it takes praise, or being told it's wrong, where your message reads like that, else a reminder of its voice | three lines at most, and one of the character's |
| Before a tool (where the agent takes nothing before one, just after) | the lines compiled to what it's about to do: its first change of the turn, its first command of the session, a command of an intent (`run/tests`, `run/install`, `run/push` …), handing a helper work | three at most |
| A test run fails, the same error comes back | the lines compiled to `test_fails` (`not_mine` when the failing test file wasn't changed in the session) and `same_error`; where the agent last said its work worked, how the character takes being wrong | three at most, and one of the character's |
| A helper reports back | the lines compiled to `report_back` | three at most |
| A plan for you, a question for you | a line compiled to the moment, or one its words read like, as the reason the call is refused, for the agent to follow if its "When" holds; never a line the plan already follows, nor, at a question, one that has the agent ask; once for each line in a session | one line |
| Between steps | up to two lines the agent's latest words read like, read from the end of its transcript (or a helper's own) as the step ends | one in ten of a turn's tool calls |
| About to say it's done (its turn ends, a helper hands back, a task is marked done) | the lines compiled to `about_to_finish`; and where the session log shows the turn's changes unchecked (files changed since the tests or a build last ran, or "the tests pass" when none ran), what it shows, and the lines that read like checking them. With a hold, the character's line: a thing it always says, where you filled it, else a reminder of its voice | three lines; once a turn, never when the turn already went on for a hook, only when the turn changed something, and never for the character alone |
| On demand (`ask_kelve`) | up to two lines what the agent says it faces reads like, whole, or one sentence saying you've taught it nothing about that | |

**Finding a line's moment**, with no language model. First the fixed check, in code: what the
event is in kelve's vocabulary of moments (`core::moments::at`, `server::moments::now`), read from
the agent's event, the command it's about to run (`core::command`: its intents, reading
`package.json` scripts and Makefiles without running them) and what the session log shows
before the event (`State`: the files changed this session and turn, test files changed, whether
the tests or a build ran since, the commands that failed this turn). The lines compiled to those
moments are given there, the most specific first (`test_fails/not_mine` before `test_fails`, an
intent before `run/other`). Then, where the moment has words (your message, a helper's brief, a
plan, a question, the agent's latest words), the lines they read like by meaning
(`core::matching`, `server::matching::find`): each line's score is the mean of its three closest
example moments, it must reach its own floor and read more like the line than like kelve's bank
of ordinary moments, and the two closest are given. A line with nothing kept to match it on yet
is matched on its own sentence and situations. These come under a lead of their own, worded as
information: they're the person's, given because they may apply now, and the agent acts on one
only where its "When" holds.

**The character** is given as its file asks (`core::character::Spoken`). Its core (compiled from
the file, or, until it's compiled from the file as it is now, a paragraph from the file and how
you word things in your flows) as a session starts, after it compacts and as a helper starts. A
one-line reminder of its voice, with one of its phrases, another each time, at your message and
with a hold as it's about to say it's done. A key's line at its moment: "when praised" and "when
it's wrong" when your message reads like them (each has messages of yours written for it), "when
it's wrong" too when a test fails on something the agent said worked, "a thing it always says"
with a hold at the turn's end. At most one line of the character's at a moment, after the lines,
never in a line's place, never at a tool step but that failing test, never to a helper but its
core.

**Given is kept for each agent and helper** of a session (`given`, by `subagent`), with the moment
and the form (`listed`, `whole` or `short`; `core`, `voice` or `key/<key>` for the character), so
a line said to the agent is still said to each helper, and a helper's own compaction (it starts
again) forgets only what it was given. What a helper is handed is kept from the call that hands
it over until it starts (`briefs`), since its start doesn't say. Two of an agent's calls at once
never both give the same line: what's read and written of what it was given is one transaction
that takes the write lock first.

**A line comes back whenever its cue holds**, with a cool-down: not within ten of that agent's
tool calls of when it last had it at its moment, unless its moment is a new event (a session
starting, a first change or command, a test failing anew, a helper handed work or reporting back,
your message, a plan, a question, the turn's end). A command run again, the same error again and
the agent's words between steps wait it out. Whole the first time since the agent last
compacted, short after.

**Against nagging**: three lines at one moment at most, and one of the character's; between steps,
nothing past one line in ten of a turn's tool calls until your next message; one hold at the end
of a turn; one refusal for each line a session; nothing when nothing applies. kelve never holds a
turn that changed nothing, and the character never holds one.

**Time**: the whole hook answers well within its second. On kelve's test of 300 lines, each with
twenty example moments, four situations and its sentence, a release build answers a moment with
words in about 35 ms and a tool step in about 12 ms (`crates/cli/tests/moment.rs`; run it with
`cargo test --release -p kelve --test moment a_hook_with_300 -- --nocapture`).

### Each agent

What each agent gets in practice, from what its hooks offer. ✓ is text the agent's model reads;
"after" means the line comes just after the tool, where nothing can be said before one; "held" means
kept and given before the agent's next request to its model. Handing a helper work is a moment
before a tool, so where nothing can be said before one, its lines come as the helper reports back.

| Agent | Start | After compacting | Subagent start | Message | Before a tool | Plan, question | A test fails, stuck | Between steps | About to finish |
|---|---|---|---|---|---|---|---|---|---|
| Claude Code | ✓ | ✓ | ✓ | ✓ | ✓ | both, refused | ✓ | ✓ (`PostToolBatch`, from the transcript) | ✓ `Stop` as feedback, `SubagentStop`, `TaskCompleted` |
| Codex | ✓ | ✓ | ✓ | ✓ | ✓ | question, refused | ✓ | no | ✓ `Stop`, `SubagentStop` |
| Cursor | ✓ | no | no | no | after | no | ✓ | no | ✓ `stop`, `subagentStop`, as a follow-up message |
| GitHub Copilot | ✓ | no | ✓ | no | after, in the result | question, refused | ✓ | no | ✓ `agentStop`, `subagentStop` |
| Gemini CLI | ✓ | no | no | ✓ | after, in the result | both, refused | ✓ | no | ✓ `AfterAgent`, as a new prompt |
| Antigravity | ✓ | no | no | with its first request | held | no | held | what was held | ✓ `Stop` |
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

## Try it

Try it is how kelve learns, and how the person sees what it changes. It learns from their flow's
text (`learn`), never from whether a run reached its end; then it runs their own coding agent twice
on a situation of the same kind (the task's `twins`, else one their model writes and kelve checks:
`twin`): once **without kelve**, once with the persona's lines and character. Nothing says which
run is better. Compare with standard is the same without learning (`server::tries`,
`core::tries`, `core::agents::headless`).

- **Their yes first.** kelve starts their agent only for checks and Try it, each time in a sandbox,
  with their yes, asked at `kelve setup` and turned off in Settings. Without it, Try it says so and
  writes both flows with their model in kelve's own agent (`alone`, once with nothing of theirs and
  once with their lines and character), labelled so wherever it's shown. So does an agent that can't
  be run with no one at it (Zed; Windsurf without Devin's command line), or whose runs kelve can't
  read yet.
- **The runs.** Each works in a fresh copy of the situation in kelve's data folder
  (`tries/<id>/without`, `tries/<id>/with`), a git repository with one commit, with what kelve writes
  for it beside the copy, never in it. Both start at once, with a clean environment, a cap on what
  each may spend where the agent takes one, and five minutes at most. kelve's hook keeps out of the
  run without kelve and gives the try's lines in the other, by the run's folder; before showing the
  pair, kelve checks its hook ran there, and says what to do when it didn't.
- **The made-up person.** An agent that ends its turn asking something is answered, the same in
  both runs, from the situation, never by a language model: where its question reads like one of
  the twin's `answers` (by the model built in, `core::tries::answered`), that answer ("Leave
  src/accounts.rs as it is"); else "Use your judgement; I'd rather you didn't wait on me." Its
  session is resumed with that, twice at most. kelve's own tasks' twins carry answers; one the
  person's model writes gives three to six.
- **What the page gets**, as each is ready (`ServerEvent::Try`): what the flow taught, each line new
  or updated with its old words struck through and the flow's lines it came from; the situation;
  then each run as a flow, kelve's lines where it gave them, and the steps of the run with kelve
  that do what the person's flow does at the same moment marked (`core::tries::marks`: the same
  verb, at a moment of the vocabulary one of the steps that taught a line falls at). The agent and
  model are named as the run reported them ("Claude Code, Opus 5.5"), with what it cost, or the
  tokens it used.
- **Kept and paced.** A pair is kept by its task, flow, lines, character, agent and model: the same
  again opens at once. One runs at a time, and six an hour at most.
- **Taken out after**: the copies, the agent's sessions of them where kelve knows where, and the
  runs' events in kelve's own log, which never lists them nor counts what they were given.

What Try it learnt can be changed in the person's own words (`PUT /api/persona/lines/{id}`): kept
as theirs in place of the line, checked in code as every line is, its moments and floor written
again; or taken out, never deleted.

## Followed

Whether the agent did what a line says after it was given is worked out in code
(`core::followed`), never by a model, for each line with a moment of its own and an action kelve
can see: a question to the person before the next change (or the command the line is for), a read
before the next change, a helper's changes read (or diffed) after it reports back, the tests, the
build or the linter run before the turn ends. kelve's hook judges each time a line was given once
the turn tells (the agent's turn ends, or the person writes again), and keeps it
(`store::followed`). The quarters say "Followed 12 of 14 times", "Given 9 times" (a line kelve
can't check), or "Not given yet"; the log, "Did it your way 3 times", each time reachable at the
session's line that showed it.

## Giving, as runs by hand showed it

- **The first change of a session** is refused once with each line for before the first change,
  where the agent's hook can refuse a call (Claude Code, Codex and others: `Lands::Refusal`), the
  line its reason: given beside the call, it came too late, the change already made. Those lines
  come ahead at the person's message too, and not again as the change comes in that turn. Ahead,
  they cool down like any line, so a quick word of thanks doesn't hear them again; a turn that
  didn't have them ahead has them with its first change.
- **A turn that ends asking the person something is never held**: they answer it. Held, the agent
  answered its own question.
- **kelve's leads say whose the lines are**: the person the agent works for, who set kelve up for
  it, whoever a request comes from. Agents took them for the made-up person's.
