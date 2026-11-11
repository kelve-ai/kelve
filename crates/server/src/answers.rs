//! The person's answers about what their agent decided, waiting to become
//! what the agent is given: a correction of a decision on its log, in their
//! own words, or an answer to a question kelve asked about one
//! (`server::log`). Each is kept exactly as given, with the decision and the
//! work it's about, and the question when there was one, until what turns
//! answers into records takes it (`taken`). Nothing here leaves.

use kelve_core::views::LogDecision;

use crate::error::ApiResult;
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
