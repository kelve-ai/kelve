//! Research (docs/skills.md, "Research"): as the person answers a question
//! kelve asked, a line that starts with `?` is a question for their agent
//! (boards LoopHandOver and PartHintsAsk). kelve keeps a `research` job for
//! the jobs session, holding their question, what it's about as it was when
//! they asked (the choice as the debrief has it, or the part under which the
//! question sits), its lines, what they'd written so far and what
//! `marks.md` says they know; the agent's answer, in its fixed shape, lands
//! faint under their line. Research on a decision, from the old debrief
//! page, is answered the same way.

use std::collections::BTreeMap;

use kelve_core::fence::fence;
use kelve_core::views::{ResearchAskView, ServerEvent};
use kelve_store::debriefs::{NewResearch, ResearchAt};
use kelve_store::handovers::{self, HandedFile};
use kelve_store::{agent_loop as store, debriefs};
use serde::Deserialize;
use serde_json::{Value, json};

use super::fail;
use crate::agent::{self, Ask, Priority, Resume};
use crate::error::{ApiError, ApiResult};
use crate::pipeline::{self, Then};
use crate::state::Shared;
use crate::v2jobs;

/// The most lines of code given with a decision.
const MOST_LINES: usize = 200;
/// The most a question holds, and what was written with it, in characters.
const MOST_QUESTION: usize = 1_000;
const MOST_WRITTEN: usize = 4_000;

/// Where research is asked, as the page names it: on a question kelve
/// asked, by its debrief and key, or on the one question under a part, by
/// its id.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtIn {
    #[serde(default)]
    pub debrief: Option<i64>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub part: Option<i64>,
}

impl AtIn {
    fn at(&self) -> ApiResult<ResearchAt<'_>> {
        match (self.debrief, self.key.as_deref(), self.part) {
            (Some(debrief), Some(key), None) => Ok(ResearchAt::Question { debrief, key }),
            (None, None, Some(id)) => Ok(ResearchAt::Part(id)),
            _ => Err(ApiError::bad_request(
                "Say which question it's for: its debrief and key, or the question under a part.",
            )),
        }
    }
}

/// A `?` line, as the page sends it: where, the question, and what the
/// person had written in answer.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskIn {
    #[serde(flatten)]
    pub at: AtIn,
    pub question: String,
    #[serde(default)]
    pub written: String,
}

/// Research the person lets go of, where it was asked.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgetIn {
    #[serde(flatten)]
    pub at: AtIn,
    pub id: i64,
}

/// The agent's job for a research, by its id.
fn ask_key(id: i64) -> String {
    format!("research:{id}")
}

/// What the agent found, as the page puts it under the question: without
/// the heading it's written under.
fn found_of(answer: &str) -> String {
    let mut lines = answer.trim_start().lines();
    let first = lines.clone().next().unwrap_or_default();
    if first.trim_start().starts_with('#') {
        lines.next();
    }
    lines.collect::<Vec<_>>().join("\n").trim().to_string()
}

/// The research asked where an answer is written, as the page shows it, in
/// the order it was asked.
pub async fn at(app: &Shared, at: &AtIn) -> ApiResult<Vec<ResearchAskView>> {
    let at = at.at()?;
    let here = app.jobs_session_here();
    let mut conn = app.db.acquire().await?;
    let mut out = Vec::new();
    for r in debriefs::research_at(&mut conn, &at).await? {
        let taken = r.state == "running"
            || kelve_store::asks::by_key(&mut conn, &ask_key(r.id))
                .await?
                .is_some_and(|a| a.state == "taken");
        out.push(ResearchAskView {
            id: r.id,
            question: r.question,
            found: r
                .answer
                .as_deref()
                .filter(|_| r.state == "ready")
                .map(found_of),
            looking: taken || here,
            failed: r.state == "failed",
        });
    }
    Ok(out)
}

/// Asks the agent what a `?` line asks, as the person answers: the research
/// as the page shows it.
pub async fn ask_for(app: &Shared, a: &AskIn) -> ApiResult<ResearchAskView> {
    let at = a.at.at()?;
    let question = kelve_core::redact::redact(a.question.trim().trim_start_matches('?').trim());
    if question.is_empty() {
        return Err(ApiError::bad_request(
            "Say what you'd like your agent to find out, after the ?.",
        ));
    }
    let (about, lines) = match at {
        ResearchAt::Question { debrief, key } => crate::teach::about(app, debrief, key).await?,
        ResearchAt::Part(id) => (crate::under_part::about(app, id).await?, String::new()),
    };
    let written = kelve_core::redact::redact(&kelve_core::questions::without_asked(&a.written));
    let id = {
        let mut conn = app.db.acquire().await?;
        debriefs::ask_research_at(
            &mut conn,
            &NewResearch {
                at,
                question: &kelve_core::text::clip(&question, MOST_QUESTION),
                about: &about,
                lines: &lines,
                written: &kelve_core::text::clip(&written, MOST_WRITTEN),
            },
        )
        .await?
    };
    v2jobs::queue(
        app,
        v2jobs::RESEARCH,
        &id.to_string(),
        json!({ "research": id }),
    )
    .await?;
    app.wake.notify_one();
    crate::counts::count(app, "research.asked").await;
    app.publish(ServerEvent::Debriefs);
    Ok(at_one(app, &a.at, id).await?.unwrap_or(ResearchAskView {
        id,
        question,
        found: None,
        looking: app.jobs_session_here(),
        failed: false,
    }))
}

async fn at_one(app: &Shared, a: &AtIn, id: i64) -> ApiResult<Option<ResearchAskView>> {
    Ok(at(app, a).await?.into_iter().find(|r| r.id == id))
}

/// The person let research go: it's gone, and so is the agent's job for it
/// if it isn't done.
pub async fn forget(app: &Shared, f: &ForgetIn) -> ApiResult<()> {
    let at = f.at.at()?;
    let mut conn = app.db.acquire().await?;
    if debriefs::forget_research_at(&mut conn, &at, f.id).await?
        && let Some(job) = kelve_store::asks::by_key(&mut conn, &ask_key(f.id)).await?
    {
        kelve_store::asks::drop(&mut conn, job.id).await?;
    }
    drop(conn);
    app.publish(ServerEvent::Debriefs);
    app.publish(ServerEvent::Asks);
    Ok(())
}

/// The lines of a decision, numbered, from the files as they were handed
/// over: `[{path, from, to}]`, a file whole when it has no `from`.
pub fn lines_text(handed: &[HandedFile], lines: &str) -> String {
    let wanted: Vec<Value> = serde_json::from_str(lines).unwrap_or_default();
    let mut by_file: BTreeMap<String, Vec<(u32, u32)>> = BTreeMap::new();
    for w in &wanted {
        let path = w["path"].as_str().unwrap_or_default().to_string();
        let from = w["from"].as_u64().map_or(1, |n| n as u32);
        let to = w["to"].as_u64().map_or(u32::MAX, |n| n as u32);
        by_file.entry(path).or_default().push((from, to));
    }
    let mut out = String::new();
    let mut given = 0;
    for (path, runs) in by_file {
        let Some(text) = handed
            .iter()
            .find(|f| f.path == path)
            .and_then(|f| f.text.as_deref())
        else {
            continue;
        };
        out.push_str(&format!("--- {path}\n"));
        for (n, line) in text.lines().enumerate() {
            let n = n as u32 + 1;
            if runs.iter().any(|(a, b)| (*a..=*b).contains(&n)) && given < MOST_LINES {
                out.push_str(&format!("{n:>5}  {line}\n"));
                given += 1;
            }
        }
    }
    out
}

/// What the person knows, as `marks.md` says.
pub fn marks(app: &Shared) -> String {
    kelve_core::spec::write(&crate::spec::read(app))
}

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "research": { "type": "string", "description": "What you found, in markdown, in exactly the shape the instructions give." },
        },
        "required": ["research"],
    })
}

/// Whether research is in its shape.
pub fn shape(value: &Value) -> Result<(), String> {
    let text = value["research"].as_str().unwrap_or_default();
    if kelve_core::redact::redact(text) != text {
        return Err(
            "The research seems to hold a secret. Take it out, and hand it in again.".into(),
        );
    }
    kelve_core::debrief::research(text)
        .map(|_| ())
        .map_err(|p| format!("Fix the research, then hand it in again: {}", p.join(" ")))
}

/// The pipeline job: asks for the research its payload names, by its id or
/// the decision's latest, or keeps the answer.
/// A decision or choice as research is given it: its question, the ways
/// the person is weighing, or what else it could have done, what it rests
/// on, and why. Only the fields it has.
pub(crate) fn decision_text(w: &kelve_core::debrief::Decision) -> String {
    let mut fields = vec![format!("- from: {}", w.from.words())];
    if let Some(ask) = &w.ask {
        fields.push(format!("- ask: {ask}"));
    }
    for way in &w.ways {
        fields.push(match &way.here {
            Some(here) => format!("- way: {} {here}", way.text),
            None => format!("- way: {}", way.text),
        });
    }
    if !w.could_have.is_empty() {
        fields.push(format!("- could have: {}", w.could_have.join("; ")));
    }
    if !w.rests_on.is_empty() {
        fields.push(format!("- rests on: {}", w.rests_on.join(", ")));
    }
    format!("### {}\n{}\n\n{}", w.title, fields.join("\n"), w.why)
}

pub async fn job(app: &Shared, payload: &Value) -> pipeline::Result<Then> {
    let id = match (payload["research"].as_i64(), payload["decision"].as_i64()) {
        (Some(id), _) => Some(id),
        (None, Some(decision)) => {
            let mut conn = app.db.acquire().await?;
            store::research_waiting(&mut conn, decision).await?
        }
        _ => None,
    };
    let Some(id) = id else {
        return Ok(Then::Done);
    };
    let mut conn = app.db.acquire().await?;
    let Some(r) = store::research(&mut conn, id).await? else {
        return Ok(Then::Done);
    };
    if r.state == "ready" {
        return Ok(Then::Done);
    }
    // What it's about: kept with it as the person answered, or the decision
    // as its debrief has it.
    let (about, lines, written, opened, title) = match r.decision {
        None => {
            let Some(kept) = debriefs::research_about(&mut conn, id).await? else {
                return Ok(Then::Done);
            };
            drop(conn);
            (
                kept.about,
                kept.lines,
                kept.written,
                None,
                r.question.clone(),
            )
        }
        Some(decision) => {
            let Some(decision) = debriefs::decision(&mut conn, decision).await? else {
                return Ok(Then::Done);
            };
            let Some(d) = debriefs::get(&mut conn, decision.debrief).await? else {
                return Ok(Then::Done);
            };
            let handed = match d.handover {
                Some(h) => handovers::files(&mut conn, h).await?,
                None => Vec::new(),
            };
            // What the work was opened as: "do what's waiting for it" takes this too.
            let opened = match d.handover {
                Some(h) => handovers::get(&mut conn, h).await?.and_then(|h| h.opened),
                None => None,
            };
            drop(conn);
            // The decision or choice as the debrief has it, its fields and
            // why. As it was kept: it passed its checks then, and the work
            // may have moved on.
            let kept = d
                .markdown
                .as_deref()
                .and_then(|m| kelve_core::debrief::read_kept(m).ok())
                .and_then(|read| {
                    read.items()
                        .nth(usize::try_from(decision.number - 1).unwrap_or(usize::MAX))
                        .cloned()
                });
            let about = match &kept {
                Some(w) => decision_text(w),
                None => format!("### {}", decision.title),
            };
            let lines = lines_text(&handed, &decision.lines);
            (about, lines, String::new(), opened, decision.title)
        }
    };
    let material = json!({
        "question": fence("question", &r.question),
        "decision": fence("decision", &about),
        "lines": Some(lines).filter(|l| !l.is_empty()).map(|l| fence("lines", &l)),
        "written": Some(written).filter(|w| !w.trim().is_empty()).map(|w| fence("written", &w)),
        "marks": fence("marks", &marks(app)),
    });
    let answer = agent::ask(
        app,
        &ask_key(id),
        Ask {
            kind: kelve_core::instructions::RESEARCH,
            about: format!("Looking into “{}”", kelve_core::text::clip(&title, 80)),
            opened,
            material,
            schema: schema(),
            priority: Priority::Now,
            follows: None,
        },
        Resume::job(
            v2jobs::RESEARCH,
            // Keyed by the question, as `v2jobs::queue` keys it.
            format!("{}:{}", v2jobs::RESEARCH, id),
            json!({ "decision": r.decision, "research": id }),
        ),
    )
    .await?;
    let Some(answer) = answer else {
        return Ok(Then::Done);
    };
    let text = answer.value["research"].as_str().unwrap_or_default();
    let mut conn = app.db.acquire().await?;
    debriefs::answer_research(&mut conn, id, text)
        .await
        .map_err(|e| fail(ApiError::from(e)))?;
    drop(conn);
    app.publish(kelve_core::views::ServerEvent::Debriefs);
    app.publish(kelve_core::views::ServerEvent::Asks);
    Ok(Then::Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn research_is_given_the_ways_the_person_is_weighing() {
        let d: kelve_core::debrief::Decision = serde_json::from_value(serde_json::json!({
            "title": "Write the waiting by hand", "from": "own", "lines": [], "could_have": [],
            "rests_on": ["Exponential backoff"], "part": null, "skill": "rust",
            "ask": "When does a retry crate earn its place?", "why": "Twenty lines did it.", "line": 1,
            "ways": [
                { "text": "a loop by hand", "here": "[as here](src/retry.rs:1-20)" },
                { "text": "a retry crate, whenever one does the job", "here": null }
            ]
        }))
        .unwrap();
        let text = decision_text(&d);
        assert!(
            text.contains("- ask: When does a retry crate earn its place?"),
            "{text}"
        );
        assert!(
            text.contains("- way: a loop by hand [as here](src/retry.rs:1-20)"),
            "{text}"
        );
        assert!(
            text.contains("- way: a retry crate, whenever one does the job"),
            "{text}"
        );
        // Nothing it hasn't got: no empty "could have".
        assert!(!text.contains("could have"), "{text}");
        assert!(text.ends_with("Twenty lines did it."), "{text}");
    }
}
