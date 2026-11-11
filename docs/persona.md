# The persona: how it's stored and given

A persona is what kelve keeps of the person's answers: one record for each decision they made, given to their agent through kelve's hook at the moments it applies. It replaces skills as what the agent is given: while a persona of theirs is on and has an active record, the hook gives records and no longer gives skills. Skills stay stored and untouched, and everything else the hook does carries on: catching corrections, the reminder to hand work over, and the session log. With no persona on, the hook behaves as it did before.

A persona is private. It lives in kelve's store, is never written to a file, and never goes to the shared graph or the hosted service. The command line never reads it.

## What's stored

A record (`core::persona::Record`) has two kinds of part: what's said to the agent, and what's used only to find it.

| Part | What it holds | Used for |
|---|---|---|
| `said` | The person's answer, as they gave it. Never changed | Quoted to the agent, kept so a better model can expand it again |
| `about` | The question, what the agent did, a few lines of the change | Kept beside it |
| `rule` | One sentence: what to do, when, and the exception | Said to the agent, first |
| `why` | The reason, when they gave one | Said with the rule |
| `example` | What the agent did and what they wanted instead | Said at the tool it's about |
| `scope` | Everywhere, one repository, or a kind of file. Starts where the answer was given | Finding it, first |
| `triggers` | File patterns, a tool pattern and a command pattern | Finding it at a tool |
| `situations` | Plain sentences of when it would come up | Finding it in what the person asks |
| `state` | Active, superseded by another record, or retired. Never overwritten | Only active records are given |
| `used` | Times sent, times the person had to say it again, when last sent | Showing which records aren't working |

The store has `personas` (a name, a kind, `work`, `fun` or `placebo`, and whether it's on), `persona_records`, an FTS5 table over each record's rule, situations and reason (`persona_text`), and `persona_given`, what each session was given and when (`crates/store/migrations/0102_persona.sql`, `store::persona`). One `work` persona is made, on, the first time a record is kept. A placebo is never given in the person's own sessions. Rewording a record makes a new one and marks the old one superseded by it.

Other parts of kelve keep records with `server::persona::keep` and read the ones that could apply to a folder with `server::persona::active`. The person reads their records, with where each came from and how it's been used, and rewords, retires, widens or narrows one, through `/api/persona` (signed in on this browser only).

## Choosing, in code

The stage chooses in plain code over the records (`core::persona::choose`): no model, no embeddings and no network, so the hook answers in milliseconds.

1. Scope first: the repository the agent works in, the file and its kind.
2. Then triggers, at a tool: a file pattern on the file, or the tool and command patterns.
3. Then words, at the person's message: SQLite's text search finds the records sharing a word with what they asked, and kelve keeps only those where at least two words of one situation, the rule or the reason are in what was asked, and they make up at least a third of that sentence. Below that, nothing is sent.
4. Ordered by how well what was asked matches, then the records the person had to say again most, then the newest.

At most three records at the person's message and two at a tool, each once a session, and nothing when nothing matches. After the agent compacts its conversation, what the session was given is forgotten, and given again as it applies.

## What's said, and when

| Moment | What kelve says |
|---|---|
| The session starts, and after a compaction | The records in scope, one line each, the rule only, while they fit in about 1,500 characters |
| The person's message | Up to three records that match what they asked: the rule, the reason and their words |
| Before a tool, where the agent takes text there; otherwise after it reads or edits a matching file, or runs a matching command | Up to two records whose triggers match, with the example too |

Each is said as fact about the person, calmly, with the reason, never as a command: a word in capitals for emphasis is said plainly, and secrets are stripped (`core::persona::say`). kelve's MCP instructions say once what those lines are: decisions the person made, theirs, to be followed unless what they've just asked says otherwise. Each agent's own limit on what a hook adds still holds (`core::hook::Agent::most`).

Where an agent's hook can't speak as a session starts, the lines come with its first message or tool instead. Which moments each agent has (`core::hook`, 11 November 2026):

| Agent | Session start | Message | Before a tool | After a read or edit | After compaction |
|---|---|---|---|---|---|
| Claude Code, Codex | Yes | Yes | Yes | Before a tool instead | Yes |
| Qwen Code, Qoder | Yes | Yes | Yes | Before a tool instead | Yes |
| Factory Droid | Yes | Yes | No | Yes | Yes |
| Gemini CLI | Yes | Yes | No | Yes | No |
| Cursor, GitHub Copilot | Yes | No | No | Yes | No |
| Kiro | No | Yes | No | Yes | Yes |
| Augment | No | No | No | Yes | No |
| Antigravity | No | No | No | Yes, at its next model call | No |

## Learning from what happens

Each record counts the times it was sent. When the person corrects their agent in a session that was given a record, and what they said says that record again (`core::persona::said_again`), it counts as said again: a record the person still has to repeat isn't working. No model ever rewrites a record by itself.

## Runs with a set of records

A check's or comparison's run is given records the way a run is given a part: through a file in the run's folder that kelve's hook reads, without reaching kelve (`check_runs::give_records`, `kelve-hook.json`). The hook chooses and says them with the same code as the person's own sessions, at the same moments, and keeps what it gave each session in the run's temporary folder. An empty set is the run with nothing; the person's records, or a placebo's, are the others. A repository's records apply to the run's own copy. A run never reads the person's live persona. How a comparison uses them is below.

## Comparing

Whether a persona works is tested by redoing a past task three ways, twice each: with nothing, with the person's persona, and with a stand-in's records (persona-loop-design.md, section 6; `core::compare`, `server::compare`, `crates/store/migrations/0104_comparisons.sql`). The person picks blind between the runs' decisions, then sees which run was which.

**The task** (`compare::eligible`). From the past tasks checks use, handed over or from git history. Never one whose hand-over fed any record of the persona, one handed over in the same session as one that did, or one whose kept work is the same. At least one active record must apply to it, by the stage's own choosing code: at the person's message, its request, and at a tool, each file its change touched. Its change must be small enough to redo in minutes: at most 12 files and 600 lines. Those done after the records they test come first, then those more records apply to, then the smallest. Each comes with why it qualifies. When none does, kelve says so, and never falls back to a task it learned from.

**The stand-in** (`stand_in@1`, kelve's own model). A persona of kind `placebo`, never on, made for each comparison. The model is told only how many records the person's persona gives the runs, how long each one's rule and reason are, and the kinds of work the task involves, and writes as many sensible, specific rules for that kind of work, each about as long. Code checks the count, the lengths, and that none holds a secret or a path. It's never shown as the person's, and never given outside a comparison.

**The runs** (`compare::run_all`), through the check runs' machinery and the person's yes at set-up, which covers comparisons: the person's own agent, started headless in its own sandbox on a fresh copy of the task's starting commit each time, the same agent and model for all six, with every skill file taken out of the copy. Each is given its set of records through kelve's hook, from a file beside the run (`check_runs::give_records`): none, the records the persona had as the comparison started, or the stand-in's. A run never reads the live persona. Claude Code is asked for reasoning summaries in the run's own settings; where there are none, that's normal. Its last step builds the change and runs the tests. A run that wasn't signed in, couldn't start its sandbox, ran past 40 minutes, didn't finish or whose change didn't build is said plainly and doesn't count. With neither run with the persona counting, or no run to compare against, the comparison stops and says so. The runs are kept in an order chosen at random, so nothing in a run's id or folder says what it was given; progress says how far they've got without saying which is which. Starting one says first how many runs it takes.

**Each run's log**, made as a hand-over's is: its transcript read and reduced, with the request as its first event; `decisions@1` on kelve's own model, with the run's change and the records the hook gave it; the same checks; then settled. A run whose log can't be found doesn't count.

**Pairing** (`pair@1`, kelve's own model). The finished runs' decisions, each with an id (`r2d3`), the runs numbered at random, grouped by what they're about, each group's ways the decisions that chose alike, the way `git range-diff` pairs commits. Code checks every id was given and none is in two places. Then, for each pair of arms, the persona against nothing and against the stand-in (`core::compare::pair_arms`): the same in both; different; or made by one side only. A difference counts only when it holds in every run of both arms, and anything else is "varies between runs", shown and never asked about. With one run of an arm left, a difference holds in that one: `repeats` says so. Each difference on the persona's side carries the record its run followed, when its log says it followed one.

**The blind picks.** Each pair of arms shows its runs as Run 1 and Run 2, an order chosen at random and kept, as two decision logs in the log's own shapes with their decisions paired. At each difference the person picks the decision they prefer, or says they're the same to them. Until they've finished picking both ways, nothing in any response says which run had their persona, no decision says which record it followed, and tokens and turns are withheld: the persona's runs are the same in both pairs, so revealing one would give the other away. Then the reveal, both ways: which run had their persona, how many differing decisions they preferred from each, the tokens and turns each side took on average, and for each pick the record that caused the difference. A pick for the side without their persona is kept against that record, for the persona's page (`compare::against(app, record)`).

**The summary** (`compare::summary`). Across finished comparisons: of the decisions that differ and that the person chose between, the share they preferred from their persona's run, against nothing and against the stand-in, and in how many tasks the persona's run won the majority. There's no pass mark in the code: that's the person's to set.

The reader's API, for the person signed in on this browser only: `GET /api/comparisons` (the tasks, best first, why each qualifies or why none does, how many runs it takes, and why one can't start now), `POST /api/comparisons` (start), `GET /api/comparisons/summary`, `GET /api/comparisons/<id>` (how far it's got), `GET /api/comparisons/<id>/nothing` and `/stand-in` (the two logs and their pairs), `POST /api/comparisons/pairs/<pair>/pick` with `{ "run": 1 }` or `2`, `POST /api/comparisons/pairs/<pair>/same`, and `POST /api/comparisons/<id>/<against>/finish`.
