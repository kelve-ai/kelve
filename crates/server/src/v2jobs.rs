//! The names of v2's background jobs, in one place, so the parts of kelve that
//! queue them and the parts that do them agree. Each is a pipeline job (the
//! `jobs` table): queue it with [`queue`], keyed so the same thing is never
//! queued twice. The job a pipeline job asks of the person's agent is named in
//! `kelve_core::instructions` (`debrief`, `learn`, `research`, `explain`,
//! `signal`, `question`, `draw`).
//!
//! Who does each (the module that handles it in `pipeline::dispatch`):
//!
//! | Job | Key | Done by |
//! |---|---|---|
//! | [`DEBRIEF`] | `v2.debrief:<debrief id>`, payload `{debrief, opened}` | the agent loop (`agent_loop::debrief`): asks the `debrief` job, then keeps the answer |
//! | [`RESEARCH`] | `v2.research:<research id>`, payload `{research}` or `{decision}` | the agent loop (`agent_loop::research::ask_for`, a `?` line in an answer): asks `research`, keeps the answer |
//! | [`EXPLAIN`] | `v2.explain:<explanation id>`, payload `{explanation, lines}` | the agent loop (`agent_loop::explain::ask_for`): asks `explain`, keeps the answer |
//! | [`LEARN`] | `v2.learn:debrief:<id>` when one is sent (payload `{debrief}`), `v2.learn:messages:<session>` for corrections (`{session}`), `v2.learn:edit:<handover>` for edits after handover (`{handover}`); read from the payload | the agent loop (`agent_loop::learn`): asks `learn`, turns the answer into candidates, and writes what was sent into the skills |
//! | [`CHECK`] | `part:<part>:<batch>`, `signal:<part>`, or the check's id | skills (`skill_checks`): asks `signal`, starts the check's runs itself (`check_runner`), keeps the verdict |
//! | [`DRAW`] | a fresh id per ask | your agent: asks `draw`, keeps the part or character |
//! | [`QUESTION`] | the part's question's id, payload `{question}` | `under_part`: asks `question`, keeps the draft |
//! | [`DECISIONS`] | `v2.decisions:<debrief id>`, payload `{debrief, handover}` | `decisions`: asks the agent's `account`, then kelve's own model's `decisions` and `questions_from_log`, and keeps the log |
//! | [`EXPAND`] | the answer's input id, payload `{input}` | `expand`: asks `expand` of kelve's own model, keeps the rules |
//! | [`ANSWERS`] | `v2.answers:waiting`, kept as the person corrects a decision on its log or answers a question about one | `answers`: passes each answer waiting on to `expand`, once; the sweep does it too |
//! | [`COMPARE`] | `v2.compare:<comparison id>`, payload `{comparison}`, with `run` from a run's log | `compare`: kelve's own model's `stand_in`, the runs kelve starts itself (`check_runner`), each run's `decisions`, then `pair` |

use crate::pipeline;
use crate::state::Shared;
use chrono::Utc;
use serde_json::Value;

/// Ask the agent for a debrief of a handover.
pub const DEBRIEF: &str = "v2.debrief";
/// Ask the agent to look into a decision.
pub const RESEARCH: &str = "v2.research";
/// Ask the agent to explain an idea in a debrief.
pub const EXPLAIN: &str = "v2.explain";
/// Ask the agent to turn what the person kept or corrected into parts of skills.
pub const LEARN: &str = "v2.learn";
/// Ask the agent to check a part of a skill on past work.
pub const CHECK: &str = "v2.check";
/// Ask the agent to draw a part or a character.
pub const DRAW: &str = "v2.draw";
/// Ask the agent to draft the answer to the one question under a part.
pub const QUESTION: &str = "v2.question";
/// Find a hand-over's decision log: the agent's account, then kelve's own
/// model's decisions and questions.
pub const DECISIONS: &str = "v2.decisions";
/// Ask kelve's own model to write the person's answer down as rules.
pub const EXPAND: &str = "v2.expand";
/// Pass the person's answers on the decision log on to be written down as
/// rules.
pub const ANSWERS: &str = "v2.answers";
/// Take a comparison as far as it goes: the stand-in, the runs, each run's
/// decision log, and the pairing.
pub const COMPARE: &str = "v2.compare";

/// Queues `kind` for `key` now, with `payload`. The same kind and key queued
/// again replaces the payload instead of adding a second job. Keys are kept
/// under the kind (`v2.research:12`), as the jobs table's keys are one
/// namespace: research on decision 12 and an explanation numbered 12 are
/// two jobs.
pub async fn queue(app: &Shared, kind: &str, key: &str, payload: Value) -> pipeline::Result<()> {
    pipeline::add(
        app,
        kind,
        Some(&format!("{kind}:{key}")),
        payload,
        Utc::now(),
    )
    .await
}
