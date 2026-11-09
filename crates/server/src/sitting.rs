//! The day's sitting (docs/skills.md, "Once a day"): one debrief of the day's
//! work, today's debrief page, at `debrief/today`. Its choices are those
//! waiting in every debrief not sent, ranked and merged in `core::sitting`;
//! each keeps its place in its own debrief, so what the person teaches here
//! is taught there, by the same calls, and sending the sitting sends those
//! debriefs, to the same learning and checks as any debrief. Paths in it are
//! under a folder for each piece of work, named by its debrief's number.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, NaiveDate, Utc};
use kelve_core::debrief::Origin;
use kelve_core::sitting::{self as rank, Choice, Plan, Source};
use kelve_core::views::{
    CaughtView, CodeFound, CodePlaces, DebriefChangeView, DebriefCheck, DebriefDiffView,
    DebriefState, DebriefView, DecisionView, ItemLines, ServerEvent, SittingStep, SittingView,
    SittingWork, TaughtPart, UsedPart,
};

use crate::debriefs;
use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// The sitting's address, in place of a debrief's number.
pub const TODAY: &str = "today";
/// How far back debriefs waiting are read, in days: older choices have long
/// faded, and only one can come back a day.
const DAYS: i64 = 14;
/// The most debriefs waiting the sitting reads.
const MOST: i64 = 20;

fn nothing() -> ApiError {
    ApiError::not_found(
        "There’s nothing to debrief today. Go back to home to see your agent’s work.",
    )
}

/// A debrief the sitting reads.
struct Work {
    id: i64,
    title: String,
    root: String,
    view: DebriefView,
}

/// Where a choice is in its debrief's page.
#[derive(Clone, Copy)]
enum At {
    Approach(usize),
    Caught(usize),
    Used(usize),
}

/// The day's sitting, as it stands.
struct Today {
    day: NaiveDate,
    works: Vec<Work>,
    choices: Vec<Choice>,
    /// For each choice: its work, and where it is there.
    at: Vec<(usize, At)>,
    plan: Plan,
    /// Every choice of the debrief read, answered or not, as if new today:
    /// what finds the same choice in other pieces of work, for one just
    /// answered.
    every: Vec<Choice>,
    first: Option<String>,
    /// Once the person has ended it: the debriefs it sent.
    ended: Option<Vec<i64>>,
}

fn day_text(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

fn day_of(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

impl Today {
    fn work_of(&self, debrief: i64) -> Option<&Work> {
        self.works.iter().find(|w| w.id == debrief)
    }

    /// The choices of the sitting, each with those it stands for.
    fn group_of(&self, debrief: i64, key: &str) -> Vec<usize> {
        self.plan
            .choices
            .iter()
            .map(|s| {
                std::iter::once(s.at)
                    .chain(s.also.iter().copied())
                    .collect::<Vec<_>>()
            })
            .find(|g| {
                g.iter()
                    .any(|i| self.choices[*i].debrief == debrief && self.choices[*i].key == key)
            })
            .unwrap_or_default()
    }
}

/// Every choice waiting, ranked: today's sitting, kept as it's read, so each
/// choice's first day, and the one that came back today, stay as they were.
async fn today(app: &Shared) -> ApiResult<Today> {
    let day = app.config.today();
    let first = crate::your_agent::first_skill(app).await?.map(|f| f.work);
    let mut conn = app.db.acquire().await?;
    let ended = kelve_store::sitting::ended(&mut conn, &day_text(day)).await?;
    let since = Utc::now().timestamp_millis() - DAYS * 24 * 60 * 60 * 1000;
    let rows = kelve_store::home::debriefs_since(&mut conn, since, 60).await?;
    let sent_today = ended.clone().unwrap_or_default();
    let ids: Vec<(i64, String, i64)> = rows
        .iter()
        .filter(|d| d.state == "ready" || sent_today.contains(&d.id))
        .take(usize::try_from(MOST).unwrap_or(20))
        .map(|d| (d.id, d.root.clone(), d.updated_at))
        .collect();
    // What the person's skills say already, by heading.
    let mut headings = Vec::new();
    for s in kelve_store::skills::all(&mut conn, "made").await? {
        for p in kelve_store::skills::parts(&mut conn, s.id, false).await? {
            headings.push(p.heading);
        }
    }
    let kept = kelve_store::sitting::kept(
        &mut conn,
        &ids.iter().map(|(id, _, _)| *id).collect::<Vec<_>>(),
    )
    .await?;
    drop(conn);

    let mut works = Vec::new();
    let mut every = Vec::new();
    let mut choices = Vec::new();
    let mut at = Vec::new();
    for (id, root, updated) in ids {
        let view = debriefs::view_unopened(app, id).await?;
        if !matches!(view.state, DebriefState::Ready | DebriefState::Sent) {
            continue;
        }
        // Each choice's kind and size, as reading it kept them.
        let mut sizes: HashMap<u32, (String, u32)> = HashMap::new();
        {
            let mut conn = app.db.acquire().await?;
            for r in kelve_store::debriefs::decisions(&mut conn, id).await? {
                sizes.insert(
                    u32::try_from(r.number).unwrap_or(0),
                    (r.kind.clone(), u32::try_from(r.size).unwrap_or(0)),
                );
            }
        }
        let sent = sent_today.contains(&id);
        let w = works.len();
        let written = app
            .config
            .day_of(DateTime::from_timestamp_millis(updated).unwrap_or_default());
        let covered = |q: &str, title: &str| {
            headings
                .iter()
                .any(|h| rank::near(q, h) || rank::near(title, h))
        };
        let mut add = |key: &str,
                       question: &str,
                       title: &str,
                       asks: bool,
                       kind: String,
                       size: u32,
                       source: Source,
                       answered: bool,
                       place: At,
                       n: usize| {
            let k = kept.iter().find(|k| k.debrief == id && k.key == key);
            let reached = k.and_then(|k| {
                Some((
                    day_of(k.reached_day.as_deref()?)?,
                    k.reached_at.unwrap_or(0),
                ))
            });
            let today_too = reached.is_some_and(|(d, _)| d == day);
            every.push(Choice {
                debrief: id,
                key: key.to_string(),
                question: question.to_string(),
                asks,
                kind: kind.clone(),
                size,
                source,
                covered: false,
                first: day,
                back: None,
                reached: None,
                made: updated,
                at: n,
            });
            // Answered on its own page, or sent: not the sitting's, unless
            // it was reached here today.
            if (answered || sent) && !today_too {
                return;
            }
            choices.push(Choice {
                debrief: id,
                key: key.to_string(),
                question: question.to_string(),
                asks,
                kind,
                size,
                source,
                covered: covered(question, title),
                first: k.and_then(|k| day_of(&k.first_day)).unwrap_or(written),
                back: k.and_then(|k| day_of(k.back_day.as_deref()?)),
                reached,
                made: updated,
                at: n,
            });
            at.push((w, place));
        };
        let mut n = 0;
        for (i, c) in view.caught.iter().enumerate() {
            add(
                &c.teaching.key,
                &c.heading,
                &c.heading,
                false,
                c.teaching.skill.name.clone(),
                0,
                Source::Correction,
                c.teaching.taught || c.left,
                At::Caught(i),
                n,
            );
            n += 1;
        }
        for (i, a) in view.approach.iter().enumerate() {
            let Some(t) = &a.teaching else { continue };
            let (kind, size) = sizes.get(&a.n).cloned().unwrap_or_default();
            add(
                &t.key,
                a.ask.as_deref().unwrap_or(&a.title),
                &a.title,
                a.ask.is_some(),
                kind,
                size,
                if a.from == Origin::Own {
                    Source::Own
                } else {
                    Source::Person
                },
                t.taught || !a.questions.is_empty(),
                At::Approach(i),
                n,
            );
            n += 1;
        }
        for (i, u) in view.used.iter().enumerate() {
            let Some(t) = u
                .teaching
                .as_ref()
                .filter(|_| u.followed == kelve_core::debrief::Followed::NotFollowed)
            else {
                continue;
            };
            add(
                &t.key,
                &u.heading,
                &u.heading,
                false,
                u.skill.name.clone(),
                0,
                Source::NotFollowed,
                t.taught,
                At::Used(i),
                n,
            );
            n += 1;
        }
        works.push(Work {
            id,
            title: view.title.clone(),
            root,
            view,
        });
    }
    let plan = rank::plan(&choices, first.as_deref(), day);
    let mut conn = app.db.acquire().await?;
    for c in &choices {
        kelve_store::sitting::offered(&mut conn, c.debrief, &c.key, &day_text(c.first)).await?;
    }
    if ended.is_none()
        && let Some(b) = plan.back
    {
        let c = &choices[b];
        kelve_store::sitting::came_back(&mut conn, c.debrief, &c.key, &day_text(day)).await?;
    }
    Ok(Today {
        day,
        works,
        choices,
        at,
        plan,
        every,
        first,
        ended,
    })
}

/// The day's sitting as home offers it: how many choices are left, from
/// which pieces of work, and whether the person has ended it today.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub left: usize,
    pub works: Vec<i64>,
    pub ended: bool,
}

pub async fn summary(app: &Shared) -> ApiResult<Summary> {
    let t = today(app).await?;
    if t.ended.is_some() {
        return Ok(Summary {
            left: 0,
            works: Vec::new(),
            ended: true,
        });
    }
    Ok(Summary {
        left: t.plan.left(&t.choices),
        works: t.plan.works(&t.choices),
        ended: false,
    })
}

/// The path of a work's file, under the work's own folder.
fn under(work: i64, path: &str) -> String {
    format!("{work}/{path}")
}

/// A work's markdown, its phrases leading to its own files.
fn led(work: i64, text: &str) -> String {
    rank::led(&work.to_string(), text)
}

fn lines_under(work: i64, lines: &[ItemLines]) -> Vec<ItemLines> {
    lines
        .iter()
        .map(|l| ItemLines {
            path: under(work, &l.path),
            ranges: l.ranges.clone(),
        })
        .collect()
}

/// What the person teaches in the sitting is kept under its own debrief:
/// `12:approach:…`.
fn keyed(work: i64, key: &str) -> String {
    format!("{work}:{key}")
}

fn unkeyed(key: &str) -> ApiResult<(i64, &str)> {
    key.split_once(':')
        .and_then(|(d, k)| Some((d.parse().ok()?, k)))
        .ok_or_else(|| {
            ApiError::not_found("That isn’t in today’s debrief any more. Reload the page.")
        })
}

/// The top of the sitting: how many pieces of work, and where, in plain
/// words. Each choice below says which work it came from, and leads to its
/// lines, so the top has no links.
fn top(works: &[&Work]) -> String {
    let mut projects: Vec<String> = Vec::new();
    for w in works {
        let name = w
            .root
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_string();
        if !name.is_empty() && !projects.contains(&name) {
            projects.push(name);
        }
    }
    let pieces = match works.len() {
        1 => "One piece of work".to_string(),
        n => format!("{} pieces of work", counted(n)),
    };
    let opening = if projects.is_empty() {
        pieces
    } else {
        format!("{pieces} in {}", debriefs::and(&projects))
    };
    format!(
        "{opening}. These are the choices most worth teaching me from, the best first, each with the work it came from. Stop whenever you like: the rest won’t pile up."
    )
}

/// A number as it starts a sentence: "Three", up to twelve, then "14".
fn counted(n: usize) -> String {
    const WORDS: [&str; 13] = [
        "No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten",
        "Eleven", "Twelve",
    ];
    WORDS
        .get(n)
        .map_or_else(|| n.to_string(), |w| (*w).to_string())
}

/// The sitting, as today's debrief page shows it.
pub async fn view(app: &Shared) -> ApiResult<DebriefView> {
    let t = today(app).await?;
    view_of(app, &t).await
}

async fn view_of(app: &Shared, t: &Today) -> ApiResult<DebriefView> {
    if t.plan.choices.is_empty() && t.ended.is_none() {
        return Err(nothing());
    }
    let mut approach: Vec<DecisionView> = Vec::new();
    let mut caught: Vec<CaughtView> = Vec::new();
    let mut used: Vec<UsedPart> = Vec::new();
    let mut order = Vec::new();
    let mut reached = 0;
    let mut counting = true;
    // Each piece of work, as it first comes.
    let mut shown: Vec<usize> = Vec::new();
    for s in &t.plan.choices {
        let group: Vec<usize> = std::iter::once(s.at)
            .chain(s.also.iter().copied())
            .collect();
        for i in &group {
            let (w, _) = t.at[*i];
            if !shown.contains(&w) {
                shown.push(w);
            }
        }
        let (w, place) = t.at[s.at];
        let work = &t.works[w];
        let d = work.id;
        let from: Vec<String> = group
            .iter()
            .map(|i| t.works[t.at[*i].0].title.clone())
            .collect();
        let id = match place {
            At::Approach(j) => {
                let mut a = work.view.approach[j].clone();
                a.n = u32::try_from(approach.len() + 1).unwrap_or(0);
                a.why = led(d, &a.why);
                a.lines = lines_under(d, &a.lines);
                a.path = a.path.map(|p| under(d, &p));
                if let Some(tv) = a.teaching.as_mut() {
                    tv.key = keyed(d, &tv.key);
                }
                // The same choice in the other pieces of work: their code too.
                for i in &s.also {
                    let (ow, oplace) = t.at[*i];
                    if let At::Approach(oj) = oplace {
                        let other = &t.works[ow];
                        a.lines
                            .extend(lines_under(other.id, &other.view.approach[oj].lines));
                    }
                }
                let id = format!("a{}", a.n);
                approach.push(a);
                id
            }
            At::Caught(j) => {
                let mut c = work.view.caught[j].clone();
                c.said = led(d, &c.said);
                c.path = c.path.map(|p| under(d, &p));
                c.teaching.key = keyed(d, &c.teaching.key);
                c.from = None;
                let id = format!("c{}", c.id);
                caught.push(c);
                id
            }
            At::Used(j) => {
                let mut u = work.view.used[j].clone();
                u.how = led(d, &u.how);
                if let Some(tv) = u.teaching.as_mut() {
                    tv.key = keyed(d, &tv.key);
                }
                let id = format!("u{}", used.len());
                used.push(u);
                id
            }
        };
        if counting && t.choices[s.at].reached.is_some() {
            reached += 1;
        } else {
            counting = false;
        }
        order.push(SittingStep { id, from });
    }
    let in_it = shown;
    let tops: Vec<&Work> = in_it.iter().map(|w| &t.works[*w]).collect();
    let mut skills = Vec::new();
    let mut ideas = Vec::new();
    for w in in_it.iter().map(|w| &t.works[*w]) {
        for s in &w.view.skills {
            if !skills
                .iter()
                .any(|x: &kelve_core::views::SkillTarget| x.name == s.name)
            {
                skills.push(s.clone());
            }
        }
        for i in &w.view.ideas {
            if !ideas
                .iter()
                .any(|x: &kelve_core::views::IdeaView| x.name.eq_ignore_ascii_case(&i.name))
            {
                ideas.push(i.clone());
            }
        }
    }
    let count = |f: fn(&DebriefView) -> u32| in_it.iter().map(|w| f(&t.works[*w].view)).sum();
    let mut view = DebriefView {
        id: TODAY.to_string(),
        title: "Today’s work".into(),
        state: if t.ended.is_some() {
            DebriefState::Sent
        } else {
            DebriefState::Ready
        },
        example: false,
        steps: Vec::new(),
        files: count(|v| v.files),
        added: count(|v| v.added),
        removed: count(|v| v.removed),
        did: top(&tops),
        how: String::new(),
        parts: Vec::new(),
        approach,
        caught,
        skills,
        suggested: None,
        used,
        ideas,
        folders: Vec::new(),
        on_send: Vec::new(),
        problems: Vec::new(),
        sent_at: None,
        first_skill: t.works.first().and_then(|w| w.view.first_skill.clone()),
        asked_how: true,
        reached,
        became: Vec::new(),
        check: None,
        follows: None,
        since: None,
        sitting: Some(SittingView {
            order,
            works: in_it
                .iter()
                .map(|w| SittingWork {
                    key: t.works[*w].id.to_string(),
                    title: t.works[*w].title.clone(),
                })
                .collect(),
        }),
    };
    let sent = t.ended.is_some();
    view.on_send = debriefs::on_send(&view, sent);
    if let Some(ids) = &t.ended {
        let (became, check) = became(app, t, ids).await?;
        view.became = became;
        view.check = check;
        view.sent_at = None;
    }
    Ok(view)
}

/// What the debriefs the sitting sent taught, as parts of skills, each with
/// the work it came from; and checking those not checked yet, in one skill.
async fn became(
    app: &Shared,
    t: &Today,
    ids: &[i64],
) -> ApiResult<(Vec<TaughtPart>, Option<DebriefCheck>)> {
    let mut parts: Vec<TaughtPart> = Vec::new();
    let mut check: Option<DebriefCheck> = None;
    for id in ids {
        let Some(work) = t.work_of(*id) else { continue };
        // Each thing taught, by its key, from its work and the others the
        // same choice was in.
        let mut from = HashMap::new();
        for c in t.choices.iter().filter(|c| c.debrief == *id) {
            let titles: Vec<String> = t
                .group_of(*id, &c.key)
                .iter()
                .map(|i| t.works[t.at[*i].0].title.clone())
                .collect();
            let titles = if titles.is_empty() {
                vec![work.title.clone()]
            } else {
                titles
            };
            from.insert(c.key.clone(), debriefs::and(&titles));
        }
        let (mine, ck) = debriefs::became(app, *id, &from).await?;
        for mut p in mine {
            if let Some(k) = p.key.strip_prefix("taught:") {
                p.key = format!("taught:{}", keyed(*id, k));
            }
            if p.from.is_none() {
                p.from = Some(work.title.clone());
            }
            parts.push(p);
        }
        match (&mut check, ck) {
            (None, Some(c)) => check = Some(c),
            (Some(had), Some(c)) if had.skill == c.skill => {
                for k in c.keys {
                    if !had.keys.contains(&k) {
                        had.keys.push(k);
                    }
                }
                had.runs = had.tasks * 2 * u32::try_from(had.keys.len()).unwrap_or(0);
            }
            _ => {}
        }
    }
    Ok((parts, check))
}

/// The sitting's change: each piece of work's files, under its own folder.
pub async fn change(app: &Shared) -> ApiResult<DebriefChangeView> {
    let t = today(app).await?;
    let v = view_of(app, &t).await?;
    let works = v
        .sitting
        .as_ref()
        .map(|s| s.works.clone())
        .unwrap_or_default();
    let mut folders = Vec::new();
    for w in &works {
        let Ok(d) = w.key.parse::<i64>() else {
            continue;
        };
        let numbers = numbers(&t, &v, d);
        for mut f in debriefs::change(app, d).await?.folders {
            f.name = if f.name == "the top folder" {
                format!("{d}/")
            } else {
                under(d, &f.name)
            };
            for file in &mut f.files {
                file.path = under(d, &file.path);
                file.decisions = file
                    .decisions
                    .iter()
                    .filter_map(|n| numbers.get(n).copied())
                    .collect();
            }
            folders.push(f);
        }
    }
    Ok(DebriefChangeView {
        id: TODAY.into(),
        title: v.title,
        files: v.files,
        added: v.added,
        removed: v.removed,
        folders,
    })
}

/// A work's choice numbers, in its own debrief, as the sitting numbers them.
fn numbers(t: &Today, v: &DebriefView, debrief: i64) -> HashMap<u32, u32> {
    let mut out = HashMap::new();
    let Some(work) = t.work_of(debrief) else {
        return out;
    };
    for a in &v.approach {
        let Some((d, key)) = a.teaching.as_ref().and_then(|tv| unkeyed(&tv.key).ok()) else {
            continue;
        };
        if d != debrief {
            continue;
        }
        if let Some(own) = work
            .view
            .approach
            .iter()
            .find(|x| x.teaching.as_ref().is_some_and(|tv| tv.key == key))
        {
            out.insert(own.n, a.n);
        }
    }
    out
}

/// One file of the sitting's change, by its path under its work's folder.
pub async fn diff(app: &Shared, path: &str) -> ApiResult<DebriefDiffView> {
    let missing = || ApiError::not_found("That file isn’t in today’s debrief.");
    let (d, rest) = path
        .split_once('/')
        .and_then(|(d, rest)| Some((d.parse::<i64>().ok()?, rest)))
        .ok_or_else(missing)?;
    let t = today(app).await?;
    if t.work_of(d).is_none() {
        return Err(missing());
    }
    let v = view_of(app, &t).await?;
    let numbers = numbers(&t, &v, d);
    let mut file = debriefs::diff(app, d, rest).await?;
    file.path = under(d, &file.path);
    file.notes = file
        .notes
        .into_iter()
        .filter_map(|mut n| {
            n.n = *numbers.get(&n.n)?;
            Some(n)
        })
        .collect();
    Ok(file)
}

/// A choice of the sitting by its number: its debrief, and its number there.
fn choice_at(t: &Today, v: &DebriefView, n: u32) -> ApiResult<(i64, u32, String)> {
    let gone =
        || ApiError::not_found("That choice isn’t in today’s debrief any more. Reload the page.");
    let a = v.approach.iter().find(|a| a.n == n).ok_or_else(gone)?;
    let (d, key) = a
        .teaching
        .as_ref()
        .and_then(|tv| unkeyed(&tv.key).ok())
        .ok_or_else(gone)?;
    let own = t
        .work_of(d)
        .and_then(|w| {
            w.view
                .approach
                .iter()
                .find(|x| x.teaching.as_ref().is_some_and(|tv| tv.key == key))
        })
        .ok_or_else(gone)?;
    Ok((d, own.n, own.title.clone()))
}

fn ours(t: &Today, d: i64) -> ApiResult<()> {
    if t.work_of(d).is_some() {
        Ok(())
    } else {
        Err(ApiError::not_found(
            "That isn’t in today’s debrief any more. Reload the page.",
        ))
    }
}

/// What the person teaches from a choice in the sitting: kept in its debrief.
pub async fn teach(
    app: &Shared,
    key: &str,
    words: &str,
    taught: bool,
    target: Option<&str>,
) -> ApiResult<()> {
    let (d, k) = unkeyed(key)?;
    ours(&today(app).await?, d)?;
    debriefs::teach(app, d, k, words, taught, target).await
}

pub async fn take_back(app: &Shared, key: &str) -> ApiResult<()> {
    let (d, k) = unkeyed(key)?;
    debriefs::take_back(app, d, k).await
}

pub async fn leave(app: &Shared, candidate: i64, left: bool) -> ApiResult<()> {
    let found = {
        let mut conn = app.db.acquire().await?;
        kelve_store::candidates::get(&mut conn, candidate).await?
    };
    let d = found.and_then(|c| c.debrief).ok_or_else(|| {
        ApiError::not_found("That isn’t in today’s debrief any more. Reload the page.")
    })?;
    ours(&today(app).await?, d)?;
    debriefs::leave(app, d, candidate, left).await
}

pub async fn look_into(app: &Shared, n: u32, question: &str) -> ApiResult<()> {
    let t = today(app).await?;
    let v = view_of(app, &t).await?;
    let (d, own, _) = choice_at(&t, &v, n)?;
    debriefs::look_into(app, d, own, question).await
}

pub async fn forget_question(app: &Shared, n: u32, research: i64) -> ApiResult<()> {
    let t = today(app).await?;
    let v = view_of(app, &t).await?;
    let (d, own, _) = choice_at(&t, &v, n)?;
    debriefs::forget_question(app, d, own, research).await
}

pub async fn keep_notes(
    app: &Shared,
    title: &str,
    markdown: &str,
    placed: &[i64],
) -> ApiResult<()> {
    let t = today(app).await?;
    let v = view_of(app, &t).await?;
    let a = v
        .approach
        .iter()
        .find(|a| a.title == title)
        .ok_or_else(|| {
            ApiError::not_found("That isn’t in today’s debrief any more. Reload the page.")
        })?;
    let (d, _, own) = choice_at(&t, &v, a.n)?;
    debriefs::keep_notes(app, d, &own, markdown, placed).await
}

pub async fn explain(app: &Shared, idea: &str) -> ApiResult<()> {
    let t = today(app).await?;
    let key = kelve_store::debriefs::idea_key(idea);
    let d = t
        .works
        .iter()
        .find(|w| {
            w.view
                .ideas
                .iter()
                .any(|i| kelve_store::debriefs::idea_key(&i.name) == key)
        })
        .map(|w| w.id)
        .ok_or_else(|| {
            ApiError::not_found("That idea isn’t in today’s debrief. Reload the page.")
        })?;
    debriefs::explain(app, d, idea).await
}

/// How far the person has gone: each choice they went past, by what it's
/// taught under, and the same choice in the other pieces of work.
pub async fn reach(app: &Shared, keys: &[String]) -> ApiResult<()> {
    let t = today(app).await?;
    let day = day_text(t.day);
    let mut conn = app.db.acquire().await?;
    // The same choices in other pieces of work, found as if every choice
    // were new: one taught a moment ago is still the same choice.
    let all = rank::plan(&t.every, t.first.as_deref(), t.day);
    for key in keys {
        let Ok((d, k)) = unkeyed(key) else { continue };
        if t.work_of(d).is_none() {
            continue;
        }
        let group = all
            .choices
            .iter()
            .map(|s| {
                std::iter::once(s.at)
                    .chain(s.also.iter().copied())
                    .collect::<Vec<_>>()
            })
            .find(|g| {
                g.iter()
                    .any(|i| t.every[*i].debrief == d && t.every[*i].key == k)
            })
            .unwrap_or_default();
        kelve_store::sitting::reached(&mut conn, d, k, &day).await?;
        for i in group {
            let c = &t.every[i];
            kelve_store::sitting::reached(&mut conn, c.debrief, &c.key, &day).await?;
        }
    }
    drop(conn);
    app.publish(ServerEvent::Debriefs);
    Ok(())
}

/// Ends the day's sitting: each debrief something was taught in, or whose
/// every choice was gone through, is sent, as from its own page, to the
/// same learning and checks. The rest stay in their debriefs, to fade.
pub async fn send(app: &Shared) -> ApiResult<DebriefView> {
    let t = today(app).await?;
    if t.ended.is_some() {
        return view_of(app, &t).await;
    }
    if t.plan.choices.is_empty() {
        return Err(nothing());
    }
    let in_it: HashSet<i64> = t
        .plan
        .choices
        .iter()
        .flat_map(|s| std::iter::once(s.at).chain(s.also.iter().copied()))
        .map(|i| t.choices[i].debrief)
        .collect();
    let mut sent = Vec::new();
    for w in t.works.iter().filter(|w| in_it.contains(&w.id)) {
        let v = &w.view;
        let taught = v
            .approach
            .iter()
            .filter_map(|a| a.teaching.as_ref())
            .chain(v.used.iter().filter_map(|u| u.teaching.as_ref()))
            .chain(v.caught.iter().map(|c| &c.teaching))
            .any(|tv| tv.taught);
        let mine: Vec<&Choice> = t.choices.iter().filter(|c| c.debrief == w.id).collect();
        let all_gone_through = !mine.is_empty() && mine.iter().all(|c| c.reached.is_some());
        if (taught || all_gone_through) && v.state == DebriefState::Ready {
            debriefs::send(app, w.id).await?;
            sent.push(w.id);
        }
    }
    {
        let mut conn = app.db.acquire().await?;
        kelve_store::sitting::end(&mut conn, &day_text(t.day), &sent).await?;
    }
    app.publish(ServerEvent::Debriefs);
    view(app).await
}

/// A path in today's work: the debrief it's from, and its own path there.
fn split(path: &str) -> ApiResult<(i64, &str)> {
    path.split_once('/')
        .and_then(|(d, rest)| Some((d.parse::<i64>().ok()?, rest)))
        .ok_or_else(|| ApiError::not_found("That file isn’t in today’s debrief."))
}

/// Finding a file or a name in today's work: in each piece of work, its
/// paths under its folder. The changes' files first, then names, then the rest.
pub async fn find(app: &Shared, q: &str) -> ApiResult<CodeFound> {
    let t = today(app).await?;
    let (mut changed, mut named, mut rest) = (Vec::new(), Vec::new(), Vec::new());
    let mut whole = true;
    for w in &t.works {
        let c = crate::code::of_debrief(app, w.id).await?;
        let q = q.to_string();
        let f = crate::code::run(c, move |c| crate::code::find(c, &q)).await?;
        whole &= f.whole;
        let by = u32::try_from(format!("{}/", w.id).chars().count()).unwrap_or(0);
        for mut h in f.found {
            h.path = under(w.id, &h.path);
            if h.name.is_none() {
                h.hits = h.hits.into_iter().map(|x| x + by).collect();
            }
            match (h.name.is_some(), h.changed) {
                (true, _) => named.push(h),
                (false, true) => changed.push(h),
                (false, false) => rest.push(h),
            }
        }
    }
    changed.extend(named);
    changed.extend(rest);
    Ok(CodeFound {
        found: changed,
        whole,
    })
}

/// Where a name is defined, or used, in the piece of today's work `path` is in.
pub async fn places(app: &Shared, name: &str, path: &str, uses: bool) -> ApiResult<CodePlaces> {
    let (d, rest) = split(path)?;
    let t = today(app).await?;
    if t.work_of(d).is_none() {
        return Err(ApiError::not_found("That file isn’t in today’s debrief."));
    }
    let c = crate::code::of_debrief(app, d).await?;
    let (name, from) = (name.to_string(), rest.to_string());
    let mut p = crate::code::run(c, move |c| {
        if uses {
            crate::code::used(c, &name, &from)
        } else {
            crate::code::defined(c, &name, &from)
        }
    })
    .await?;
    for place in &mut p.places {
        place.path = under(d, &place.path);
    }
    Ok(p)
}

/// The names in a file of today's work that lead somewhere.
pub async fn names(app: &Shared, path: &str) -> ApiResult<Vec<String>> {
    let (d, rest) = split(path)?;
    let c = crate::code::of_debrief(app, d).await?;
    let rest = rest.to_string();
    crate::code::run(c, move |c| crate::code::names_in(c, &rest)).await
}
