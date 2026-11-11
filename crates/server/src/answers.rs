//! The person's answers about what their agent decided, waiting to become
//! what the agent is given: a correction of a decision on its log, in their
//! own words, or an answer to a question kelve asked about one
//! (`server::log`). Each is kept exactly as given, with the decision and the
//! work it's about, and the question when there was one, until what turns
//! answers into records takes it (`taken`). Nothing here leaves.
//!
//! `expand_waiting` passes each on to be written down as rules
//! (`expand::take`), with what it was about, once: as soon as one is kept
//! (the `v2.answers` job), and again from the pipeline's sweep, so none is
//! stranded when kelve was stopped. With no key for kelve's model they wait
//! here, as given.

use kelve_core::trace::Kind;
use kelve_core::views::LogDecision;
use serde_json::Value;

use crate::error::ApiResult;
use crate::expand::{AnswerIn, DecisionIn};
use crate::pipeline::{self, Then};
use crate::state::Shared;

/// An answer waiting to be taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// Its id, to mark it taken.
    pub id: i64,
    /// The answer, as the person gave it, secrets masked.
    pub answer: String,
    /// The question it answers; None for a correction made on the log.
    pub question: Option<String>,
    /// When it was given, in ms.
    pub at: i64,
    /// The decision it's about, as the log shows it.
    pub decision: LogDecision,
    /// The work the decision was in.
    pub work: Work,
}

/// The work an answer is about: the hand-over and the debrief that keeps
/// its log, where it was, its title, and the agent's session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    pub debrief: i64,
    pub handover: Option<i64>,
    pub root: String,
    pub branch: String,
    pub title: String,
    pub session: String,
}

/// Every answer not yet taken, the oldest first.
pub async fn waiting(app: &Shared) -> ApiResult<Vec<Answer>> {
    let mut conn = app.db.acquire().await?;
    let mut out = Vec::new();
    for a in kelve_store::log::waiting(&mut conn).await? {
        let Some(row) = kelve_store::log::decision(&mut conn, a.decision).await? else {
            continue;
        };
        let all = kelve_store::log::decisions(&mut conn, row.debrief).await?;
        let Some(d) = kelve_store::debriefs::get(&mut conn, row.debrief).await? else {
            continue;
        };
        let h = match d.handover {
            Some(id) => kelve_store::handovers::get(&mut conn, id).await?,
            None => None,
        };
        out.push(Answer {
            id: a.id,
            answer: a.answer,
            question: a.question,
            at: a.at,
            decision: crate::log::decision_view(&row, &all),
            work: Work {
                debrief: d.id,
                handover: d.handover,
                root: d.root.clone(),
                branch: h.as_ref().map(|h| h.branch.clone()).unwrap_or_default(),
                title: if d.title.trim().is_empty() {
                    h.as_ref().map(|h| h.title.clone()).unwrap_or_default()
                } else {
                    d.title.clone()
                },
                session: d.session.clone(),
            },
        });
    }
    Ok(out)
}

/// Marks an answer as taken: whether it was waiting.
pub async fn taken(app: &Shared, answer: i64) -> ApiResult<bool> {
    let mut conn = app.db.acquire().await?;
    Ok(kelve_store::log::take(&mut conn, answer).await?)
}

/// The most of the change passed on with an answer, in characters.
const CHANGE: usize = 1_500;
/// The most commands and tools passed on with an answer, of each.
const MOST_RUN: usize = 20;

/// Passes every answer waiting on to be written down as rules, each once:
/// how many were. None while kelve's model has no key: they wait.
pub async fn expand_waiting(app: &Shared) -> ApiResult<usize> {
    if !crate::model::ready(app).await {
        return Ok(0);
    }
    let mut passed = 0;
    for answer in waiting(app).await? {
        let input = answer_in(app, &answer).await?;
        // Taken first, so what runs at once with this never passes it too.
        if !taken(app, answer.id).await? {
            continue;
        }
        if let Err(e) = crate::expand::take(app, input).await {
            let mut conn = app.db.acquire().await?;
            kelve_store::log::give_back(&mut conn, answer.id).await?;
            return Err(e);
        }
        passed += 1;
    }
    Ok(passed)
}

/// The pipeline job kept as an answer is: passes what waits on.
pub async fn job(app: &Shared) -> pipeline::Result<Then> {
    expand_waiting(app).await.map_err(crate::agent_loop::fail)?;
    Ok(Then::Done)
}

/// Keeps the job that passes answers on, as one is kept.
pub async fn queue(app: &Shared) -> ApiResult<()> {
    crate::v2jobs::queue(
        app,
        crate::v2jobs::ANSWERS,
        "waiting",
        serde_json::json!({}),
    )
    .await?;
    Ok(())
}

/// An answer as `expand::take` takes it: as given, with its question, the
/// decision, and the work: the files the decision made lines in first, a
/// few lines of them, and the commands and tools the hand-over's trace
/// shows.
async fn answer_in(app: &Shared, a: &Answer) -> ApiResult<AnswerIn> {
    let handed = match a.work.handover {
        Some(id) => {
            let mut conn = app.db.acquire().await?;
            kelve_store::handovers::files(&mut conn, id).await?
        }
        None => Vec::new(),
    };
    let mut files: Vec<String> = Vec::new();
    for path in a
        .decision
        .lines
        .iter()
        .map(|l| &l.path)
        .chain(handed.iter().map(|f| &f.path))
    {
        if !files.contains(path) {
            files.push(path.clone());
        }
    }
    let its_own: Vec<_> = handed
        .iter()
        .filter(|f| a.decision.lines.iter().any(|l| l.path == f.path))
        .cloned()
        .collect();
    let shown = if its_own.is_empty() { handed } else { its_own };
    let (change, _) = crate::agent_loop::debrief::fit_change(&shown, CHANGE);
    let (commands, tools) = match a.work.handover {
        Some(id) => ran(app, id).await,
        None => (Vec::new(), Vec::new()),
    };
    Ok(AnswerIn {
        said: a.answer.clone(),
        question: a.question.clone(),
        decision: Some(DecisionIn {
            id: Some(a.decision.id),
            did: a.decision.chose.clone(),
            not_taken: a.decision.over.clone(),
        }),
        handover: a.work.handover,
        root: a.work.root.clone(),
        files,
        change,
        commands,
        tools,
    })
}

/// The commands the agent ran and the tools it used in a hand-over's
/// trace, each once, in the order first used. Nothing when the trace can't
/// be read: the answer goes on without them.
async fn ran(app: &Shared, handover: i64) -> (Vec<String>, Vec<String>) {
    let trace = match crate::trace::for_handover(app, handover).await {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!(handover, error = ?e, "reading a hand-over's trace for an answer");
            return (Vec::new(), Vec::new());
        }
    };
    let (mut commands, mut tools): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for e in trace.events.iter().filter(|e| e.kind == Some(Kind::Tool)) {
        if let Some(tool) = e.tool.as_deref().map(str::trim).filter(|t| !t.is_empty())
            && tools.len() < MOST_RUN
            && !tools.iter().any(|t| t == tool)
        {
            tools.push(tool.to_string());
        }
        if let Some(command) = e.input.as_deref().and_then(command_of)
            && commands.len() < MOST_RUN
            && !commands.contains(&command)
        {
            commands.push(command);
        }
    }
    (commands, tools)
}

/// The command a tool call ran, from its input: `command`, or `cmd` as a
/// string or a list of words.
fn command_of(input: &str) -> Option<String> {
    let v: Value = serde_json::from_str(input).ok()?;
    let command = match (&v["command"], &v["cmd"]) {
        (Value::String(c), _) | (_, Value::String(c)) => c.clone(),
        (_, Value::Array(words)) => words
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        _ => return None,
    };
    let command = command.trim();
    (!command.is_empty()).then(|| command.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_read_from_its_tool_calls_input() {
        assert_eq!(
            command_of(r#"{"command":"cargo add walkdir","description":"Add it"}"#).as_deref(),
            Some("cargo add walkdir")
        );
        assert_eq!(
            command_of(r#"{"cmd":["cargo","test"]}"#).as_deref(),
            Some("cargo test")
        );
        assert_eq!(command_of(r#"{"file_path":"src/lib.rs"}"#), None);
        assert_eq!(command_of("not json"), None);
        assert_eq!(command_of(r#"{"command":"  "}"#), None);
    }
}
