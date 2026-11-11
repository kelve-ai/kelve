//! The decision log of work handed over, as the reader shows it
//! (persona-loop-design.md, section 3): a timeline of the person's requests,
//! the stages of what the agent did between them, and its decisions as
//! points among them, each with its detail. On it the person says a
//! decision was right, or corrects it in their own words: the call on a
//! decision a debrief's page makes (`decisions.choice`), and a correction is
//! kept as an answer (`answers`). And the questions kelve's model wrote from
//! it, one at a time, each with the small piece of the log it's about: shown
//! and let go as the one-question loop's are (`questions`, under
//! `log:<decision id>`), and twice let go, dropped. Nothing here leaves.

use kelve_core::Timestamp;
use kelve_core::change::Origin;
use kelve_core::decisions::{Checked, DecisionKind, Facts, StageKind, WhySource, Worth};
use kelve_core::views::{
    LogAnswerIn, LogCall, LogDecision, LogLines, LogQuestion, LogQuestions, LogRequest, LogSeen,
    LogStage, LogState, LogStep, LogTokens, LogView, ServerEvent,
};
use kelve_store::debriefs::Debrief;
use kelve_store::handovers::Handover;
use kelve_store::log::{self as store, Found, Stage};
use kelve_store::questions as met;

use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// How many times a question can be let go before it drops out.
const SKIPS: u32 = 2;

/// The longest correction or answer the person can give, in characters.
pub const MOST_WORDS: usize = 4_000;

/// A question's key, as the one-question loop keeps what was shown and let
/// go (`questions`).
pub fn question_key(decision: i64) -> String {
    format!("log:{decision}")
}

fn no_log() -> ApiError {
    ApiError::not_found("That work has no decision log. Reload the page.")
}

fn timestamp(ms: i64) -> Timestamp {
    Timestamp(kelve_store::at(ms))
}

/// The debrief that keeps a hand-over's log, and the hand-over it's of now.
async fn of_handover(app: &Shared, handover: i64) -> ApiResult<(Debrief, Handover, Facts)> {
    let mut conn = app.db.acquire().await?;
    let id = kelve_store::home::debrief_of(&mut conn, handover)
        .await?
        .ok_or_else(no_log)?;
    of_debrief_in(&mut conn, id).await
}

async fn of_debrief_in(
    conn: &mut kelve_store::Conn,
    debrief: i64,
) -> ApiResult<(Debrief, Handover, Facts)> {
    let d = kelve_store::debriefs::get(conn, debrief)
        .await?
        .filter(|d| d.found)
        .ok_or_else(no_log)?;
    let h = match d.handover {
        Some(id) => kelve_store::handovers::get(conn, id).await?,
        None => None,
    }
    .ok_or_else(no_log)?;
    let facts = store::facts(conn, d.id)
        .await?
        .and_then(|f| serde_json::from_str(&f).ok())
        .unwrap_or_default();
    Ok((d, h, facts))
}

fn stage_view(s: &Stage) -> Option<LogStage> {
    Some(LogStage {
        kind: StageKind::parse(&s.kind)?,
        summary: s.summary.clone(),
        from: u32::try_from(s.from_event).ok()?,
        to: u32::try_from(s.to_event).ok()?,
        calls: u32::try_from(s.calls).unwrap_or(0),
        failed: u32::try_from(s.failed).unwrap_or(0),
        by: s.by_agent.clone(),
    })
}

/// What the person asked, as the log shows it: whole, with the agent's
/// harness markup taken out, and its first sentence or two. Logs kept
/// before kelve cleaned it are cleaned as they're shown.
fn said_of(said: Option<&str>) -> (Option<String>, Option<String>) {
    let said = said.map(kelve_core::trace::said).filter(|s| !s.is_empty());
    let short = said.as_deref().map(kelve_core::trace::said_short);
    (said, short)
}

fn numbers(json: &str) -> Vec<u32> {
    serde_json::from_str(json).unwrap_or_default()
}

/// A decision as the log shows it, with the person's call.
pub(crate) fn decision_view(r: &Found, all: &[Found]) -> LogDecision {
    let seen: Vec<kelve_core::decisions::Seen> = serde_json::from_str(&r.seen).unwrap_or_default();
    let lines: Vec<kelve_core::decisions::LineRef> =
        serde_json::from_str(&r.lines).unwrap_or_default();
    let after = r.after.and_then(|a| u32::try_from(a).ok());
    LogDecision {
        id: r.id,
        number: u32::try_from(r.number).unwrap_or(0),
        chose: r.title.clone(),
        over: serde_json::from_str(&r.over).unwrap_or_default(),
        why: r.why.clone(),
        why_source: WhySource::parse(&r.why_source).unwrap_or(WhySource::None),
        why_events: numbers(&r.why_events),
        kind: DecisionKind::parse(&r.decision_kind).unwrap_or(DecisionKind::Approach),
        origin: match r.origin.as_str() {
            "said" => Origin::Said,
            "edit" => Origin::Edit,
            _ => Origin::Own,
        },
        events: numbers(&r.events),
        seen: seen
            .into_iter()
            .map(|s| LogSeen {
                text: s.text,
                events: s
                    .events
                    .into_iter()
                    .filter_map(|e| u32::try_from(e).ok())
                    .collect(),
            })
            .collect(),
        after,
        after_chose: r.after.and_then(|a| {
            all.iter()
                .find(|o| o.number == a && o.debrief == r.debrief)
                .map(|o| o.title.clone())
        }),
        followed: numbers(&r.followed),
        lines: lines
            .into_iter()
            .map(|l| LogLines {
                path: l.path,
                from: l.from,
                to: l.to,
            })
            .collect(),
        checked: Checked::parse(&r.checked).unwrap_or(Checked::TraceOnly),
        mismatches: serde_json::from_str(&r.mismatches).unwrap_or_default(),
        from_record: r.from_record,
        call: match (r.choice.as_deref(), r.chosen_at) {
            (Some("agree"), Some(at)) => Some(LogCall {
                right: true,
                words: None,
                at: timestamp(at),
            }),
            (Some("change"), Some(at)) => Some(LogCall {
                right: false,
                words: r.note.clone(),
                at: timestamp(at),
            }),
            _ => None,
        },
        by: r.by_agent.clone(),
        did: serde_json::from_str(&r.did).unwrap_or_default(),
    }
}

/// The questions of a log still waiting: written by kelve's model, the most
/// worth asking first; never one about a decision the person corrected,
/// one they answered, or one let go twice.
async fn waiting<'a>(app: &Shared, debrief: i64, rows: &'a [Found]) -> ApiResult<Vec<&'a Found>> {
    let (answered, shown) = {
        let mut conn = app.db.acquire().await?;
        (
            store::answered(&mut conn, debrief).await?,
            met::met(&mut conn, &[debrief]).await?,
        )
    };
    let skips = SKIPS;
    let mut out: Vec<&Found> = rows
        .iter()
        .filter(|r| !r.question.trim().is_empty())
        .filter(|r| r.choice.as_deref() != Some("change"))
        .filter(|r| !answered.contains(&r.id))
        .filter(|r| {
            let key = question_key(r.id);
            !shown
                .iter()
                .any(|m| m.key == key && u32::try_from(m.skipped).unwrap_or(u32::MAX) >= skips)
        })
        .collect();
    out.sort_by_key(|r| (r.question_rank.unwrap_or(i64::MAX), r.number));
    Ok(out)
}

/// The log of a hand-over, as a timeline.
pub async fn view(app: &Shared, handover: i64) -> ApiResult<LogView> {
    let (d, h, facts) = of_handover(app, handover).await?;
    let (rows, stages) = {
        let mut conn = app.db.acquire().await?;
        (
            store::decisions(&mut conn, d.id).await?,
            store::stages(&mut conn, d.id).await?,
        )
    };
    let state = match d.state.as_str() {
        "ready" | "sent" => LogState::Ready,
        "failed" => LogState::Stopped,
        _ => LogState::Reading,
    };
    let said = match state {
        LogState::Reading => crate::model::stopped(app).await?,
        LogState::Stopped => d.last_error.clone().map(|_| {
            "kelve’s model couldn’t find what your agent decided. Ask it again.".to_string()
        }),
        LogState::Ready => None,
    };
    let mut requests: Vec<LogRequest> = Vec::new();
    let mut segments: Vec<Option<i64>> = facts
        .requests
        .iter()
        .filter_map(|r| i64::try_from(r.segment).ok().map(Some))
        .collect();
    // Decisions in a request the facts don't name, and those from the
    // account alone, after the rest.
    for r in &rows {
        if !segments.contains(&r.segment) {
            segments.push(r.segment);
        }
    }
    for segment in segments {
        let request = segment.and_then(|s| {
            facts
                .requests
                .iter()
                .find(|r| i64::try_from(r.segment).ok() == Some(s))
        });
        let mut steps: Vec<((i64, u8), LogStep)> = Vec::new();
        for s in stages.iter().filter(|s| Some(s.segment) == segment) {
            if let Some(v) = stage_view(s) {
                steps.push(((s.from_event, 0), LogStep::Stage(v)));
            }
        }
        for r in rows.iter().filter(|r| r.segment == segment) {
            steps.push((
                (r.place.unwrap_or(i64::MAX), 1),
                LogStep::Decision(Box::new(decision_view(r, &rows))),
            ));
        }
        if steps.is_empty() && request.is_none() {
            continue;
        }
        steps.sort_by_key(|(k, _)| *k);
        let (said, said_short) = said_of(request.and_then(|r| r.said.as_deref()));
        requests.push(LogRequest {
            said,
            said_short,
            at: request.and_then(|r| r.at).map(timestamp),
            steps: steps.into_iter().map(|(_, s)| s).collect(),
        });
    }
    let questions = u32::try_from(waiting(app, d.id, &rows).await?.len()).unwrap_or(0);
    let (tokens_in, tokens_out) = {
        let mut conn = app.db.acquire().await?;
        kelve_store::asks::cost_of(
            &mut conn,
            &[
                format!("decisions:{}:", d.id),
                format!("log-questions:{}:", d.id),
            ],
        )
        .await?
    };
    Ok(LogView {
        handover: h.id,
        debrief: d.id,
        title: if d.title.trim().is_empty() {
            h.title.clone()
        } else {
            d.title.clone()
        },
        branch: h.branch.clone(),
        at: timestamp(h.at),
        state,
        said,
        calls: facts.calls,
        failed: facts.failed,
        took: facts.took,
        traced: facts.traced,
        requests,
        mismatches: facts.mismatches.clone(),
        questions,
        tokens: LogTokens {
            tokens_in,
            tokens_out,
        },
        stages_only: match facts.older {
            0 => None,
            1 => Some(
                "The work was too long to look for decisions in all of it, so its first request is laid out as what your agent did, with no decisions."
                    .to_string(),
            ),
            n => Some(format!(
                "The work was too long to look for decisions in all of it, so its first {n} requests are laid out as what your agent did, with no decisions."
            )),
        },
    })
}

/// The log of the latest work handed over that has one, if any: what home
/// shows while kelve's own model does its jobs.
pub async fn latest(app: &Shared) -> ApiResult<Option<LogView>> {
    let handover = {
        let mut conn = app.db.acquire().await?;
        store::latest(&mut conn).await?
    };
    match handover {
        Some(h) => Ok(Some(view(app, h).await?)),
        None => Ok(None),
    }
}

/// The questions written from a hand-over's log, one at a time.
pub async fn questions(app: &Shared, handover: i64) -> ApiResult<LogQuestions> {
    let (d, h, facts) = of_handover(app, handover).await?;
    questions_of(app, &d, &h, &facts).await
}

async fn questions_of(
    app: &Shared,
    d: &Debrief,
    h: &Handover,
    facts: &Facts,
) -> ApiResult<LogQuestions> {
    let (rows, stages, asked) = {
        let mut conn = app.db.acquire().await?;
        (
            store::decisions(&mut conn, d.id).await?,
            store::stages(&mut conn, d.id).await?,
            kelve_store::asks::by_key(&mut conn, &format!("log-questions:{}:{}", d.id, h.id))
                .await?,
        )
    };
    let writing = d.state != "ready"
        || asked.is_some_and(|a| matches!(a.state.as_str(), "waiting" | "taken"));
    let questions = waiting(app, d.id, &rows)
        .await?
        .into_iter()
        .map(|r| {
            let request = r.segment.and_then(|s| {
                facts
                    .requests
                    .iter()
                    .find(|q| i64::try_from(q.segment).ok() == Some(s))
            });
            let place = r.place.unwrap_or(i64::MAX);
            let stage = stages
                .iter()
                .filter(|s| s.segment == r.segment.unwrap_or(-1) && s.from_event <= place)
                .max_by_key(|s| s.from_event)
                .and_then(stage_view);
            let (said, said_short) = said_of(request.and_then(|q| q.said.as_deref()));
            LogQuestion {
                question: r.question.clone(),
                worth: Worth::parse(&r.question_worth).unwrap_or(Worth::EitherWay),
                request: said,
                request_short: said_short,
                request_at: request.and_then(|q| q.at).map(timestamp),
                stage,
                decision: decision_view(r, &rows),
            }
        })
        .collect();
    Ok(LogQuestions {
        handover: h.id,
        debrief: d.id,
        title: if d.title.trim().is_empty() {
            h.title.clone()
        } else {
            d.title.clone()
        },
        writing,
        questions,
    })
}

/// A decision of a log, by its id, with the rest of its log.
async fn decision_of(app: &Shared, id: i64) -> ApiResult<(Found, Vec<Found>)> {
    let mut conn = app.db.acquire().await?;
    let row = store::decision(&mut conn, id).await?.ok_or_else(|| {
        ApiError::not_found("That decision isn’t there any more. Reload the page.")
    })?;
    kelve_store::debriefs::get(&mut conn, row.debrief)
        .await?
        .filter(|d| d.found)
        .ok_or_else(no_log)?;
    let all = store::decisions(&mut conn, row.debrief).await?;
    Ok((row, all))
}

/// The person's words, as kept: secrets masked, trimmed, or what to fix.
fn words_of(text: &str, empty: &str) -> ApiResult<String> {
    if text.chars().count() > MOST_WORDS {
        return Err(ApiError::bad_request(format!(
            "That’s too long. Say it in at most {MOST_WORDS} characters."
        )));
    }
    let words = kelve_core::redact::redact(text.trim());
    if words.trim().is_empty() {
        return Err(ApiError::bad_request(empty));
    }
    Ok(words)
}

/// The person says a decision was right. A correction of it not yet taken
/// is taken back.
pub async fn right(app: &Shared, decision: i64) -> ApiResult<LogDecision> {
    decision_of(app, decision).await?;
    {
        let mut conn = app.db.acquire().await?;
        kelve_store::debriefs::choose(&mut conn, decision, "agree", None, None).await?;
        store::withdraw(&mut conn, decision).await?;
    }
    app.publish(ServerEvent::Debriefs);
    let (row, all) = decision_of(app, decision).await?;
    Ok(decision_view(&row, &all))
}

/// The person corrects a decision in their own words: their call on it,
/// and an answer, kept as given, for what turns answers into what the
/// agent is given.
pub async fn correct(app: &Shared, decision: i64, words: &str) -> ApiResult<LogDecision> {
    decision_of(app, decision).await?;
    let words = words_of(words, "Say what you’d have done, in your own words.")?;
    {
        let mut conn = app.db.acquire().await?;
        kelve_store::debriefs::choose(&mut conn, decision, "change", Some(&words), None).await?;
        store::correct(&mut conn, decision, &words).await?;
    }
    crate::answers::queue(app).await?;
    app.publish(ServerEvent::Debriefs);
    let (row, all) = decision_of(app, decision).await?;
    Ok(decision_view(&row, &all))
}

/// The person answers a question about a decision: kept as given, with the
/// question. The questions still waiting from its log.
pub async fn answer(app: &Shared, a: &LogAnswerIn) -> ApiResult<LogQuestions> {
    let (row, _) = decision_of(app, a.decision).await?;
    if row.question.trim().is_empty() || row.choice.as_deref() == Some("change") {
        return Err(ApiError::not_found(
            "That question isn’t waiting any more. Reload the page.",
        ));
    }
    let words = words_of(&a.answer, "There’s no answer yet. Write your own.")?;
    let (d, h, facts) = {
        let mut conn = app.db.acquire().await?;
        store::add(&mut conn, row.id, Some(&row.question), &words).await?;
        of_debrief_in(&mut conn, row.debrief).await?
    };
    crate::answers::queue(app).await?;
    app.publish(ServerEvent::Debriefs);
    questions_of(app, &d, &h, &facts).await
}

/// A question about a decision was shown: two weeks unseen, it drops out.
pub async fn seen(app: &Shared, decision: i64) -> ApiResult<()> {
    let (row, _) = decision_of(app, decision).await?;
    let mut conn = app.db.acquire().await?;
    met::seen(&mut conn, row.debrief, &question_key(row.id)).await?;
    Ok(())
}

/// A question about a decision was let go: twice, and it drops out.
pub async fn skip(app: &Shared, decision: i64) -> ApiResult<()> {
    let (row, _) = decision_of(app, decision).await?;
    {
        let mut conn = app.db.acquire().await?;
        met::skip(&mut conn, row.debrief, &question_key(row.id)).await?;
    }
    app.publish(ServerEvent::Debriefs);
    Ok(())
}
