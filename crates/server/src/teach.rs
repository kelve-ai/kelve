//! Teaching a skill a choice at a time (board DebriefPerSkill): every choice
//! waiting in the debriefs the agent wrote as it handed work over, gathered
//! by the skill each would go in, the best first. The person takes one of
//! the agent's ways or writes their own on the skill's sheet, and what's on
//! it goes into the skill as they wrote it, in the section they chose, under
//! the heading they gave it: no job rewrites it. A skill the person doesn't
//! have yet is made as the first sheet goes in.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, NaiveDate};
use kelve_core::Timestamp;
use kelve_core::debrief::{self, Decision};
use kelve_core::skills::work::WorkKind;
use kelve_core::skills::{self, SectionKind, Skill};
use kelve_core::views::{
    CaughtView, DecisionView, PartCheck, ServerEvent, SkillTarget, TaughtPart, TeachItem,
    TeachView, TeachWaiting, TeachWork,
};
use kelve_store::candidates::{self, NewCandidate, NewEvidence};
use kelve_store::teach::{self as store, Sheet};
use serde::Deserialize;

use crate::agent_loop::files;
use crate::error::{ApiError, ApiResult};
use crate::skills_sync::{dir_of, section_kept, section_of};
use crate::state::Shared;

/// How far back choices are gathered from, in days: older ones have faded.
const DAYS: i64 = 14;
/// The most debriefs read for it.
const MOST_DEBRIEFS: i64 = 60;
/// The most a sheet holds, in characters.
const MOST_SHEET: usize = 20_000;
/// How many of the skill's last parts the sheet shows above what's new.
const LAST_PARTS: usize = 2;

fn day_text(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

/// A skill's title, as people read it: a kind of work's label, or its name.
fn title_of(name: &str) -> String {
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

/// A choice gathered, with the skill it goes in.
struct Gathered {
    debrief: i64,
    key: String,
    work: String,
    made: i64,
    skill: SkillTarget,
    /// What a new skill is for, as the agent said.
    about: Option<String>,
    /// Whether it's what the person corrected, which goes first.
    correction: bool,
    /// Whether it's in the kind of work they're getting better at first.
    first: bool,
    size: u32,
    choice: Option<DecisionView>,
    caught: Option<CaughtView>,
    sheet: Option<Sheet>,
    section: SectionKind,
    heading: String,
}

/// What the gathering found: the choices waiting, and the work they're in.
struct Found {
    items: Vec<Gathered>,
    works: HashMap<i64, TeachWork>,
    /// Of what's done, those added today, by skill.
    added_today: HashMap<String, u32>,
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

/// Every choice waiting to teach a skill from.
async fn gather(app: &Shared) -> ApiResult<Found> {
    let today = app.config.today();
    let since = kelve_store::now() - DAYS * 24 * 60 * 60 * 1000;
    let rows = {
        let mut conn = app.db.acquire().await?;
        kelve_store::home::debriefs_since(&mut conn, since, MOST_DEBRIEFS).await?
    };
    // A sent debrief's choices were gone through; what the person corrected
    // since can still wait in it, in its skill's pile.
    let ready: Vec<_> = rows
        .into_iter()
        .filter(|d| d.state == "ready" || d.state == "sent")
        .collect();
    let ids: Vec<i64> = ready.iter().map(|d| d.id).collect();
    let (done, sheets) = {
        let mut conn = app.db.acquire().await?;
        (
            store::done(&mut conn, &ids).await?,
            store::sheets(&mut conn, &ids).await?,
        )
    };
    let first = app.settings().first_skill.clone();
    let mut items = Vec::new();
    let mut works = HashMap::new();
    for row in &ready {
        let v = match crate::debriefs::view_unopened(app, row.id).await {
            Ok(v) => v,
            Err(e) => {
                tracing::info!(debrief = row.id, error = %e.message, "a debrief couldn't be read to teach from");
                continue;
            }
        };
        let parsed = row
            .markdown
            .as_deref()
            .and_then(|m| debrief::read_kept(m).ok())
            .map(|d| d.approach)
            .unwrap_or_default();
        let teachings = {
            let mut conn = app.db.acquire().await?;
            kelve_store::debriefs::teachings(&mut conn, row.id).await?
        };
        let have: Vec<String> = files::all(app, Some(&row.root))
            .into_iter()
            .map(|s| s.name)
            .collect();
        let waits = |key: &str| {
            !done.iter().any(|d| {
                d.debrief == row.id
                    && d.key == key
                    && (d.how == "added" || d.day == day_text(today))
            }) && !teachings
                .iter()
                .any(|t| t.key == key && t.taught && t.candidate.is_some())
        };
        let sheet_of = |key: &str| {
            sheets
                .iter()
                .find(|s| s.debrief == row.id && s.key == key)
                .cloned()
        };
        let mut any = false;
        for c in &v.caught {
            let key = format!("caught:{}", c.id);
            if c.left || !waits(&key) {
                continue;
            }
            let picked = teachings
                .iter()
                .find(|t| t.key == key)
                .map(|t| t.target.as_str());
            let (skill, about) = skill_of(picked, None, &have, &c.teaching.skill);
            let sheet = sheet_of(&key);
            items.push(Gathered {
                debrief: row.id,
                key,
                work: v.title.clone(),
                made: row.made_at,
                about,
                correction: true,
                first: first.as_deref() == Some(skill.name.as_str()),
                size: 0,
                section: sheet
                    .as_ref()
                    .filter(|s| !s.section.is_empty())
                    .map_or(SectionKind::WatchOutFor, |s| section_of(&s.section)),
                heading: sheet
                    .as_ref()
                    .map(|s| s.heading.clone())
                    .filter(|h| !h.trim().is_empty())
                    .unwrap_or_else(|| c.heading.clone()),
                skill,
                choice: None,
                caught: Some(c.clone()),
                sheet,
            });
            any = true;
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
            let picked = teachings
                .iter()
                .find(|t| t.key == key)
                .map(|t| t.target.as_str());
            let (skill, about) = skill_of(picked, d, &have, &fallback);
            let sheet = sheet_of(&key);
            items.push(Gathered {
                debrief: row.id,
                key,
                work: v.title.clone(),
                made: row.made_at,
                about,
                correction: false,
                first: first
                    .as_deref()
                    .is_some_and(|f| f == skill.name || d.is_some_and(|d| d.kind() == f)),
                size: d.map_or(0, Decision::size),
                section: sheet
                    .as_ref()
                    .filter(|s| !s.section.is_empty())
                    .map(|s| section_of(&s.section))
                    .or(a.section)
                    .unwrap_or(SectionKind::HowYouLikeIt),
                heading: sheet
                    .as_ref()
                    .map(|s| s.heading.clone())
                    .filter(|h| !h.trim().is_empty())
                    .or_else(|| a.heading.clone())
                    .unwrap_or_else(|| a.title.clone()),
                skill,
                choice: Some(a.clone()),
                caught: None,
                sheet,
            });
            any = true;
        }
        if any {
            works.insert(
                row.id,
                TeachWork {
                    debrief: row.id,
                    title: v.title.clone(),
                    did: v.did.clone(),
                    files: v.files,
                    at: Timestamp(DateTime::from_timestamp_millis(row.made_at).unwrap_or_default()),
                },
            );
        }
    }
    // What the person corrected first, then the kind of work they're getting
    // better at first, then the larger choices, then the newer.
    items.sort_by(|a, b| {
        b.correction
            .cmp(&a.correction)
            .then(b.first.cmp(&a.first))
            .then(b.size.min(40).cmp(&a.size.min(40)))
            .then(b.made.cmp(&a.made))
    });
    let mut added_today: HashMap<String, u32> = HashMap::new();
    for d in done
        .iter()
        .filter(|d| d.how == "added" && d.day == day_text(today))
    {
        *added_today.entry(d.skill.clone()).or_default() += 1;
    }
    Ok(Found {
        items,
        works,
        added_today,
    })
}

/// The skills with choices waiting, the one to teach next first: the skill
/// they're getting better at first, then the one with most.
fn waiting_of(app: &Shared, items: &[Gathered]) -> Vec<TeachWaiting> {
    let mut by: BTreeMap<String, TeachWaiting> = BTreeMap::new();
    for i in items {
        let w = by
            .entry(i.skill.name.clone())
            .or_insert_with(|| TeachWaiting {
                skill: i.skill.clone(),
                count: 0,
                first: question_of(i),
            });
        w.count += 1;
    }
    let first = app.settings().first_skill.clone();
    let mut out: Vec<TeachWaiting> = by.into_values().collect();
    out.sort_by(|a, b| {
        let fa = first.as_deref() == Some(a.skill.name.as_str());
        let fb = first.as_deref() == Some(b.skill.name.as_str());
        fb.cmp(&fa)
            .then(b.count.cmp(&a.count))
            .then(a.skill.title.cmp(&b.skill.title))
    });
    out
}

/// A choice's question, as the page heads it.
fn question_of(i: &Gathered) -> String {
    if let Some(c) = &i.caught {
        return c.heading.clone();
    }
    i.choice
        .as_ref()
        .map(|a| a.ask.clone().unwrap_or_else(|| a.title.clone()))
        .unwrap_or_default()
}

/// The skills with choices waiting: home's next thing, and the lines under it.
pub async fn waiting(app: &Shared) -> ApiResult<Vec<TeachWaiting>> {
    let found = gather(app).await?;
    Ok(waiting_of(app, &found.items))
}

/// For home: the skills with choices waiting, and what each piece of work
/// added to each skill's pile, with how many.
pub async fn home(
    app: &Shared,
) -> ApiResult<(Vec<TeachWaiting>, HashMap<i64, Vec<(SkillTarget, u32)>>)> {
    let found = gather(app).await?;
    let mut by: BTreeMap<i64, Vec<(SkillTarget, u32)>> = BTreeMap::new();
    for i in &found.items {
        let piles = by.entry(i.debrief).or_default();
        match piles.iter_mut().find(|(s, _)| s.name == i.skill.name) {
            Some((_, n)) => *n += 1,
            None => piles.push((i.skill.clone(), 1)),
        }
    }
    Ok((waiting_of(app, &found.items), by.into_iter().collect()))
}

/// The skill on disk the person has by a name: their own, or a project's.
fn on_disk(app: &Shared, name: &str, roots: &[String]) -> Option<files::OnDisk> {
    files::one(app, "", name).or_else(|| roots.iter().find_map(|r| files::one(app, r, name)))
}

/// Teaching one skill: its choices waiting, the best first.
pub async fn view(app: &Shared, name: &str) -> ApiResult<TeachView> {
    let found = gather(app).await?;
    let waiting = waiting_of(app, &found.items);
    let mine: Vec<&Gathered> = found
        .items
        .iter()
        .filter(|i| i.skill.name == name)
        .collect();
    let roots: Vec<String> = {
        let mut conn = app.db.acquire().await?;
        let ids: Vec<i64> = mine.iter().map(|i| i.debrief).collect();
        let mut roots = Vec::new();
        for id in ids {
            if let Some(d) = kelve_store::debriefs::get(&mut conn, id).await? {
                roots.push(d.root);
            }
        }
        roots
    };
    let disk = on_disk(app, name, &roots);
    let made = disk.is_some();
    let skill = mine
        .first()
        .map_or_else(|| target(name, !made), |i| i.skill.clone());
    let skill = SkillTarget {
        new: !made,
        ..skill
    };
    // Its last parts, as the file has them.
    let parts: Vec<String> = disk
        .as_ref()
        .map(|d| {
            let all: Vec<String> = Skill::parse(&d.text)
                .sections()
                .into_iter()
                .flat_map(|sec| sec.parts.into_iter().map(|p| p.heading))
                .collect();
            all[all.len().saturating_sub(LAST_PARTS)..].to_vec()
        })
        .unwrap_or_default();
    // A kind of work's skill starts as kelve drafts it, saying only when
    // it's used; another, with what the agent said it's for.
    let (title, about) = if made {
        (String::new(), String::new())
    } else {
        let about = WorkKind::of(name)
            .map(WorkKind::when)
            .or_else(|| mine.iter().find_map(|i| i.about.clone()))
            .unwrap_or_default();
        (title_of(name), about)
    };
    let mut works: Vec<TeachWork> = Vec::new();
    for i in &mine {
        if !works.iter().any(|w| w.debrief == i.debrief)
            && let Some(w) = found.works.get(&i.debrief)
        {
            works.push(w.clone());
        }
    }
    works.sort_by_key(|w| w.at);
    let added = found.added_today.get(name).copied().unwrap_or(0);
    let of = added + u32::try_from(mine.len()).unwrap_or(u32::MAX);
    let items = mine
        .iter()
        .map(|i| TeachItem {
            debrief: i.debrief,
            key: i.key.clone(),
            work: i.work.clone(),
            choice: i.choice.clone(),
            caught: i.caught.clone(),
            // A correction starts from the person's own words, as kelve kept them.
            sheet: i
                .sheet
                .as_ref()
                .map(|s| s.markdown.clone())
                .unwrap_or_else(|| {
                    i.caught
                        .as_ref()
                        .map(|c| c.teaching.draft.clone())
                        .unwrap_or_default()
                }),
            section: i.section,
            heading: i.heading.clone(),
        })
        .collect();
    Ok(TeachView {
        file: format!("{name}/SKILL.md"),
        skill,
        title,
        about,
        parts,
        items,
        added,
        of,
        works,
        others: waiting
            .into_iter()
            .filter(|w| w.skill.name != name)
            .collect(),
        sent: sent(app, name).await?,
    })
}

/// The part sent to a skill last today, and how its check stands.
async fn sent(app: &Shared, name: &str) -> ApiResult<Option<TaughtPart>> {
    let today = day_text(app.config.today());
    let mut conn = app.db.acquire().await?;
    let since = kelve_store::now() - 2 * 24 * 60 * 60 * 1000;
    let Some(last) = store::added_since(&mut conn, since)
        .await?
        .into_iter()
        .find(|d| d.skill == name && d.day == today)
    else {
        return Ok(None);
    };
    let Some(candidate) =
        kelve_store::debriefs::taught_candidate(&mut conn, last.debrief, &last.key).await?
    else {
        return Ok(None);
    };
    let Some(c) = candidates::get(&mut conn, candidate).await? else {
        return Ok(None);
    };
    let skill = match c.skill {
        Some(id) => kelve_store::skills::get(&mut conn, id).await?,
        None => None,
    };
    let check = match &skill {
        Some(s) => {
            let rows = kelve_store::skills::parts(&mut conn, s.id, false).await?;
            match rows
                .iter()
                .find(|r| r.key == kelve_core::skills::normalise(&c.heading))
            {
                Some(r) => {
                    let being_done = crate::skill_checks::being_done(&mut conn, s.id).await?;
                    let held = crate::your_agent::held_of(&mut conn, s.id).await?;
                    crate::your_agent::check_of(
                        &r.state,
                        being_done.contains(&r.id),
                        held.get(&r.id).map_or(0, |h| h.0),
                    )
                }
                None => PartCheck::NotChecked,
            }
        }
        None => PartCheck::NotChecked,
    };
    Ok(Some(TaughtPart {
        skill: name.to_string(),
        skill_title: title_of(name),
        key: kelve_core::skills::PartKey::new(name, &c.heading).to_string(),
        heading: c.heading,
        placed: skill.is_some(),
        check,
        hint: String::new(),
        progress: None,
        from: None,
    }))
}

/// A sheet, as the page sends it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetIn {
    pub debrief: i64,
    pub key: String,
    #[serde(default)]
    pub markdown: String,
    pub section: SectionKind,
    #[serde(default)]
    pub heading: String,
    /// The research the page placed on the sheet, never to put back.
    #[serde(default)]
    pub placed: Vec<i64>,
}

/// The choice a sheet is on, gathered for the skill: or the person is told
/// to reload.
async fn item_of(app: &Shared, name: &str, debrief: i64, key: &str) -> ApiResult<Gathered> {
    let found = gather(app).await?;
    found
        .items
        .into_iter()
        .find(|i| i.skill.name == name && i.debrief == debrief && i.key == key)
        .ok_or_else(|| ApiError::not_found("That choice isn't waiting any more. Reload the page."))
}

/// The title a choice's sheet is kept under.
fn title_of_item(i: &Gathered) -> String {
    i.choice
        .as_ref()
        .map(|a| a.title.clone())
        .or_else(|| i.caught.as_ref().map(|c| c.heading.clone()))
        .unwrap_or_default()
}

/// Keeps a sheet as the person writes it, secrets masked, with where it goes.
pub async fn keep_sheet(app: &Shared, name: &str, s: &SheetIn) -> ApiResult<()> {
    if s.markdown.chars().count() > MOST_SHEET {
        return Err(ApiError::bad_request(format!(
            "That's too long for one part of a skill. Say it in at most {MOST_SHEET} characters, or move a long example into references/ on the skills page."
        )));
    }
    let i = item_of(app, name, s.debrief, &s.key).await?;
    let mut conn = app.db.acquire().await?;
    store::keep_sheet(
        &mut conn,
        &title_of_item(&i),
        &Sheet {
            debrief: s.debrief,
            key: s.key.clone(),
            markdown: kelve_core::redact::redact(&s.markdown),
            section: section_kept(s.section).to_string(),
            heading: s.heading.trim().to_string(),
        },
    )
    .await?;
    kelve_store::debriefs::place_research(&mut conn, s.debrief, &s.placed).await?;
    Ok(())
}

/// What a sheet puts in a skill: every line on it, a question's `?` left
/// off, with the person's own headings kept from starting a part.
fn body_of_sheet(markdown: &str) -> String {
    let mut out = Vec::new();
    let mut fence = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fence = !fence;
        }
        if !fence && let Some(q) = line.trim_start().strip_prefix('?') {
            out.push(q.trim_start().to_string());
        } else {
            out.push(line.to_string());
        }
    }
    kelve_core::learn::taught_text(&out.join("\n"))
}

/// Adds a sheet to its skill, as written, making the skill if it isn't
/// there yet: then the page turns to the next choice.
pub async fn add(app: &Shared, name: &str, s: &SheetIn) -> ApiResult<TeachView> {
    let i = item_of(app, name, s.debrief, &s.key).await?;
    let heading = s.heading.trim();
    if heading.is_empty() {
        return Err(ApiError::bad_request(
            "Give it a heading first: a few words for the habit, as the skill will show it.",
        ));
    }
    if heading.chars().count() > 120 {
        return Err(ApiError::bad_request(
            "Make the heading shorter: a few words for the habit.",
        ));
    }
    let body = body_of_sheet(&kelve_core::redact::redact(&s.markdown));
    if body.trim().is_empty() {
        return Err(ApiError::bad_request(
            "There's nothing on the sheet to add. Take a way, or write what I should do next time.",
        ));
    }
    if let Some(word) = kelve_core::learn::unfinished(&body) {
        return Err(ApiError::bad_request(unfinished_said(&word)));
    }
    keep_sheet(app, name, s).await?;
    // A part with the same heading is said before anything changes.
    let roots = {
        let mut conn = app.db.acquire().await?;
        kelve_store::debriefs::get(&mut conn, i.debrief)
            .await?
            .map(|d| d.root)
            .into_iter()
            .collect::<Vec<_>>()
    };
    if let Some(d) = on_disk(app, name, &roots)
        && Skill::parse(&d.text).part(heading).is_some()
    {
        return Err(taken(name, heading));
    }
    let (root, skill_id) = make_skill(app, name, &i).await?;
    let (body, reference) = kelve_core::learn::taught_part(&body, heading);
    if let Some((file, text)) = &reference {
        let path = dir_of(app, &root).join(name).join(file);
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, text));
        if let Err(e) = written {
            tracing::warn!(error = %e, "couldn't write a skill's reference");
        }
    }
    let candidate = {
        let mut conn = app.db.acquire().await?;
        let id = match i.caught.as_ref() {
            // What the person corrected is a candidate already: it becomes
            // what they wrote.
            Some(c) => {
                candidates::reword(&mut conn, c.id, &files::part_markdown(heading, &body)).await?;
                sqlx::query("update candidates set heading = ?, skill = ?, work = ?, section = ? where id = ?")
                    .bind(heading)
                    .bind(skill_id)
                    .bind(if skill_id.is_none() { name } else { "" })
                    .bind(section_kept(s.section))
                    .bind(c.id)
                    .execute(&mut *conn)
                    .await?;
                c.id
            }
            None => {
                let id = candidates::add(
                    &mut conn,
                    &NewCandidate {
                        skill: skill_id,
                        work: if skill_id.is_none() { name } else { "" },
                        section: section_kept(s.section),
                        heading,
                        body: &files::part_markdown(heading, &body),
                        part: None,
                        relation: "new",
                        debrief: Some(i.debrief),
                    },
                )
                .await?;
                let title = title_of_item(&i);
                let decision = kelve_store::debriefs::decisions(&mut conn, i.debrief)
                    .await?
                    .into_iter()
                    .find(|d| d.title == title)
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
                        text: "You taught this.",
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
                key: s.key.clone(),
                words: body.clone(),
                taught: true,
                target: name.to_string(),
                candidate: None,
            },
        )
        .await?;
        kelve_store::debriefs::taught_as(&mut conn, i.debrief, &s.key, id).await?;
        id
    };
    let edit = match files::apply(app, candidate).await {
        Ok(Some(edit)) => edit,
        // Not added: the choice waits as it was, with its sheet.
        failed => {
            let mut conn = app.db.acquire().await?;
            kelve_store::debriefs::untaught(&mut conn, i.debrief, &s.key).await?;
            if i.caught.is_none() {
                candidates::decide(&mut conn, candidate, "dismissed", None).await?;
            }
            return Err(match failed {
                Err(e) => e,
                _ => taken(name, heading),
            });
        }
    };
    {
        let mut conn = app.db.acquire().await?;
        store::decide(
            &mut conn,
            i.debrief,
            &s.key,
            name,
            "added",
            Some(edit),
            &day_text(app.config.today()),
        )
        .await?;
    }
    crate::counts::count(app, "parts.taught").await;
    app.publish(ServerEvent::Skills);
    app.publish(ServerEvent::Debriefs);
    view(app, name).await
}

/// What's said of a part left hanging on a word.
fn unfinished_said(word: &str) -> String {
    format!("It ends on “{word}”, with nothing after. Finish it, or take “{word}” off.")
}

/// What's said when the skill has a part by that heading already.
fn taken(name: &str, heading: &str) -> ApiError {
    ApiError::conflict(format!(
        "The {} skill has a part called “{heading}” already. Give this one another heading.",
        title_of(name)
    ))
}

/// Makes the skill a first sheet goes into, when the person hasn't got it:
/// a kind of work's, as kelve starts those, or a new one with what the
/// agent said it's for. Where it is ('' for the person's own) and its id.
async fn make_skill(app: &Shared, name: &str, i: &Gathered) -> ApiResult<(String, Option<i64>)> {
    let root = {
        let mut conn = app.db.acquire().await?;
        kelve_store::debriefs::get(&mut conn, i.debrief)
            .await?
            .map(|d| d.root)
            .unwrap_or_default()
    };
    if let Some(d) = on_disk(app, name, &[root]) {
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

/// A choice, as the page names it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChoiceIn {
    pub debrief: i64,
    pub key: String,
}

/// Puts a choice off for the day: it waits again tomorrow.
pub async fn later(app: &Shared, name: &str, c: &ChoiceIn) -> ApiResult<TeachView> {
    let i = item_of(app, name, c.debrief, &c.key).await?;
    {
        let mut conn = app.db.acquire().await?;
        store::decide(
            &mut conn,
            i.debrief,
            &i.key,
            name,
            "later",
            None,
            &day_text(app.config.today()),
        )
        .await?;
    }
    app.publish(ServerEvent::Debriefs);
    view(app, name).await
}

/// Takes back what a sheet added: the skill as it was, and the choice waits
/// again.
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

/// A question asked on a sheet: research on the choice, as on its debrief.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskIn {
    pub debrief: i64,
    pub key: String,
    pub question: String,
}

/// The choice's number in its debrief, to ask about it there.
async fn number_of(app: &Shared, name: &str, debrief: i64, key: &str) -> ApiResult<u32> {
    let i = item_of(app, name, debrief, key).await?;
    i.choice.map(|a| a.n).ok_or_else(|| {
        ApiError::bad_request(
            "Ask about one of my choices: a correction of yours is yours to write.",
        )
    })
}

pub async fn look(app: &Shared, name: &str, a: &AskIn) -> ApiResult<()> {
    let n = number_of(app, name, a.debrief, &a.key).await?;
    crate::debriefs::look_into(app, a.debrief, n, &a.question).await
}

/// A question taken off the sheet before its answer came.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgetIn {
    pub debrief: i64,
    pub key: String,
    pub research: i64,
}

pub async fn forget(app: &Shared, name: &str, f: &ForgetIn) -> ApiResult<()> {
    let n = number_of(app, name, f.debrief, &f.key).await?;
    crate::debriefs::forget_question(app, f.debrief, n, f.research).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_goes_in_as_written_with_its_questions_as_lines() {
        let body = body_of_sheet(
            "Use std's `Mutex`, because the lint is cheap.\n\n? Does Clippy catch it?\n\nYes, by default.\n\n## Not a part\n",
        );
        assert!(body.contains("Does Clippy catch it?") && !body.contains("? Does"));
        assert!(body.contains("#### Not a part"));
        // A `?` in a block of code stays.
        assert!(body_of_sheet("```rust\nlet a = b?;\n? x\n```").contains("? x"));
    }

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
}
