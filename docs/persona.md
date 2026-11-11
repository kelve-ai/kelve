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

A check's or comparison's run is given records the way a run is given a part: through a file in the run's folder that kelve's hook reads, without reaching kelve (`check_runs::give_records`, `kelve-hook.json`). The hook chooses and says them with the same code as the person's own sessions, at the same moments, and keeps what it gave each session in the run's temporary folder. An empty set is the run with nothing; the person's records, or a placebo's, are the others. A repository's records apply to the run's own copy. A run never reads the person's live persona.
