//! The one-question loop (round two: boards LoopHandOver and LoopGoDeeper).
//! When work is handed over, kelve asks the one question about it that
//! matters most, from what the person corrected or the agent's most
//! consequential choice, with the agent's draft of the answer under it. The
//! answer becomes a part of the right skill, under the heading the agent
//! drafted, exactly as the person wrote it or took it, and its check starts
//! by itself. "One more" is the next question most worth teaching, from any
//! pile; going deeper in a skill is its pile, a question at a time. Which
//! comes next, and which drop out, is `core::questions`: nothing is counted
//! on screen, and stopping leaves nothing waiting.
//!
//! Every question comes from a debrief the agent wrote as it handed work
//! over: its choices, and what the person corrected, which the learn job
//! keeps in a skill's pile with the question it answers.

use std::collections::HashMap;

use chrono::DateTime;
use kelve_core::Timestamp;
use kelve_core::debrief::{self, Decision, Origin};
use kelve_core::questions::{self as core_questions, Waiting};
use kelve_core::skills::work::WorkKind;
use kelve_core::skills::{self, PartKey, SectionKind, Skill};
use kelve_core::views::{
    AnsweredView, CheckProgress, DebriefLineKind, PartCheck, QuestionFrom, QuestionPage,
    QuestionView, ServerEvent, SkillTarget, TeachWaiting,
};
use kelve_store::candidates::{self, NewCandidate, NewEvidence};
use kelve_store::questions as met;
use kelve_store::teach as store;
use serde::Deserialize;

use crate::agent_loop::files;
use crate::error::{ApiError, ApiResult};
use crate::skills_sync::{dir_of, section_kept};
use crate::state::Shared;

/// How far back piles are read, in days: a question unseen for two weeks
/// drops out (`core::questions`), so this only bounds the reading.
const DAYS: i64 = 30;
/// The most debriefs read for it.
const MOST_DEBRIEFS: i64 = 60;
/// The most an answer holds, in characters.
const MOST_ANSWER: usize = 4_000;
/// What kelve asks of a correction the learn job drew no question from.
const ASKED: &str = "What should I do next time?";

fn day_text(day: chrono::NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

/// A skill's title, as people read it: a kind of work's label, or its name.
pub fn title_of(name: &str) -> String {
    WorkKind::of(name)
        .map(|w| w.label().to_string())
        .unwrap_or_else(|| {
            let words = name.replace('-', " ");
            let mut c = words.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
}

fn target(name: &str, new: bool) -> SkillTarget {
    SkillTarget {
        name: name.to_string(),
        title: title_of(name),
        new,
    }
}

/// A question gathered from a debrief, with the skill its answer goes in.
#[derive(Clone)]
struct Gathered {
    debrief: i64,
    key: String,
    skill: SkillTarget,
    /// What a new skill is for, as the agent said.
    about: Option<String>,
    /// The candidate a correction is kept as.
    caught: Option<i64>,
    /// The choice's title, as the debrief keeps its decisions.
    title: String,
    corrected: bool,
    size: u32,
    made: i64,
    root: String,
    work: String,
    context: String,
    question: String,
    draft: String,
    heading: String,
    section: SectionKind,
    code_gone: bool,
    /// Its place in its debrief: what the person corrected, then the
    /// agent's questions in the order it gave them, the one that matters
    /// most first.
    at: usize,
}

impl Gathered {
    fn project(&self) -> String {
        std::path::Path::new(&self.root)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

/// The skill a choice goes in: the person's pick, kept as they taught it;
/// else the one the agent named, if they have it, or as a new skill with
/// what it's for; else a kind of work's skill; else the one its files are.
fn skill_of(
    picked: Option<&str>,
    d: Option<&Decision>,
    have: &[String],
    fallback: &SkillTarget,
) -> (SkillTarget, Option<String>) {
    if let Some(p) = picked.filter(|p| !p.is_empty() && *p != crate::debriefs::NEW_SKILL) {
        return (target(p, !have.iter().any(|h| h == p)), None);
    }
    if let Some(named) = d.and_then(|d| d.skill.as_deref()) {
        if have.iter().any(|h| h == named) {
            return (target(named, false), None);
        }
        if let Some(about) = d.and_then(|d| d.about.clone()) {
            return (target(named, true), Some(about));
        }
        if WorkKind::of(named).is_some() {
            return (target(named, true), None);
        }
    }
    let new = !have.contains(&fallback.name);
    (target(&fallback.name, new), None)
}

/// Whether the code a question is about has changed or gone: its file is
/// gone, or fewer than half the lines it added are still in it.
fn code_gone(root: &str, path: Option<&str>, added: &[String]) -> bool {
    let Some(path) = path.filter(|p| !p.is_empty() && !root.is_empty()) else {
        return false;
    };
    let file = std::path::Path::new(root).join(path);
    let Ok(text) = std::fs::read_to_string(&file) else {
        return !file.exists();
    };
    let lines: Vec<&String> = added.iter().filter(|l| l.trim().len() > 3).collect();
    if lines.is_empty() {
        return false;
    }
    let kept = lines.iter().filter(|l| text.contains(l.trim())).count();
    kept * 2 < lines.len()
}

fn waiting_blank() -> Waiting {
    Waiting {
        debrief: 0,
        key: String::new(),
        skill: String::new(),
        question: String::new(),
        heading: String::new(),
        corrected: false,
        size: 0,
        benchmarked: false,
        made: 0,
        seen: None,
        skipped: 0,
        code_gone: false,
    }
}

/// Every question waiting in a skill's pile, not yet answered.
async fn gather(app: &Shared) -> ApiResult<Vec<Gathered>> {
    let since = kelve_store::now() - DAYS * 24 * 60 * 60 * 1000;
    let rows = {
        let mut conn = app.db.acquire().await?;
        kelve_store::home::debriefs_since(&mut conn, since, MOST_DEBRIEFS).await?
    };
    // A sent debrief's choices were gone through on its page; what the
    // person corrected since can still wait in it, in its skill's pile.
    let ready: Vec<_> = rows
        .into_iter()
        .filter(|d| d.state == "ready" || d.state == "sent")
        .collect();
    let ids: Vec<i64> = ready.iter().map(|d| d.id).collect();
    let done = {
        let mut conn = app.db.acquire().await?;
        store::done(&mut conn, &ids).await?
    };
    let mut items = Vec::new();
    for row in &ready {
        let v = match crate::debriefs::view_unopened(app, row.id).await {
            Ok(v) => v,
            Err(e) => {
                tracing::info!(debrief = row.id, error = %e.message, "a debrief couldn't be read for its questions");
                continue;
            }
        };
        let parsed = row
            .markdown
            .as_deref()
            .and_then(|m| debrief::read_kept(m).ok())
            .map(|d| d.approach)
            .unwrap_or_default();
        let (teachings, caught) = {
            let mut conn = app.db.acquire().await?;
            (
                kelve_store::debriefs::teachings(&mut conn, row.id).await?,
                candidates::of_debrief(&mut conn, row.id).await?,
            )
        };
        let have: Vec<String> = files::all(app, Some(&row.root))
            .into_iter()
            .map(|s| s.name)
            .collect();
        // Answered, or added on the round-one page: never asked again.
        let waits = |key: &str| {
            !done
                .iter()
                .any(|d| d.debrief == row.id && d.key == key && d.how == "added")
                && !teachings
                    .iter()
                    .any(|t| t.key == key && t.taught && t.candidate.is_some())
        };
        let picked = |key: &str| {
            teachings
                .iter()
                .find(|t| t.key == key)
                .map(|t| t.target.clone())
        };
        // What the person corrected, as the agent asked it in the debrief:
        // the learn job's pile of the same correction is the same question.
        let said: Vec<&Decision> = parsed.iter().filter(|d| d.from != Origin::Own).collect();
        for c in &v.caught {
            let key = format!("caught:{}", c.id);
            if c.left || !waits(&key) {
                continue;
            }
            let kept = caught.iter().find(|k| k.id == c.id);
            let question = kept
                .map(|k| k.question.trim().to_string())
                .filter(|q| !q.is_empty())
                .unwrap_or_else(|| ASKED.to_string());
            let twin = said.iter().any(|d| {
                core_questions::covered(
                    &Waiting {
                        question: question.clone(),
                        heading: c.heading.clone(),
                        ..waiting_blank()
                    },
                    &[
                        d.heading.clone().unwrap_or_default(),
                        d.ask.clone().unwrap_or_default(),
                    ],
                )
            });
            if twin {
                continue;
            }
            let (skill, about) = skill_of(picked(&key).as_deref(), None, &have, &c.teaching.skill);
            let context = match c.kind.as_str() {
                "edit" => format!(
                    "You changed my work after I handed it over: {}",
                    c.said.trim()
                ),
                _ => format!("You told me: “{}”", c.said.trim()),
            };
            items.push(Gathered {
                debrief: row.id,
                key,
                skill,
                about,
                caught: Some(c.id),
                title: c.heading.clone(),
                corrected: true,
                size: 0,
                made: row.made_at,
                root: row.root.clone(),
                work: v.title.clone(),
                context,
                question,
                draft: c.teaching.draft.clone(),
                heading: c.heading.clone(),
                section: SectionKind::WatchOutFor,
                code_gone: false,
                at: 0,
            });
        }
        for a in v.approach.iter().filter(|_| row.state == "ready") {
            let key = crate::debriefs::approach_key(&a.title);
            if !waits(&key) {
                continue;
            }
            let d = parsed.iter().find(|d| d.title == a.title);
            let Some(fallback) = a.teaching.as_ref().map(|t| t.skill.clone()) else {
                continue;
            };
            let (skill, about) = skill_of(picked(&key).as_deref(), d, &have, &fallback);
            let added: Vec<String> = a
                .code
                .iter()
                .filter(|l| l.kind == DebriefLineKind::Added)
                .map(|l| l.text.clone())
                .collect();
            // A debrief kept from before drafts were asked for starts from
            // the way the agent took.
            let draft = d
                .and_then(|d| d.draft.clone())
                .or_else(|| {
                    a.ways.first().map(|w| {
                        let t = w.text.trim().trim_end_matches(['.', ';', ':', ',']);
                        let mut c = t.chars();
                        c.next()
                            .map(|f| format!("{}{}.", f.to_uppercase(), c.as_str()))
                            .unwrap_or_default()
                    })
                })
                .unwrap_or_default();
            items.push(Gathered {
                debrief: row.id,
                key,
                skill,
                about,
                caught: None,
                title: a.title.clone(),
                corrected: a.from != Origin::Own,
                size: d.map_or(0, Decision::size),
                made: row.made_at,
                root: row.root.clone(),
                work: v.title.clone(),
                context: a.why.clone(),
                question: a.ask.clone().unwrap_or_else(|| a.title.clone()),
                draft,
                heading: a.heading.clone().unwrap_or_else(|| a.title.clone()),
                section: a.section.unwrap_or(SectionKind::HowYouLikeIt),
                code_gone: code_gone(&row.root, a.path.as_deref(), &added),
                at: 1 + parsed
                    .iter()
                    .position(|p| p.title == a.title)
                    .unwrap_or(parsed.len()),
            });
        }
    }
    Ok(items)
}

/// The skill on disk the person has by a name: their own, or a project's.
fn on_disk(app: &Shared, name: &str, roots: &[String]) -> Option<files::OnDisk> {
    files::one(app, "", name).or_else(|| roots.iter().find_map(|r| files::one(app, r, name)))
}

/// The questions in order, the next to ask first, each with how many pieces
/// of work it came up in: those that dropped out are gone.
async fn ranked(app: &Shared, items: &[Gathered]) -> ApiResult<Vec<(usize, u32)>> {
    let mut ids: Vec<i64> = items.iter().map(|i| i.debrief).collect();
    ids.sort_unstable();
    ids.dedup();
    let found = {
        let mut conn = app.db.acquire().await?;
        met::met(&mut conn, &ids).await?
    };
    let waiting: Vec<Waiting> = items
        .iter()
        .map(|i| {
            let m = found
                .iter()
                .find(|m| m.debrief == i.debrief && m.key == i.key);
            Waiting {
                debrief: i.debrief,
                key: i.key.clone(),
                skill: i.skill.name.clone(),
                question: i.question.clone(),
                heading: i.heading.clone(),
                corrected: i.corrected,
                size: i.size,
                benchmarked: core_questions::benchmarked(&i.skill.name),
                made: i.made,
                seen: m.and_then(|m| m.seen_at),
                skipped: m.map_or(0, |m| u32::try_from(m.skipped).unwrap_or(u32::MAX)),
                code_gone: i.code_gone,
            }
        })
        .collect();
    // Each skill's parts as its file has them now, read once.
    let mut parts: HashMap<String, Vec<String>> = HashMap::new();
    for i in items {
        if parts.contains_key(&i.skill.name) {
            continue;
        }
        let headings = on_disk(app, &i.skill.name, std::slice::from_ref(&i.root))
            .map(|d| {
                Skill::parse(&d.text)
                    .parts()
                    .into_iter()
                    .map(|p| p.heading)
                    .collect()
            })
            .unwrap_or_default();
        parts.insert(i.skill.name.clone(), headings);
    }
    let now = kelve_store::now();
    Ok(core_questions::rank(
        &waiting,
        &|s| parts.get(s).cloned().unwrap_or_default(),
        now,
    )
    .into_iter()
    .map(|r| (r.at, u32::try_from(r.recurs()).unwrap_or(u32::MAX)))
    .collect())
}

/// A question as the page shows it. `first`: the first run waits for its
/// first answer, so an answer in a kind with a verified benchmark makes the
/// first skill.
fn view_of(i: &Gathered, recurs: u32, first: bool) -> QuestionView {
    QuestionView {
        debrief: i.debrief,
        key: i.key.clone(),
        skill: i.skill.clone(),
        file: format!("{}/SKILL.md", i.skill.name),
        from: if i.corrected {
            QuestionFrom::Corrected
        } else {
            QuestionFrom::Choice
        },
        work: i.work.clone(),
        project: i.project(),
        at: Timestamp(DateTime::from_timestamp_millis(i.made).unwrap_or_default()),
        recurs,
        context: i.context.clone(),
        question: i.question.clone(),
        draft: i.draft.clone(),
        heading: i.heading.clone(),
        section: i.section,
        first_skill: first && core_questions::benchmarked(&i.skill.name),
    }
}

/// The skills with questions waiting, the one with the best question first.
fn piles(items: &[Gathered], order: &[(usize, u32)]) -> Vec<TeachWaiting> {
    let mut out: Vec<TeachWaiting> = Vec::new();
    for (at, _) in order {
        let i = &items[*at];
        if !out.iter().any(|w| w.skill.name == i.skill.name) {
            out.push(TeachWaiting {
                skill: i.skill.clone(),
                first: i.question.clone(),
            });
        }
    }
    out
}

/// The skills with questions waiting, the one to go deeper in next first.
pub async fn waiting(app: &Shared) -> ApiResult<Vec<TeachWaiting>> {
    let items = gather(app).await?;
    let order = ranked(app, &items).await?;
    Ok(piles(&items, &order))
}

/// For home: the skills with questions waiting, and which skills' piles
/// each piece of work added to, with how many.
pub async fn home(
    app: &Shared,
) -> ApiResult<(Vec<TeachWaiting>, HashMap<i64, Vec<(SkillTarget, u32)>>)> {
    let items = gather(app).await?;
    let order = ranked(app, &items).await?;
    let mut by: HashMap<i64, Vec<(SkillTarget, u32)>> = HashMap::new();
    for (at, _) in &order {
        let i = &items[*at];
        let piles = by.entry(i.debrief).or_default();
        match piles.iter_mut().find(|(s, _)| s.name == i.skill.name) {
            Some((_, n)) => *n += 1,
            None => piles.push((i.skill.clone(), 1)),
        }
    }
    Ok((piles(&items, &order), by))
}

/// A question, as the page names it.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    pub debrief: i64,
    pub key: String,
}

/// What "One more" asks for: the next question, from a skill's pile when
/// going deeper in it, else any, and not one this visit has had.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NextIn {
    #[serde(default)]
    pub skill: Option<String>,
    #[serde(default)]
    pub not: Vec<Named>,
}

/// The question page at the hand-over: the work's own question, the one
/// that matters most; that the agent is still writing it; or none, when
/// there's nothing worth asking.
pub async fn handed_over(app: &Shared, debrief: i64) -> ApiResult<QuestionPage> {
    let row = {
        let mut conn = app.db.acquire().await?;
        kelve_store::debriefs::get(&mut conn, debrief)
            .await?
            .ok_or_else(|| ApiError::not_found("There’s no work handed over by that number."))?
    };
    let work = if row.title.trim().is_empty() {
        crate::debriefs::view_unopened(app, debrief)
            .await
            .map(|v| v.title)
            .unwrap_or_default()
    } else {
        row.title.clone()
    };
    // When it was last handed over: work brought up to date is the same work.
    let at = Some(Timestamp(
        DateTime::from_timestamp_millis(row.updated_at).unwrap_or_default(),
    ));
    let writing = row.state == "waiting" || row.state == "writing";
    let stopped = row.state == "failed";
    let question = if writing {
        None
    } else {
        // The work's own question: what the person corrected, else the one
        // the agent put first, as it matters most; of those still waiting.
        // Never re-ranked: the ranking is for One more and going deeper.
        let items = gather(app).await?;
        let order = ranked(app, &items).await?;
        let mut own: Vec<(usize, u32)> = order
            .into_iter()
            .filter(|(at, _)| items[*at].debrief == debrief)
            .collect();
        own.sort_by_key(|(at, _)| (!items[*at].corrected, items[*at].at));
        let waiting = crate::first_run::waiting(app).await?;
        // The first run's question: the first in a kind with a verified
        // benchmark, when the work's own first isn't, and its kind is the
        // first skill, so what the page says it goes into is so.
        let first_run = waiting == Some(debrief);
        let verified = |at: usize| core_questions::benchmarked(&items[at].skill.name);
        let picked = own
            .iter()
            .find(|(at, _)| !first_run || verified(*at))
            .or(own.first())
            .copied();
        if let Some((at, _)) = picked.filter(|(at, _)| first_run && verified(*at)) {
            crate::first_run::chose(app, &items[at].skill.name).await?;
        }
        picked.map(|(at, recurs)| view_of(&items[at], recurs, waiting.is_some()))
    };
    Ok(QuestionPage {
        work: Some(work).filter(|w| !w.trim().is_empty()),
        at,
        writing,
        stopped,
        question,
        pile: None,
    })
}

/// The next question: from a skill's pile, or any; not one this visit has
/// had. Going deeper in a skill is this, for its pile.
pub async fn next(app: &Shared, asked: &NextIn) -> ApiResult<QuestionPage> {
    let items = gather(app).await?;
    let order = ranked(app, &items).await?;
    let first = crate::first_run::waiting(app).await?.is_some();
    let question = order
        .into_iter()
        .filter(|(at, _)| {
            let i = &items[*at];
            asked.skill.as_deref().is_none_or(|s| s == i.skill.name)
                && !asked
                    .not
                    .iter()
                    .any(|n| n.debrief == i.debrief && n.key == i.key)
        })
        .map(|(at, recurs)| view_of(&items[at], recurs, first))
        .next();
    Ok(QuestionPage {
        work: None,
        at: None,
        writing: false,
        stopped: false,
        question,
        pile: asked.skill.as_deref().map(title_of),
    })
}

/// A question was shown: two weeks unseen, it drops out.
pub async fn seen(app: &Shared, q: &Named) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    met::seen(&mut conn, q.debrief, &q.key).await?;
    let key = format!("{}:{}", q.debrief, q.key);
    crate::counts::count_once_on(app, &mut conn, "questions.asked", &key).await;
    Ok(())
}

/// A question was let go with Esc: twice, it drops out.
pub async fn skip(app: &Shared, q: &Named) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    met::skip(&mut conn, q.debrief, &q.key).await?;
    crate::counts::count_on(app, &mut conn, "questions.letgo").await;
    drop(conn);
    app.publish(ServerEvent::Debriefs);
    Ok(())
}

/// An answer, as the page sends it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerIn {
    pub debrief: i64,
    pub key: String,
    pub answer: String,
}

/// The question an answer is to, gathered: or the person is told to reload.
async fn item_of(app: &Shared, debrief: i64, key: &str) -> ApiResult<Gathered> {
    gather(app)
        .await?
        .into_iter()
        .find(|i| i.debrief == debrief && i.key == key)
        .ok_or_else(|| {
            ApiError::not_found("That question isn’t waiting any more. Reload the page.")
        })
}

/// What a question is about, for research the person asks as they answer
/// it: the choice as its debrief has it, with kelve's question, or what they
/// corrected; and the choice's lines, numbered, when it has any.
pub(crate) async fn about(app: &Shared, debrief: i64, key: &str) -> ApiResult<(String, String)> {
    let i = item_of(app, debrief, key).await?;
    if i.caught.is_some() {
        let about = format!(
            "### {}\n- from: what the person corrected\n- ask: {}\n\n{}",
            i.heading, i.question, i.context
        );
        return Ok((about, String::new()));
    }
    let (row, decisions, handed) = {
        let mut conn = app.db.acquire().await?;
        let row = kelve_store::debriefs::get(&mut conn, debrief)
            .await?
            .ok_or_else(|| ApiError::not_found("There’s no work handed over by that number."))?;
        let decisions = kelve_store::debriefs::decisions(&mut conn, debrief).await?;
        let handed = match row.handover {
            Some(h) => kelve_store::handovers::files(&mut conn, h).await?,
            None => Vec::new(),
        };
        (row, decisions, handed)
    };
    let written = row
        .markdown
        .as_deref()
        .and_then(|m| debrief::read_kept(m).ok())
        .and_then(|d| d.approach.into_iter().find(|d| d.title == i.title));
    let about = match &written {
        Some(w) => crate::agent_loop::research::decision_text(w),
        None => format!("### {}\n- ask: {}\n\n{}", i.title, i.question, i.context),
    };
    let lines = decisions
        .iter()
        .find(|d| d.title == i.title)
        .map(|d| crate::agent_loop::research::lines_text(&handed, &d.lines))
        .unwrap_or_default();
    Ok((about, lines))
}

/// What's said when the skill has a part by that heading already.
fn taken(name: &str, heading: &str) -> ApiError {
    ApiError::conflict(format!(
        "The {} skill has a part called “{heading}” already. Change that part on the skills page, or let this question go.",
        title_of(name)
    ))
}

/// Makes the skill a first answer goes into, when the person hasn't got
/// it: a kind of work's, as kelve starts those, or a new one with what the
/// agent said it's for. Where it is ('' for the person's own) and its id.
async fn make_skill(app: &Shared, i: &Gathered) -> ApiResult<(String, Option<i64>)> {
    let name = &i.skill.name;
    if let Some(d) = on_disk(app, name, std::slice::from_ref(&i.root)) {
        let id = files::sync(app, &d.root, &d.name).await?;
        return Ok((d.root, id));
    }
    if let Some(p) = skills::name_problem(name) {
        return Err(ApiError::bad_request(p));
    }
    let text = match WorkKind::of(name) {
        Some(kind) => kelve_core::learn::like_draft(kind),
        None => {
            let about = i
                .about
                .clone()
                .unwrap_or_else(|| format!("Use when {} comes up.", title_of(name).to_lowercase()));
            kelve_core::learn::new_skill_text(name, &about)
        }
    };
    crate::skills_home::write(&dir_of(app, ""), name, &text).map_err(|e| {
        tracing::warn!(error = %e, "couldn't write a skill");
        ApiError::internal(format!("couldn't write the {name} skill"))
    })?;
    let id = files::sync(app, "", name).await?;
    Ok((String::new(), id))
}

/// An answer, as a skill holds it: the person's words exactly, secrets
/// masked; or what kelve says is wrong with it.
pub fn answer_text(answer: &str) -> ApiResult<String> {
    if answer.chars().count() > MOST_ANSWER {
        return Err(ApiError::bad_request(format!(
            "That’s too long for one part of a skill. Say it in at most {MOST_ANSWER} characters."
        )));
    }
    // A `?` line asked the agent something: it's never part of the answer.
    let answer = kelve_core::questions::without_asked(answer);
    let body = kelve_core::learn::taught_text(&kelve_core::redact::redact(&answer));
    if body.trim().is_empty() {
        return Err(ApiError::bad_request(
            "There’s no answer yet. Take the draft with Tab, or write your own.",
        ));
    }
    Ok(body)
}

/// Answers a question: the answer becomes a part of the skill, under the
/// agent's heading, as written, at once. When kelve's own checks find the
/// part needs one more thing, it asks it under the part, and the part's
/// check starts once that's settled; else its check starts now.
pub async fn answer(app: &Shared, a: &AnswerIn) -> ApiResult<AnsweredView> {
    let i = item_of(app, a.debrief, &a.key).await?;
    // The first answer: the first skill is the one it goes into, when that
    // has a verified benchmark.
    let first = crate::first_run::waiting(app).await?.is_some();
    let name = i.skill.name.clone();
    let body = answer_text(&a.answer)?;
    let heading = i.heading.trim().to_string();
    if let Some(d) = on_disk(app, &name, std::slice::from_ref(&i.root))
        && Skill::parse(&d.text).part(&heading).is_some()
    {
        return Err(taken(&name, &heading));
    }
    let (root, skill_id) = make_skill(app, &i).await?;
    let (body, reference) = kelve_core::learn::taught_part(&body, &heading);
    if let Some((file, text)) = &reference {
        let path = dir_of(app, &root).join(&name).join(file);
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, text));
        if let Err(e) = written {
            tracing::warn!(error = %e, "couldn't write a skill's reference");
        }
    }
    let section = section_kept(i.section);
    let candidate = {
        let mut conn = app.db.acquire().await?;
        let id = match i.caught {
            // What the person corrected is a candidate already: it becomes
            // what they answered.
            Some(c) => {
                candidates::reword(&mut conn, c, &files::part_markdown(&heading, &body)).await?;
                sqlx::query("update candidates set heading = ?, skill = ?, work = ?, section = ? where id = ?")
                    .bind(&heading)
                    .bind(skill_id)
                    .bind(if skill_id.is_none() { name.as_str() } else { "" })
                    .bind(section)
                    .bind(c)
                    .execute(&mut *conn)
                    .await?;
                c
            }
            None => {
                let id = candidates::add(
                    &mut conn,
                    &NewCandidate {
                        skill: skill_id,
                        work: if skill_id.is_none() { &name } else { "" },
                        section,
                        heading: &heading,
                        body: &files::part_markdown(&heading, &body),
                        part: None,
                        relation: "new",
                        debrief: Some(i.debrief),
                    },
                )
                .await?;
                let decision = kelve_store::debriefs::decisions(&mut conn, i.debrief)
                    .await?
                    .into_iter()
                    .find(|d| d.title == i.title)
                    .map(|d| d.id);
                candidates::add_evidence(
                    &mut conn,
                    &NewEvidence {
                        kind: "decision",
                        part: None,
                        candidate: Some(id),
                        session: "",
                        root: &root,
                        handover: None,
                        path: "",
                        decision,
                        text: "You answered this.",
                    },
                )
                .await?;
                id
            }
        };
        sqlx::query(
            "update candidates set state = 'proposed' where id = ? and state <> 'accepted'",
        )
        .bind(id)
        .execute(&mut *conn)
        .await?;
        kelve_store::debriefs::teach(
            &mut conn,
            i.debrief,
            &kelve_store::debriefs::Teaching {
                key: a.key.clone(),
                words: body.clone(),
                taught: true,
                target: name.clone(),
                candidate: None,
            },
        )
        .await?;
        kelve_store::debriefs::taught_as(&mut conn, i.debrief, &a.key, id).await?;
        id
    };
    let edit = match files::apply(app, candidate).await {
        Ok(Some(edit)) => edit,
        // Not added: the question waits as it was.
        failed => {
            let mut conn = app.db.acquire().await?;
            kelve_store::debriefs::untaught(&mut conn, i.debrief, &a.key).await?;
            if i.caught.is_none() {
                candidates::decide(&mut conn, candidate, "dismissed", None).await?;
            }
            return Err(match failed {
                Err(e) => e,
                _ => taken(&name, &heading),
            });
        }
    };
    {
        let mut conn = app.db.acquire().await?;
        store::decide(
            &mut conn,
            i.debrief,
            &a.key,
            &name,
            "added",
            Some(edit),
            &day_text(app.config.today()),
        )
        .await?;
    }
    if first {
        crate::first_run::chose(app, &name).await?;
    }
    crate::counts::count(app, "parts.made").await;
    let draft = a.answer.trim() == i.draft.trim() && !i.draft.trim().is_empty();
    crate::counts::count(
        app,
        if draft {
            "answers.draft"
        } else {
            "answers.own"
        },
    )
    .await;
    app.publish(ServerEvent::Skills);
    app.publish(ServerEvent::Debriefs);
    // kelve's own checks of the part as written: left hanging, too short to
    // act on, or, in a skill about code, naming nothing to use or do, one
    // question under it; else its check, now. Whether it has an example is
    // asked only of a part a check found changed nothing, on the skills
    // page, so the loop stays one question.
    let asked = match core_questions::of_part(&heading, &body, &name).filter(|(r, _)| {
        matches!(
            r,
            core_questions::Reason::Hanging
                | core_questions::Reason::Short
                | core_questions::Reason::Vague
        )
    }) {
        Some((reason, question)) => {
            crate::under_part::ask(
                app,
                &crate::under_part::Asking {
                    skill: &name,
                    root: &root,
                    heading: &heading,
                    reason,
                    question: Some(&question),
                    debrief: Some(i.debrief),
                    key: Some(&a.key),
                },
            )
            .await?
        }
        None => None,
    };
    let held = match asked {
        Some(_) => None,
        None => start_check(app, &root, &name, &heading).await,
    };
    let mut view = answered(app, &root, &name, &heading).await?;
    view.held = held;
    Ok(view)
}

/// Starts a part's check, as a job for the jobs session, through the
/// check's own way in (`skill_checks::start`): or why it can't start, in a
/// sentence.
pub async fn start_check(app: &Shared, root: &str, name: &str, heading: &str) -> Option<String> {
    // How you work isn't checked: there's nothing to start, or to say of it.
    if crate::how_you_work::is(root, name) {
        return None;
    }
    let id = match files::sync(app, root, name).await {
        Ok(Some(id)) => id,
        Ok(None) => return None,
        Err(e) => return Some(e.message),
    };
    let skill = {
        let mut conn = app.db.acquire().await.ok()?;
        kelve_store::skills::get(&mut conn, id).await.ok()??
    };
    let key = PartKey::new(name, heading).to_string();
    match crate::skill_checks::start(app, &skill, &[key], None).await {
        Ok(_) => {
            app.publish(ServerEvent::Skills);
            app.publish(ServerEvent::Asks);
            None
        }
        Err(e) => Some(e.message),
    }
}

/// A part the person answered, as the question page shows it: the part as
/// its skill has it now, and how its check stands.
pub async fn answered(
    app: &Shared,
    root: &str,
    name: &str,
    heading: &str,
) -> ApiResult<AnsweredView> {
    let disk = files::one(app, root, name)
        .ok_or_else(|| ApiError::not_found("That skill isn’t there any more."))?;
    let part = Skill::parse(&disk.text)
        .part(heading)
        .ok_or_else(|| ApiError::not_found("That part isn’t in the skill any more."))?;
    let skill = files::sync(app, root, name).await?;
    let (check, hint, progress, verdict) = match skill {
        Some(skill) => check_of(app, skill, &part.heading).await?,
        None => (PartCheck::NotChecked, String::new(), None, None),
    };
    // Its skill's check while it's on, as the skills page has it, so both
    // say the same.
    let run = match skill {
        Some(skill) if matches!(check, PartCheck::Waiting | PartCheck::Checking) => {
            crate::skill_checks::running(app, skill).await?
        }
        _ => None,
    };
    let ask = crate::under_part::of_part(app, name, root, &part.heading).await?;
    Ok(AnsweredView {
        skill: target(name, false),
        file: format!("{name}/SKILL.md"),
        key: PartKey::new(name, &part.heading).to_string(),
        heading: part.heading,
        body: part.body,
        check,
        hint,
        progress,
        held: None,
        ask,
        verdict,
        run,
    })
}

/// How a part's check stands, what it found, how far it's got while it
/// runs (never "0 of 0": none till a past task is picked), and its verdict.
pub async fn check_of(
    app: &Shared,
    skill: i64,
    heading: &str,
) -> ApiResult<(
    PartCheck,
    String,
    Option<CheckProgress>,
    Option<kelve_core::views::PartVerdict>,
)> {
    let mut conn = app.db.acquire().await?;
    let key = skills::normalise(heading);
    let Some(row) = kelve_store::skills::parts(&mut conn, skill, false)
        .await?
        .into_iter()
        .find(|r| r.key == key)
    else {
        return Ok((PartCheck::NotChecked, String::new(), None, None));
    };
    let being_done = crate::skill_checks::being_done(&mut conn, skill).await?;
    let held = crate::your_agent::held_of(&mut conn, skill).await?;
    let check = crate::your_agent::check_of(
        &row.state,
        being_done.contains(&row.id),
        held.get(&row.id).map_or(0, |h| h.0),
    );
    let progress = if matches!(check, PartCheck::Waiting | PartCheck::Checking) {
        let (done, of) = kelve_store::checking::progress(&mut conn, row.id).await?;
        (of > 0).then(|| CheckProgress {
            done: u32::try_from(done).unwrap_or(0),
            of: u32::try_from(of).unwrap_or(0),
        })
    } else {
        None
    };
    let verdict = crate::skill_checks::verdict_of(&mut conn, &row).await?;
    let hint = match check {
        PartCheck::Works | PartCheck::NoDifference | PartCheck::Failed => {
            row.note.clone().unwrap_or_default()
        }
        _ => String::new(),
    };
    Ok((check, hint, progress, verdict))
}

/// A part, as the page follows it: its skill, and its key.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartIn {
    pub skill: String,
    pub key: String,
}

/// A part the person answered, by its key, as it stands now.
pub async fn part(app: &Shared, p: &PartIn) -> ApiResult<AnsweredView> {
    let heading_key = p.key.split_once('#').map_or(p.key.as_str(), |(_, h)| h);
    let roots: Vec<String> = {
        let mut conn = app.db.acquire().await?;
        kelve_store::skills::all(&mut conn, "made")
            .await?
            .into_iter()
            .filter(|s| s.name == p.skill)
            .map(|s| s.root)
            .collect()
    };
    let disk = on_disk(app, &p.skill, &roots)
        .ok_or_else(|| ApiError::not_found("That skill isn’t there any more."))?;
    let heading = Skill::parse(&disk.text)
        .parts()
        .into_iter()
        .find(|x| x.key == skills::normalise(heading_key))
        .map(|x| x.heading)
        .ok_or_else(|| ApiError::not_found("That part isn’t in the skill any more."))?;
    answered(app, &disk.root, &p.skill, &heading).await
}

/// Takes back what an answer added: the skill as it was, and the question
/// waits again.
pub async fn undo(app: &Shared, edit: i64) -> ApiResult<()> {
    files::undo(app, edit).await?;
    let mut conn = app.db.acquire().await?;
    if let Some((debrief, key)) = store::undo(&mut conn, edit).await? {
        kelve_store::debriefs::untaught(&mut conn, debrief, &key).await?;
    }
    drop(conn);
    app.publish(ServerEvent::Skills);
    app.publish(ServerEvent::Debriefs);
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_choice_goes_where_the_person_or_the_agent_said() {
        let have = vec!["rust".to_string()];
        let fallback = target("rust", false);
        assert_eq!(
            skill_of(Some("tests"), None, &have, &fallback).0,
            target("tests", true)
        );
        let mut d: Decision = serde_json::from_value(serde_json::json!({
            "title": "t", "from": "own", "lines": [], "could_have": [], "rests_on": [], "part": null,
            "skill": "tests", "ask": null, "why": "", "line": 1,
            "about": "Use when writing tests."
        }))
        .unwrap();
        let (s, about) = skill_of(None, Some(&d), &have, &fallback);
        assert_eq!(
            (s, about.as_deref()),
            (target("tests", true), Some("Use when writing tests."))
        );
        d.about = None;
        assert_eq!(
            skill_of(None, Some(&d), &have, &fallback).0,
            target("rust", false)
        );
        d.skill = Some("python".into());
        assert_eq!(
            skill_of(None, Some(&d), &have, &fallback).0,
            target("python", true)
        );
    }

    #[test]
    fn a_questions_code_is_gone_when_its_file_is_or_most_of_its_lines_are() {
        let root = std::env::temp_dir().join(format!("kelve-gone-{}", std::process::id()));
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join("src/a.rs"),
            "fn walk() {\n    for e in WalkDir::new(root) {}\n}\n",
        )
        .unwrap();
        let r = root.to_string_lossy().to_string();
        let lines = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(!code_gone(
            &r,
            Some("src/a.rs"),
            &lines(&["    for e in WalkDir::new(root) {}"])
        ));
        assert!(code_gone(
            &r,
            Some("src/a.rs"),
            &lines(&["    read_dir(dir)?", "    recurse(dir)"])
        ));
        assert!(code_gone(
            &r,
            Some("src/gone.rs"),
            &lines(&["anything at all"])
        ));
        // Nothing to go by: it stays.
        assert!(!code_gone(&r, None, &lines(&["x"])));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_answer_is_kept_as_written_and_an_empty_one_is_refused() {
        assert_eq!(
            answer_text("Use `walkdir` with a `max_depth`.").unwrap(),
            "Use `walkdir` with a `max_depth`."
        );
        assert!(answer_text("   ").is_err());
        assert!(answer_text(&"a".repeat(MOST_ANSWER + 1)).is_err());
    }
}
