//! The debrief, as its page shows it (docs/skills.md): what the agent did,
//! how it works and what it decided, read from the markdown it wrote and
//! the change it handed over, with the person's call on each decision, the
//! research and explanations they asked for, what they're teaching, and every
//! file. And what they do there: accept, change it (a job for their agent,
//! kept as they send it), look into a choice in how it went about the work
//! (research), explain an idea, say they know it (`marks.md`), teach their
//! agent, in their own words, and send it, which keeps the jobs and asks
//! their agent to place what they taught in their skills. Nothing here leaves.

use std::collections::{BTreeMap, HashMap, HashSet};

use kelve_core::Timestamp;
use kelve_core::debrief::{self, Debrief, Decision, Origin};
use kelve_core::skills::work::{WorkKind, kind_of};
use kelve_core::views::{
    AnswerState, AskedView, CaughtView, CheckProgress, DebriefChangeView, DebriefCheck,
    DebriefDiffView, DebriefFile, DebriefFolder, DebriefLine, DebriefLineKind, DebriefLink,
    DebriefState, DebriefView, DecisionChoice, DecisionStatus, DecisionView, DiffNote,
    ExplanationView, IdeaView, ItemLines, PartCheck, PartOfChange, ResearchView, SendKind,
    SendLine, ServerEvent, SkillTarget, TaughtPart, TeachingView, UsedPart, WritingStep,
};
use kelve_store::debriefs::{self as store, Decision as Row, Explanation, Research, Teaching};
use kelve_store::handovers::{self, HandedFile, Handover};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiResult};
use crate::state::Shared;
use crate::v2jobs;

/// The longest question the person can ask their agent to look into.
pub const MOST_QUESTION: usize = 1_000;
/// The longest note for the agent, asking for a decision another way.
pub const MOST_NOTE: usize = 4_000;
/// The longest thing the person can teach their agent in one go.
pub const MOST_WORDS: usize = 40_000;
/// Past this many files, a debrief's folders start closed but the first.
const OPEN_FOLDERS: usize = 6;
/// The most files a folder lists before "N more".
const FOLDER_FILES: usize = 12;
/// The most lines of a decision's own code it shows.
const CODE_LINES: usize = 40;
/// What a person's choice of a new skill is kept as.
pub const NEW_SKILL: &str = "new";
/// What the person asks their agent first, when they look into a decision.
pub const QUESTION: &str = "Is this the best way here, or would another be better?";

/// A line of a hunk as kept with a handover.
#[derive(Debug, Clone, Deserialize)]
struct HunkLine {
    kind: String,
    #[allow(dead_code)]
    old: Option<u32>,
    new: Option<u32>,
    text: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Hunk {
    lines: Vec<HunkLine>,
}

fn hunks_of(file: &HandedFile) -> Vec<Hunk> {
    serde_json::from_str(&file.hunks).unwrap_or_default()
}

/// Everything a debrief's page is drawn from.
struct Loaded {
    row: store::Debrief,
    handover: Option<Handover>,
    files: Vec<HandedFile>,
    /// The files the person changed after it was handed over.
    yours: HashSet<String>,
    /// The debrief as the agent wrote it, once it's ready.
    read: Option<Result<Debrief, Vec<String>>>,
    rows: Vec<Row>,
}

pub fn not_found() -> ApiError {
    ApiError::not_found("There's no such debrief. Go back to home to see your agent's work.")
}

async fn load(app: &Shared, id: i64) -> ApiResult<Loaded> {
    let mut conn = app.db.acquire().await?;
    let row = store::get(&mut conn, id).await?.ok_or_else(not_found)?;
    let handover = match row.handover {
        Some(h) => handovers::get(&mut conn, h).await?,
        None => None,
    };
    // Only what no other debrief covered: what this one is of, from every
    // handover rolled into it, each file as the newest of them has it.
    let mut by_path: BTreeMap<String, HandedFile> = BTreeMap::new();
    for files in handovers::debriefs_files(&mut conn, id).await? {
        for f in files {
            by_path.insert(f.path.clone(), f);
        }
    }
    if by_path.is_empty()
        && let Some(h) = &handover
    {
        for f in handovers::new_files(&mut conn, h.id).await? {
            by_path.insert(f.path.clone(), f);
        }
    }
    let files: Vec<HandedFile> = by_path.into_values().collect();
    let yours = match &handover {
        Some(h) => kelve_store::candidates::edits_after(&mut conn, h.id)
            .await?
            .into_iter()
            .map(|e| e.path)
            .collect(),
        None => HashSet::new(),
    };
    // While it's brought up to date, what was there stays there to go on with.
    let shown = matches!(row.state.as_str(), "ready" | "sent" | "waiting" | "writing");
    let read = row
        .markdown
        .as_deref()
        .filter(|_| shown)
        .map(debrief::read_kept);
    // The decisions as it reads now are kept, with the person's calls on
    // those it had before.
    let mut rows = store::decisions(&mut conn, id).await?;
    if let Some(Ok(d)) = &read {
        let same = rows.len() == d.items().count()
            && rows.iter().zip(d.items()).all(|(r, d)| r.title == d.title);
        if !same {
            let kept: Vec<(String, String, String)> = d
                .items()
                .map(|d| {
                    (
                        origin_word(d.from).to_string(),
                        lines_json(d),
                        d.part.clone().unwrap_or_default(),
                    )
                })
                .collect();
            let new: Vec<store::NewDecision<'_>> = d
                .items()
                .zip(&kept)
                .enumerate()
                .map(|(i, (d, (origin, lines, part)))| store::NewDecision {
                    number: i64::try_from(i + 1).unwrap_or(i64::MAX),
                    title: &d.title,
                    origin,
                    lines,
                    part,
                    question: d.ask.as_deref().unwrap_or_default(),
                    kind: d.kind(),
                    size: i64::from(d.size()),
                })
                .collect();
            store::keep_decisions(&mut conn, id, &new).await?;
            rows = store::decisions(&mut conn, id).await?;
        }
    }
    Ok(Loaded {
        row,
        handover,
        files,
        yours,
        read,
        rows,
    })
}

/// How many of a debrief's choices the person hasn't gone through yet.
pub async fn left(app: &Shared, id: i64) -> ApiResult<usize> {
    let l = load(app, id).await?;
    let reached = usize::try_from(l.row.reached).unwrap_or(0);
    Ok(l.rows.len().saturating_sub(reached))
}

fn origin_word(o: Origin) -> &'static str {
    match o {
        Origin::Own => "own",
        Origin::Said => "said",
        Origin::Edit => "edit",
    }
}

fn lines_json(d: &Decision) -> String {
    let lines: Vec<serde_json::Value> = d
        .lines
        .iter()
        .flat_map(|l| {
            if l.ranges.is_empty() {
                vec![json!({ "path": l.path, "from": 0, "to": 0 })]
            } else {
                l.ranges
                    .iter()
                    .map(|r| json!({ "path": l.path, "from": r.from, "to": r.to }))
                    .collect()
            }
        })
        .collect();
    serde_json::to_string(&lines).unwrap_or_else(|_| "[]".into())
}

fn choice_of(row: &Row) -> Option<DecisionChoice> {
    match row.choice.as_deref() {
        Some("look") => Some(DecisionChoice::LookInto),
        _ => None,
    }
}

fn answer_state(state: &str) -> AnswerState {
    match state {
        "ready" => AnswerState::Ready,
        "failed" => AnswerState::Failed,
        _ => AnswerState::Asked,
    }
}

fn status_of(choice: Option<DecisionChoice>, research: Option<&Research>) -> DecisionStatus {
    match choice {
        Some(DecisionChoice::LookInto) => match research.map(|r| r.state.as_str()) {
            Some("ready") => DecisionStatus::ResearchReady,
            Some("failed") | None => DecisionStatus::YourCall,
            _ => DecisionStatus::Researching,
        },
        None => DecisionStatus::YourCall,
    }
}

/// Where a decision is, as people read it: "src/fetch.rs, lines 59 to 66".
pub fn place(lines: &[debrief::Lines]) -> String {
    let one = |l: &debrief::Lines| {
        let ranges: Vec<String> = l
            .ranges
            .iter()
            .map(|r| {
                if r.from == r.to {
                    r.from.to_string()
                } else {
                    format!("{} to {}", r.from, r.to)
                }
            })
            .collect();
        let single = l.ranges.len() == 1 && l.ranges[0].from == l.ranges[0].to;
        match ranges.len() {
            0 => l.path.clone(),
            _ => format!(
                "{}, {} {}",
                l.path,
                if single { "line" } else { "lines" },
                and(&ranges)
            ),
        }
    };
    lines.iter().map(one).collect::<Vec<_>>().join("; ")
}

/// Words joined as a sentence joins them: "1, 2 and 3".
pub fn and(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn capital(text: &str) -> String {
    let mut c = text.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// A decision's own lines, from the hunks handed over: the lines in its
/// ranges, and those taken out among them, with folds for what's between.
/// What the person changed after handover is theirs.
fn code_of(lines: &debrief::Lines, file: Option<&HandedFile>, yours: bool) -> Vec<DebriefLine> {
    let Some(file) = file else {
        return Vec::new();
    };
    let wanted =
        |n: u32| lines.ranges.is_empty() || lines.ranges.iter().any(|r| r.from <= n && n <= r.to);
    let mut out: Vec<DebriefLine> = Vec::new();
    let mut last: Option<u32> = None;
    for hunk in hunks_of(file) {
        let ls = &hunk.lines;
        for (i, l) in ls.iter().enumerate() {
            // A line taken out sits where the next line still there is.
            let anchor = l.new.or_else(|| ls[i..].iter().find_map(|x| x.new));
            let Some(at) = anchor.filter(|n| wanted(*n)) else {
                continue;
            };
            if let Some(before) = last
                && at > before + 1
                && !out.is_empty()
            {
                out.push(DebriefLine {
                    kind: DebriefLineKind::Fold,
                    n: None,
                    text: String::new(),
                    folded: at - before - 1,
                });
            }
            let kind = match l.kind.as_str() {
                "added" if yours => DebriefLineKind::Yours,
                "added" => DebriefLineKind::Added,
                "removed" => DebriefLineKind::Removed,
                _ => DebriefLineKind::Context,
            };
            out.push(DebriefLine {
                kind,
                n: l.new.or(l.old),
                text: l.text.clone(),
                folded: 0,
            });
            if l.new.is_some() {
                last = l.new;
            }
            if out.len() >= CODE_LINES {
                return out;
            }
        }
    }
    out
}

/// The skill a decision goes into: the one the person chose, or their
/// "how you like it" skill for the kind of work its file is, or a new one.
/// A skill as the page names it.
fn target(name: &str, work: &str, new: bool) -> SkillTarget {
    let title = WorkKind::of(work)
        .map(|w| w.label().to_string())
        .unwrap_or_else(|| capital(&name.replace('-', " ")));
    SkillTarget {
        name: name.to_string(),
        title,
        new,
    }
}

/// The research's suggestion, in a sentence, from its answer: its line
/// that starts `**It suggests**`, whatever shape the rest was asked in.
fn suggests(answer: Option<&str>) -> Option<String> {
    answer?
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("**It suggests**"))
        .map(str::to_string)
}

/// The lines an idea is used on in this change, as a print: the same idea
/// for the same code is explained once.
fn print_of(id: i64, idea: &str, decisions: &[DecisionView]) -> String {
    let mut h = Sha256::new();
    let uses: Vec<&DecisionView> = decisions
        .iter()
        .filter(|d| {
            d.rests_on
                .iter()
                .any(|r| store::idea_key(r) == store::idea_key(idea))
        })
        .collect();
    if uses.is_empty() {
        h.update(format!("debrief {id}"));
    }
    for d in uses {
        for l in &d.code {
            h.update(&l.text);
            h.update("\n");
        }
    }
    h.finalize()
        .iter()
        .take(12)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A debrief, as its page shows it.
pub async fn view(app: &Shared, id: i64) -> ApiResult<DebriefView> {
    // A debrief an agent took and stopped writing isn't being written.
    let mut conn = app.db.acquire().await?;
    kelve_store::asks::let_go_of_lapsed(&mut conn).await?;
    drop(conn);
    shown(app, id, true).await
}

/// A debrief, as the day's sitting reads it: not counted as opened, as the
/// person hasn't.
pub(crate) async fn view_unopened(app: &Shared, id: i64) -> ApiResult<DebriefView> {
    shown(app, id, false).await
}

async fn shown(app: &Shared, id: i64, opened: bool) -> ApiResult<DebriefView> {
    // Before kelve holds a connection of its own: this takes one too.
    let first_skill_now = crate::your_agent::first_skill(app).await?;
    let l = load(app, id).await?;
    let mut conn = app.db.acquire().await?;
    if opened && (l.row.state == "ready" || l.row.state == "sent") {
        crate::counts::count_once_on(app, &mut conn, "debriefs.opened", &id.to_string()).await;
    }
    let state = match l.row.state.as_str() {
        "writing" => DebriefState::Writing,
        "ready" => DebriefState::Ready,
        "failed" => DebriefState::Failed,
        "sent" => DebriefState::Sent,
        _ => DebriefState::Waiting,
    };
    // What it's of: what no other debrief covered, as `load` read it.
    let (files, added, removed) = match &l.handover {
        Some(_) => (
            l.files.len() as i64,
            l.files.iter().map(|f| f.added).sum(),
            l.files.iter().map(|f| f.removed).sum(),
        ),
        None => (0, 0, 0),
    };
    let count = |n: i64| u32::try_from(n).unwrap_or(0);
    let title = [
        l.row.title.as_str(),
        l.handover
            .as_ref()
            .map(|h| h.title.as_str())
            .unwrap_or_default(),
    ]
    .into_iter()
    .find(|t| !t.trim().is_empty())
    .unwrap_or("Your agent's work")
    .to_string();
    let mut view = DebriefView {
        id: id.to_string(),
        title,
        state,
        example: false,
        steps: Vec::new(),
        files: count(files),
        added: count(added),
        removed: count(removed),
        did: String::new(),
        how: String::new(),
        parts: Vec::new(),
        approach: Vec::new(),
        caught: Vec::new(),
        skills: Vec::new(),
        suggested: None,
        used: Vec::new(),
        ideas: Vec::new(),
        folders: Vec::new(),
        on_send: Vec::new(),
        problems: Vec::new(),
        sent_at: l.row.sent_at.map(|at| Timestamp(kelve_store::at(at))),
        first_skill: first_skill_now,
        asked_how: l.row.asked_how,
        reached: u32::try_from(l.row.reached).unwrap_or(0),
        became: Vec::new(),
        check: None,
        follows: None,
        since: None,
        sitting: None,
    };
    // Since you read it: the debrief this one follows, and the one after it.
    let link = |(id, title): (i64, String)| DebriefLink {
        id: id.to_string(),
        title: if title.trim().is_empty() {
            "your agent's work".to_string()
        } else {
            title
        },
    };
    if let Some(f) = l.row.follows {
        view.follows = store::get(&mut conn, f)
            .await?
            .map(|d| link((d.id, d.title)));
    }
    view.since = store::followed_by(&mut conn, id).await?.map(link);
    let files_word = match files {
        1 => "the file".to_string(),
        n => format!("the {n} files"),
    };
    match state {
        DebriefState::Waiting => {
            view.steps = vec![
                step("Waiting for your agent", false, true),
                step(&format!("Reading {files_word}"), false, false),
                step("Writing it up", false, false),
            ];
        }
        DebriefState::Writing => {
            view.steps = vec![
                step(&format!("Read {files_word}"), true, false),
                step("Writing it up", false, true),
            ];
        }
        DebriefState::Failed => {
            view.problems = l
                .row
                .last_error
                .as_deref()
                .map(|e| {
                    e.lines()
                        .map(str::to_string)
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
        }
        DebriefState::Ready | DebriefState::Sent => {}
    }
    let parsed = match &l.read {
        Some(Ok(d)) => d,
        Some(Err(problems)) => {
            tracing::warn!(debrief = id, "a debrief kept doesn't read");
            view.state = DebriefState::Failed;
            view.problems = problems.clone();
            return Ok(view);
        }
        None => {
            view.folders = folders(&l.files, &l.yours, &[]);
            return Ok(view);
        }
    };
    view.did = parsed.did.clone();
    view.how = parsed.how.clone();
    view.parts = debrief::parts_of(&parsed.how)
        .into_iter()
        .map(|(title, how)| PartOfChange { title, how })
        .collect();

    let research: HashMap<i64, Research> = latest_research(&mut conn, id).await?;
    let notes = store::notes(&mut conn, id).await?;
    let teachings = store::teachings(&mut conn, id).await?;
    let teaching_of = |key: &str| teachings.iter().find(|t| t.key == key);
    let skills = skills_for_teaching(app, &l.row.root);
    // Every call in the work is there to teach from: one kept from before
    // decisions and choices were one list reads the same.
    let mut approach = Vec::new();
    for (row, d) in l.rows.iter().zip(parsed.items()) {
        let first = d.lines.first();
        let path = first.map(|f| f.path.clone());
        let file = path
            .as_deref()
            .and_then(|p| l.files.iter().find(|f| f.path == p));
        let choice = choice_of(row);
        let r = research.get(&row.id);
        let key = approach_key(&d.title);
        let skill = chosen_skill(
            &mut conn,
            teaching_of(&key),
            d.skill.as_deref(),
            &skills,
            path.as_deref(),
        )
        .await?;
        let teaching = Some(teaching_view(
            key,
            teaching_of_key(&teachings, d),
            skill,
            "",
        ));
        let item = DecisionView {
            n: u32::try_from(row.number).unwrap_or(0),
            title: d.title.clone(),
            why: d.why.clone(),
            from: d.from,
            group: d.part.clone(),
            place: place(&d.lines),
            could_have: d.could_have.clone(),
            rests_on: d.rests_on.clone(),
            choice,
            status: status_of(choice, r),
            note: row.note.clone().unwrap_or_default(),
            question: r
                .map(|r| r.question.clone())
                .unwrap_or_else(|| QUESTION.into()),
            notes: notes
                .iter()
                .find(|n| n.key == approach_key(&d.title))
                .map(|n| n.markdown.clone())
                .unwrap_or_default(),
            questions: {
                let mut all = store::research(&mut conn, row.id).await?;
                all.reverse();
                all.iter()
                    .map(|r| AskedView {
                        id: r.id,
                        question: r.question.clone(),
                        state: answer_state(&r.state),
                        markdown: r.answer.clone().filter(|_| r.state == "ready"),
                        suggests: suggests(r.answer.as_deref()),
                        placed: r.placed_at.is_some(),
                    })
                    .collect()
            },
            research: r.map(|r| ResearchView {
                state: answer_state(&r.state),
                markdown: r.answer.clone().filter(|_| r.state == "ready"),
                suggests: suggests(r.answer.as_deref()),
            }),
            lines: d
                .lines
                .iter()
                .map(|l| ItemLines {
                    path: l.path.clone(),
                    ranges: l.ranges.clone(),
                })
                .collect(),
            teaching,
            ask: d.ask.clone(),
            hints: d.hints.clone(),
            ways: d.ways.clone(),
            heading: d.heading.clone(),
            section: d.section,
            code: first
                .map(|f| code_of(f, file, d.from == Origin::Edit || l.yours.contains(&f.path)))
                .unwrap_or_default(),
            lang: path
                .as_deref()
                .and_then(kelve_core::code::language)
                .map(str::to_string),
            path,
        };
        approach.push(item);
    }

    // What it rests on, with what the person knows already, and what was
    // explained.
    let known: HashSet<String> = crate::spec::read(app)
        .iter()
        .map(|n| store::idea_key(n))
        .collect();
    // The same idea for the same code is explained once: whichever
    // debrief asked first.
    view.ideas = Vec::new();
    let every = &approach;
    // An idea named in the prose can be explained, whether it's listed or not.
    let mut ideas = parsed.rests_on.clone();
    let prose = [&parsed.did, &parsed.how]
        .into_iter()
        .chain(parsed.items().map(|d| &d.why))
        .chain(parsed.used.iter().map(|u| &u.how));
    for term in prose.flat_map(|t| debrief::terms(t)) {
        if !ideas
            .iter()
            .any(|i| store::idea_key(&i.name) == store::idea_key(&term))
        {
            ideas.push(debrief::Idea {
                name: term,
                what: String::new(),
            });
        }
    }
    for i in &ideas {
        let key = store::idea_key(&i.name);
        let print = print_of(id, &i.name, every);
        let explained: Option<Explanation> = store::explained(&mut conn, &i.name, &print).await?;
        view.ideas.push(IdeaView {
            name: i.name.clone(),
            what: i.what.clone(),
            new_to_you: !known.contains(&key),
            explanation: explained.map(|e| ExplanationView {
                state: answer_state(&e.state),
                markdown: e.answer.clone().filter(|_| e.state == "ready"),
            }),
        });
    }

    // What it used from the person's skills, and what they can teach from it.
    let mut used = Vec::new();
    for u in &parsed.used {
        let teaching = if u.followed == debrief::Followed::NotFollowed {
            let key = format!("used:{}:{}", u.skill, u.part);
            let kept = teaching_of(&key);
            let skill = chosen_skill(&mut conn, kept, Some(&u.skill), &skills, None).await?;
            Some(teaching_view(key, kept, skill, ""))
        } else {
            None
        };
        // The part it names, the person's own or the project's, by its
        // heading normalised: whether it works, and that it held, or didn't.
        let key = kelve_core::skills::normalise(&u.part);
        let mut found = None;
        for root in ["", l.row.root.as_str()] {
            if let Some(s) = kelve_store::skills::by_name(&mut conn, root, &u.skill).await?
                && let Some(p) = kelve_store::skills::parts(&mut conn, s.id, false)
                    .await?
                    .into_iter()
                    .find(|p| p.key == key)
            {
                found = Some(p);
                break;
            }
        }
        let works = found.as_ref().is_some_and(|p| p.state == "works");
        if let Some(p) = &found
            && u.followed != debrief::Followed::DidntApply
        {
            kelve_store::skills::record_held(
                &mut conn,
                p.id,
                id,
                u.followed == debrief::Followed::Followed,
                &u.how,
            )
            .await?;
            if u.followed == debrief::Followed::Followed {
                crate::counts::count_once_on(
                    app,
                    &mut conn,
                    "parts.held",
                    &format!("{}:{id}", p.id),
                )
                .await;
            }
        }
        used.push(UsedPart {
            skill: target(&u.skill, &u.skill, false),
            heading: u.part.clone(),
            followed: u.followed,
            how: u.how.clone(),
            works,
            teaching,
        });
    }
    view.used = used;

    // What kelve caught them correcting or changing, ready to teach: what
    // they taught stays, what they've yet to answer waits for them.
    for c in kelve_store::candidates::of_debrief(&mut conn, id).await? {
        let key = format!("caught:{}", c.id);
        let kept = teaching_of(&key);
        let waiting = matches!(c.state.as_str(), "proposed" | "dismissed");
        if c.relation != "new" || !(waiting || kept.is_some()) {
            continue;
        }
        let skill = match c.skill {
            Some(s) => kelve_store::skills::get(&mut conn, s).await?,
            None => None,
        };
        let skill = match kept.map(|t| t.target.as_str()).filter(|t| !t.is_empty()) {
            Some(name) => named_target(name, &skills),
            None => match skill {
                Some(s) => target(&s.name, &s.work, s.state != "made"),
                None => target(&c.work, &c.work, true),
            },
        };
        let evidence = kelve_store::candidates::evidence_for(&mut conn, c.id).await?;
        let first = evidence.first();
        // Caught in an earlier piece of work, and not answered then: it says so.
        let from = match first.and_then(|e| e.handover) {
            Some(h) if Some(h) != l.row.handover => Some(
                handovers::get(&mut conn, h)
                    .await?
                    .map(|h| h.title.trim().to_string())
                    .unwrap_or_default(),
            ),
            _ => None,
        };
        view.caught.push(CaughtView {
            id: c.id,
            kind: first.map_or("message", |e| e.kind.as_str()).to_string(),
            heading: c.heading.clone(),
            said: first.map(|e| e.text.clone()).unwrap_or_default(),
            path: first.map(|e| e.path.clone()).filter(|p| !p.is_empty()),
            left: c.state == "dismissed",
            from,
            // The agent's draft is a draft: the person's words start empty.
            teaching: teaching_view(key, kept, skill, candidate_words(&c.body)),
        });
    }

    view.folders = folders(&l.files, &l.yours, &approach);
    view.approach = approach;
    view.skills = skills;
    view.on_send = on_send(&view, view.state == DebriefState::Sent);
    if view.state == DebriefState::Sent {
        let (became, check) = became(app, id, &HashMap::new()).await?;
        view.became = became;
        view.check = check;
    }
    Ok(view)
}

/// What a choice in how it went about the work is taught under: its title,
/// so it stays with it as the debrief is brought up to date.
pub(crate) fn approach_key(title: &str) -> String {
    format!("approach:{title}")
}

fn teaching_of_key<'a>(teachings: &'a [Teaching], d: &Decision) -> Option<&'a Teaching> {
    let key = approach_key(&d.title);
    teachings.iter().find(|t| t.key == key)
}

/// What the person is teaching from one place: their words so far, and the
/// agent's draft, when it has one, which is never theirs until they write.
fn teaching_view(
    key: String,
    kept: Option<&Teaching>,
    skill: SkillTarget,
    draft: &str,
) -> TeachingView {
    TeachingView {
        key,
        words: kept.map(|t| t.words.clone()).unwrap_or_default(),
        taught: kept.is_some_and(|t| t.taught),
        skill,
        draft: draft.to_string(),
    }
}

/// The skills what's taught can go in: those the person has.
fn skills_for_teaching(app: &Shared, root: &str) -> Vec<SkillTarget> {
    let mut out: Vec<SkillTarget> = crate::agent_loop::files::all(app, Some(root))
        .iter()
        .map(|s| target(&s.name, &s.name, false))
        .collect();
    out.sort_by(|a, b| a.title.cmp(&b.title));
    out
}

/// The skill a name means: one they have, the skill for a kind of work they
/// don't have yet, or a new one.
fn named_target(name: &str, skills: &[SkillTarget]) -> SkillTarget {
    if name == NEW_SKILL {
        return SkillTarget {
            name: NEW_SKILL.into(),
            title: "a new skill".into(),
            new: true,
        };
    }
    skills
        .iter()
        .find(|s| s.name == name)
        .cloned()
        .unwrap_or_else(|| target(name, name, true))
}

/// The skill what's taught goes in: the person's choice; else the one the
/// agent named, if they have it; else the one for the kind of work.
async fn chosen_skill(
    conn: &mut kelve_store::Conn,
    kept: Option<&Teaching>,
    named: Option<&str>,
    skills: &[SkillTarget],
    path: Option<&str>,
) -> ApiResult<SkillTarget> {
    if let Some(name) = kept.map(|t| t.target.as_str()).filter(|t| !t.is_empty()) {
        return Ok(named_target(name, skills));
    }
    if let Some(found) = named.and_then(|n| skills.iter().find(|s| s.name == n)) {
        return Ok(found.clone());
    }
    let work = path.and_then(kind_of).unwrap_or(WorkKind::Everywhere);
    Ok(
        match kelve_store::skills::like_for(conn, work.name()).await? {
            Some(s) => target(&s.name, &s.work, false),
            None => target(work.name(), work.name(), true),
        },
    )
}

/// A candidate's words without its heading.
fn candidate_words(markdown: &str) -> &str {
    let t = markdown.trim();
    match t.split_once('\n') {
        Some((first, rest)) if first.trim_start().starts_with("###") => rest.trim(),
        _ if t.starts_with("###") => "",
        _ => t,
    }
}

fn step(text: &str, done: bool, now: bool) -> WritingStep {
    WritingStep {
        text: text.into(),
        done,
        now,
    }
}

/// The latest research on each decision of a debrief, by the decision's id.
async fn latest_research(
    conn: &mut kelve_store::Conn,
    id: i64,
) -> ApiResult<HashMap<i64, Research>> {
    Ok(kelve_store::home::research_of(conn, id)
        .await?
        .into_iter()
        .map(|r| (r.decision, r))
        .collect())
}

/// Every file of the change, by folder: the folders with decisions first,
/// the top folder last.
fn folders(
    handed: &[HandedFile],
    yours: &HashSet<String>,
    decisions: &[DecisionView],
) -> Vec<DebriefFolder> {
    let mut by: BTreeMap<String, Vec<DebriefFile>> = BTreeMap::new();
    for f in handed {
        let folder = match f.path.rsplit_once('/') {
            Some((dir, _)) => format!("{dir}/"),
            None => String::new(),
        };
        let mut ns: Vec<u32> = decisions
            .iter()
            .filter(|d| d.path.as_deref() == Some(f.path.as_str()))
            .map(|d| d.n)
            .collect();
        ns.sort_unstable();
        by.entry(folder).or_default().push(DebriefFile {
            path: f.path.clone(),
            added: u32::try_from(f.added).unwrap_or(0),
            removed: u32::try_from(f.removed).unwrap_or(0),
            yours: yours.contains(&f.path),
            decisions: ns,
            shown: f.skip.is_none(),
        });
    }
    let mut out: Vec<(bool, String, Vec<DebriefFile>)> = by
        .into_iter()
        .map(|(name, mut files)| {
            files.sort_by_key(|f| (f.decisions.is_empty() && !f.yours, f.path.clone()));
            let with = files.iter().any(|f| !f.decisions.is_empty() || f.yours);
            (with, name, files)
        })
        .collect();
    out.sort_by_key(|(with, name, _)| (!with, name.is_empty(), name.clone()));
    let all = handed.len() <= OPEN_FOLDERS;
    out.into_iter()
        .enumerate()
        .map(|(i, (_, name, mut files))| {
            let count = u32::try_from(files.len()).unwrap_or(0);
            files.truncate(FOLDER_FILES);
            DebriefFolder {
                name: if name.is_empty() {
                    "the top folder".into()
                } else {
                    name
                },
                count,
                open: all || i == 0,
                files,
            }
        })
        .collect()
}

/// What happens when the debrief is sent, a line each; or, once it's sent,
/// what's happening.
pub(crate) fn on_send(view: &DebriefView, sent: bool) -> Vec<SendLine> {
    let line = |kind, text: String, action: Option<&str>, to: Option<String>| SendLine {
        kind,
        text,
        action: action.map(str::to_string),
        to,
    };
    let mut out = Vec::new();
    let teachings: Vec<&TeachingView> = view
        .approach
        .iter()
        .filter_map(|d| d.teaching.as_ref())
        .chain(view.used.iter().filter_map(|u| u.teaching.as_ref()))
        .chain(view.caught.iter().map(|c| &c.teaching))
        .collect();
    // Into the person's skills: by skill, those they have first.
    let mut skills: Vec<&SkillTarget> = Vec::new();
    for t in teachings.iter().filter(|t| t.taught) {
        if !skills.iter().any(|s| s.name == t.skill.name) {
            skills.push(&t.skill);
        }
    }
    skills.sort_by_key(|s| s.new);
    if !skills.is_empty() {
        let names: Vec<String> = skills
            .iter()
            .map(|s| {
                if s.name == NEW_SKILL {
                    s.title.clone()
                } else if s.new {
                    format!("a new {} skill", s.title)
                } else {
                    format!("your {} skill", s.title)
                }
            })
            .collect();
        let one = (skills.len() == 1 && !skills[0].new).then(|| skills[0]);
        out.push(line(
            if skills.iter().any(|s| s.new) {
                SendKind::NewSkill
            } else {
                SendKind::Skill
            },
            format!(
                "What you taught me goes into {}, next time I work.",
                and(&names)
            ),
            sent.then_some(if one.is_some() {
                "See the skill"
            } else {
                "See your skills"
            }),
            sent.then(|| match one {
                Some(s) => format!("skills/{}", s.name),
                None => "skills".to_string(),
            }),
        ));
    }
    let looking = view
        .approach
        .iter()
        .filter(|d| d.status == DecisionStatus::Researching)
        .count();
    if looking > 0 {
        let things = if looking == 1 {
            "1 thing".to_string()
        } else {
            format!("{looking} things")
        };
        out.push(line(
            SendKind::Research,
            format!("I’ll look into {things} next time I work. You don’t have to wait: home will tell you when it’s ready."),
            sent.then_some("Open the debrief"),
            sent.then(|| format!("debrief/{}", view.id)),
        ));
    }
    let unfinished = teachings
        .iter()
        .filter(|t| !t.taught && !t.key.starts_with("caught:") && !t.words.trim().is_empty())
        .count();
    if unfinished > 0 && !sent {
        out.push(line(
            SendKind::Open,
            if unfinished == 1 {
                "You started teaching me something and haven’t finished. It won’t go in a skill unless you do.".to_string()
            } else {
                format!("You started teaching me {unfinished} things and haven’t finished. They won’t go in a skill unless you do.")
            },
            None,
            None,
        ));
    }
    let not_taught = view
        .caught
        .iter()
        .filter(|c| !c.left && !c.teaching.taught)
        .count();
    if not_taught > 0 && !sent {
        out.push(line(
            SendKind::Open,
            if not_taught == 1 {
                "What you corrected and didn’t teach comes back in your next debrief.".to_string()
            } else {
                format!("The {not_taught} things you corrected and didn’t teach come back in your next debrief.")
            },
            None,
            None,
        ));
    }
    if skills.is_empty() {
        out.push(line(
            SendKind::Open,
            "Nothing goes into your skills this time, and that’s fine.".into(),
            None,
            None,
        ));
    }
    out
}

/// A debrief the person can still answer: written, and not sent.
async fn answerable(app: &Shared, id: i64) -> ApiResult<Loaded> {
    let l = load(app, id).await?;
    match l.row.state.as_str() {
        "ready" => Ok(l),
        // Being brought up to date: answers are kept by the decision's title.
        "waiting" | "writing" if l.row.markdown.is_some() => Ok(l),
        "sent" => Err(ApiError::conflict(
            "This debrief was sent to your agent, so it can't change now.",
        )),
        _ => Err(ApiError::conflict(
            "Your agent hasn't finished this debrief yet. Wait for it to be on home.",
        )),
    }
}

fn decision_row(l: &Loaded, n: u32) -> ApiResult<&Row> {
    l.rows
        .iter()
        .find(|r| r.number == i64::from(n))
        .ok_or_else(|| {
            ApiError::not_found("That decision isn't in this debrief any more. Reload the page.")
        })
}

fn parsed_decision(l: &Loaded, n: u32) -> Option<&Decision> {
    match &l.read {
        Some(Ok(d)) => d.items().nth(usize::try_from(n).ok()?.checked_sub(1)?),
        _ => None,
    }
}

/// How far the person has got through a debrief, one thing at a time.
pub async fn reach(app: &Shared, id: i64, reached: u32) -> ApiResult<()> {
    load(app, id).await?;
    let mut conn = app.db.acquire().await?;
    store::reach(&mut conn, id, i64::from(reached)).await?;
    Ok(())
}

/// What the person is teaching their agent from one place in a debrief, in
/// their own words: kept as they write, so a draft keeps itself, and taught
/// when they say so, for when the debrief goes.
pub async fn teach(
    app: &Shared,
    id: i64,
    key: &str,
    words: &str,
    taught: bool,
    target: Option<&str>,
) -> ApiResult<()> {
    answerable(app, id).await?;
    let v = view(app, id).await?;
    let known = v
        .approach
        .iter()
        .filter_map(|d| d.teaching.as_ref())
        .chain(v.used.iter().filter_map(|u| u.teaching.as_ref()))
        .chain(v.caught.iter().map(|c| &c.teaching))
        .find(|t| t.key == key);
    let Some(known) = known else {
        return Err(ApiError::not_found(
            "That isn't in this debrief any more. Reload the page.",
        ));
    };
    if words.chars().count() > MOST_WORDS {
        return Err(ApiError::bad_request(format!(
            "That's too long for one thing to teach. Say it in at most {MOST_WORDS} characters."
        )));
    }
    if taught && words.trim().is_empty() {
        return Err(ApiError::bad_request(
            "Write what you want to teach your agent first.",
        ));
    }
    if let Some(name) = target.filter(|t| !t.is_empty() && *t != NEW_SKILL)
        && !v.skills.iter().any(|s| s.name == name)
        && !known.skill.new
    {
        return Err(ApiError::not_found(
            "That skill isn't there any more. Choose another.",
        ));
    }
    let mut conn = app.db.acquire().await?;
    store::teach(
        &mut conn,
        id,
        &Teaching {
            key: key.to_string(),
            words: kelve_core::redact::redact(words),
            taught,
            target: target.unwrap_or_default().to_string(),
            candidate: None,
        },
    )
    .await?;
    drop(conn);
    app.publish(ServerEvent::Debriefs);
    Ok(())
}

/// The person takes back what they taught, from a debrief they sent: before
/// it's placed, it won't be; after, it comes out of the skill, as any change
/// kelve made to a skill can.
pub async fn take_back(app: &Shared, id: i64, key: &str) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    store::get(&mut conn, id).await?.ok_or_else(not_found)?;
    let candidate = match key.strip_prefix("caught:").and_then(|c| c.parse().ok()) {
        Some(c) => Some(c),
        None => store::taught_candidate(&mut conn, id, key).await?,
    };
    store::untaught(&mut conn, id, key).await?;
    if let Some(c) = candidate {
        let found = kelve_store::candidates::get(&mut conn, c).await?;
        let edit = kelve_store::agent_loop::edit_of(&mut conn, c).await?;
        match (found.map(|c| c.state), edit) {
            (Some(state), Some(edit)) if state == "accepted" => {
                drop(conn);
                crate::agent_loop::files::undo(app, edit.id).await?;
            }
            (Some(state), _) if state != "accepted" => {
                kelve_store::candidates::decide(&mut conn, c, "dismissed", None).await?;
                drop(conn);
            }
            _ => drop(conn),
        }
    } else {
        drop(conn);
    }
    app.publish(ServerEvent::Debriefs);
    app.publish(ServerEvent::Skills);
    Ok(())
}

/// The person leaves something kelve caught, for now, or takes that back.
pub async fn leave(app: &Shared, id: i64, candidate: i64, left: bool) -> ApiResult<()> {
    answerable(app, id).await?;
    let mut conn = app.db.acquire().await?;
    let found = kelve_store::candidates::get(&mut conn, candidate).await?;
    if found.as_ref().and_then(|c| c.debrief) != Some(id) {
        return Err(ApiError::not_found(
            "That isn't in this debrief any more. Reload the page.",
        ));
    }
    kelve_store::candidates::decide(
        &mut conn,
        candidate,
        if left { "dismissed" } else { "proposed" },
        None,
    )
    .await?;
    drop(conn);
    app.publish(ServerEvent::Debriefs);
    Ok(())
}

/// The person asks their agent to look into a decision, with their
/// question: it waits for their agent, who answers under the decision.
pub async fn look_into(app: &Shared, id: i64, n: u32, question: &str) -> ApiResult<()> {
    let l = answerable(app, id).await?;
    let row = decision_row(&l, n)?;
    let question = question.trim();
    if question.is_empty() {
        return Err(ApiError::bad_request(
            "Ask your agent something: what you'd like it to find out.",
        ));
    }
    if question.chars().count() > MOST_QUESTION {
        return Err(ApiError::bad_request(format!(
            "Ask in fewer words: at most {MOST_QUESTION} characters."
        )));
    }
    let question = kelve_core::redact::redact(question);
    let mut conn = app.db.acquire().await?;
    let research = store::ask_research(&mut conn, row.id, &question).await?;
    kelve_store::home::decide(&mut conn, row.id, Some("look"), None).await?;
    drop(conn);
    v2jobs::queue(
        app,
        v2jobs::RESEARCH,
        // By the question, as a choice can have several.
        &research.to_string(),
        json!({ "debrief": id, "decision": row.id, "number": n, "research": research }),
    )
    .await
    .map_err(|e| ApiError::internal(format!("couldn't queue research: {e:?}")))?;
    app.publish(ServerEvent::Debriefs);
    app.publish(ServerEvent::Asks);
    Ok(())
}

/// One question they asked is gone: never mind if it's still waiting, or an
/// answer they've finished with. What's written in their notes stays.
pub async fn forget_question(app: &Shared, id: i64, n: u32, research: i64) -> ApiResult<()> {
    let l = load(app, id).await?;
    let row = decision_row(&l, n)?;
    let mut conn = app.db.acquire().await?;
    if store::forget_research(&mut conn, row.id, research).await?
        && let Some(ask) =
            kelve_store::asks::by_key(&mut conn, &format!("research:{research}")).await?
    {
        kelve_store::asks::drop(&mut conn, ask.id).await?;
    }
    drop(conn);
    app.publish(ServerEvent::Debriefs);
    app.publish(ServerEvent::Asks);
    Ok(())
}

/// The most anyone writes about one choice.
const MOST_NOTES: usize = 100_000;

/// What the person has written about a choice, kept as they write, by the
/// choice's title: it stays theirs when the debrief's sent or rewritten, even
/// if the choice is gone. Secrets are masked here as everywhere, and it goes
/// to no job and no service.
pub async fn keep_notes(
    app: &Shared,
    id: i64,
    title: &str,
    markdown: &str,
    placed: &[i64],
) -> ApiResult<()> {
    if markdown.chars().count() > MOST_NOTES {
        return Err(ApiError::bad_request(format!(
            "That's too long to keep. Say it in at most {MOST_NOTES} characters."
        )));
    }
    let v = view(app, id).await?;
    let key = approach_key(title);
    let mut conn = app.db.acquire().await?;
    let there = v.approach.iter().any(|a| a.title == title)
        || store::notes(&mut conn, id)
            .await?
            .iter()
            .any(|n| n.key == key);
    if !there {
        return Err(ApiError::not_found(
            "That isn't in this debrief any more. Reload the page.",
        ));
    }
    store::keep_note(
        &mut conn,
        id,
        &key,
        title,
        &kelve_core::redact::redact(markdown),
    )
    .await?;
    store::place_research(&mut conn, id, placed).await?;
    Ok(())
}

/// The person asks for an idea the work rests on to be explained: once for
/// the same code, kept.
pub async fn explain(app: &Shared, id: i64, idea: &str) -> ApiResult<()> {
    let v = view(app, id).await?;
    let Some(found) = v
        .ideas
        .iter()
        .find(|i| store::idea_key(&i.name) == store::idea_key(idea))
    else {
        return Err(ApiError::not_found(
            "That idea isn't in this debrief. Reload the page.",
        ));
    };
    if found
        .explanation
        .as_ref()
        .is_some_and(|e| e.state != AnswerState::Failed)
    {
        return Ok(());
    }
    let print = print_of(id, &found.name, &v.approach);
    let mut conn = app.db.acquire().await?;
    let asked = store::ask_explain(&mut conn, Some(id), &found.name, &print).await?;
    drop(conn);
    v2jobs::queue(
        app,
        v2jobs::EXPLAIN,
        &asked.to_string(),
        json!({ "debrief": id, "explanation": asked, "idea": found.name }),
    )
    .await
    .map_err(|e| ApiError::internal(format!("couldn't queue an explanation: {e:?}")))?;
    app.publish(ServerEvent::Debriefs);
    app.publish(ServerEvent::Asks);
    Ok(())
}

/// The person knows an idea: kept in `marks.md`, so it's new to them
/// nowhere.
pub async fn know(app: &Shared, idea: &str) -> ApiResult<()> {
    let idea = idea.trim();
    if idea.is_empty() {
        return Err(ApiError::bad_request("Say which idea you know."));
    }
    let mut known = crate::spec::read(app);
    if !known
        .iter()
        .any(|n| store::idea_key(n) == store::idea_key(idea))
    {
        known.push(idea.to_string());
        crate::spec::save(app, known)?;
    }
    app.publish(ServerEvent::Spec);
    app.publish(ServerEvent::Debriefs);
    Ok(())
}

/// Sends the debrief to the person's agent: what's still open is accepted; a
/// job for each decision they want another way, and for what they taught and
/// want this work redone by; and a job to place what they taught in their
/// skills. Research asked keeps running.
pub async fn send(app: &Shared, id: i64) -> ApiResult<DebriefView> {
    let l = answerable(app, id).await?;
    if l.row.state != "ready" {
        return Err(ApiError::conflict(
            "Your agent is bringing this debrief up to date. Send it once that's done.",
        ));
    }
    let v = view(app, id).await?;
    let mut conn = app.db.acquire().await?;
    // What they taught from what kelve caught goes in their words.
    for c in v.caught.iter().filter(|c| c.teaching.taught) {
        let body = crate::agent_loop::files::part_markdown(
            &c.heading,
            &kelve_core::learn::taught_text(&c.teaching.words),
        );
        kelve_store::candidates::reword(&mut conn, c.id, &body).await?;
    }
    if !store::sent(&mut conn, id).await? {
        return Err(ApiError::conflict(
            "This debrief was sent to your agent already.",
        ));
    }
    crate::counts::count_on(app, &mut conn, "debriefs.sent").await;
    {}
    drop(conn);
    v2jobs::queue(
        app,
        v2jobs::LEARN,
        &format!("debrief:{id}"),
        json!({ "debrief": id }),
    )
    .await
    .map_err(|e| ApiError::internal(format!("couldn't ask the agent to learn: {e:?}")))?;
    app.publish(ServerEvent::Debriefs);
    app.publish(ServerEvent::Asks);
    view(app, id).await
}

/// What a sent debrief taught, as the parts of skills it became, each with
/// how its check is going; and checking those not checked yet, in the
/// first skill that has any. `from` names the work each came from, by what
/// it was taught under, when the day's sitting taught it.
pub(crate) async fn became(
    app: &Shared,
    id: i64,
    from: &HashMap<String, String>,
) -> ApiResult<(Vec<TaughtPart>, Option<DebriefCheck>)> {
    use kelve_core::skills::{PartKey, normalise};
    use kelve_store::{candidates, checking, skills as kept};
    let mut conn = app.db.acquire().await?;
    let taught: Vec<Teaching> = store::teachings(&mut conn, id)
        .await?
        .into_iter()
        .filter(|t| t.taught && !t.words.trim().is_empty())
        .collect();
    let mut out = Vec::new();
    let mut skills_seen: Vec<kept::Skill> = Vec::new();
    for t in &taught {
        let candidate = match t.candidate {
            Some(c) => candidates::get(&mut conn, c).await?,
            None => None,
        };
        let skill = match candidate.as_ref().and_then(|c| c.skill) {
            Some(s) => kept::get(&mut conn, s).await?,
            None => None,
        };
        let placed = candidate.as_ref().is_some_and(|c| c.state == "accepted");
        let heading = candidate.as_ref().map_or_else(
            || {
                t.words
                    .lines()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or_default()
                    .trim()
                    .to_string()
            },
            |c| c.heading.clone(),
        );
        let Some(skill) = skill.filter(|_| placed) else {
            out.push(TaughtPart {
                skill: String::new(),
                skill_title: String::new(),
                key: format!("taught:{}", t.key),
                heading,
                placed: false,
                check: PartCheck::NotChecked,
                hint: String::new(),
                progress: None,
                from: from.get(&t.key).cloned(),
            });
            continue;
        };
        let rows = kept::parts(&mut conn, skill.id, false).await?;
        let row = rows.iter().find(|r| r.key == normalise(&heading));
        let being_done = crate::skill_checks::being_done(&mut conn, skill.id).await?;
        let held = crate::your_agent::held_of(&mut conn, skill.id).await?;
        let check = row.map_or(PartCheck::NotChecked, |r| {
            crate::your_agent::check_of(
                &r.state,
                being_done.contains(&r.id),
                held.get(&r.id).map_or(0, |h| h.0),
            )
        });
        let progress = match row {
            Some(r) if matches!(check, PartCheck::Waiting | PartCheck::Checking) => {
                let (done, of) = checking::progress(&mut conn, r.id).await?;
                Some(CheckProgress {
                    done: u32::try_from(done).unwrap_or(0),
                    of: u32::try_from(of).unwrap_or(0),
                })
            }
            _ => None,
        };
        out.push(TaughtPart {
            skill: address(&skill),
            skill_title: crate::your_agent::title(app, &skill),
            key: PartKey::new(&skill.name, &heading).to_string(),
            heading,
            placed: row.is_some(),
            check,
            hint: row.and_then(|r| r.note.clone()).unwrap_or_default(),
            progress,
            from: from.get(&t.key).cloned(),
        });
        if !skills_seen.iter().any(|s| s.id == skill.id) {
            skills_seen.push(skill);
        }
    }
    drop(conn);
    // Checking: the parts not checked yet, in the first skill with any.
    let mut check = None;
    for skill in &skills_seen {
        let mine: Vec<&TaughtPart> = out
            .iter()
            .filter(|p| p.placed && p.skill == address(skill) && p.check == PartCheck::NotChecked)
            .collect();
        if mine.is_empty() {
            continue;
        }
        let offer = crate::skill_checks::offer(app, skill).await?;
        let keys: Vec<String> = mine
            .iter()
            .filter(|p| offer.parts.iter().any(|o| o.key == p.key))
            .map(|p| p.key.clone())
            .collect();
        let n = u32::try_from(keys.len()).unwrap_or(0);
        check = Some(DebriefCheck {
            skill: address(skill),
            held: keys.is_empty().then(|| {
                offer
                    .held
                    .clone()
                    .unwrap_or_else(|| "This week’s checks are used up.".to_string())
            }),
            keys,
            tasks: offer.tasks,
            runs: offer.tasks * 2 * n,
            when: offer.when,
        });
        break;
    }
    Ok((out, check))
}

/// A skill as the app addresses it: by name in the person's own skills,
/// by number in a project's.
fn address(skill: &kelve_store::skills::Skill) -> String {
    if skill.root.is_empty() {
        skill.name.clone()
    } else {
        skill.id.to_string()
    }
}

/// Asks the agent for a debrief that failed, again.
pub async fn again(app: &Shared, id: i64) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    let row = store::get(&mut conn, id).await?.ok_or_else(not_found)?;
    if !kelve_store::home::ask_again(&mut conn, id).await? {
        return Ok(());
    }
    drop(conn);
    queue_debrief(app, id, row.handover).await
}

async fn queue_debrief(app: &Shared, id: i64, handover: Option<i64>) -> ApiResult<()> {
    let Some(h) = handover else {
        return Err(ApiError::conflict(
            "kelve no longer has the work this debrief is about. Ask your agent to show it in kelve again.",
        ));
    };
    v2jobs::queue(
        app,
        v2jobs::DEBRIEF,
        &h.to_string(),
        json!({ "handover": h, "debrief": id }),
    )
    .await
    .map_err(|e| ApiError::internal(format!("couldn't ask for a debrief: {e:?}")))?;
    app.publish(ServerEvent::Debriefs);
    app.publish(ServerEvent::Asks);
    Ok(())
}

/// The person thinks their agent chose something worth teaching, in a debrief
/// that said there was nothing: it's written again, with what it chose.
pub async fn ask_how(app: &Shared, id: i64) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    let row = store::get(&mut conn, id).await?.ok_or_else(not_found)?;
    if !store::ask_how(&mut conn, id).await? {
        return Ok(());
    }
    drop(conn);
    queue_debrief(app, id, row.handover).await
}

/// Debrief it: the person wants a debrief of work too small for one. Its id.
pub async fn debrief_it(app: &Shared, handover: i64) -> ApiResult<i64> {
    let mut conn = app.db.acquire().await?;
    let h = handovers::get(&mut conn, handover).await?.ok_or_else(|| {
        ApiError::not_found(
            "kelve no longer has that work. Ask your agent to show it in kelve again.",
        )
    })?;
    if let Some(id) = kelve_store::home::debrief_of(&mut conn, handover).await? {
        return Ok(id);
    }
    drop(conn);
    // The agent loop's: asked for now, whatever the person's setting, and
    // kept as its piece of work's debrief.
    if h.opened.is_some() {
        return crate::agent_loop::debrief::anyway(app, h.id).await;
    }
    let mut conn = app.db.acquire().await?;
    let id = store::for_handover(&mut conn, h.id, &h.root, &h.session).await?;
    drop(conn);
    queue_debrief(app, id, Some(h.id)).await?;
    Ok(id)
}

/// A debrief's change, file by file: the change view's list.
pub async fn change(app: &Shared, id: i64) -> ApiResult<DebriefChangeView> {
    let v = view(app, id).await?;
    let l = load(app, id).await?;
    Ok(DebriefChangeView {
        id: v.id.clone(),
        title: v.title.clone(),
        files: v.files,
        added: v.added,
        removed: v.removed,
        folders: all_folders(&l.files, &l.yours, &v.approach),
    })
}

/// Every file, by folder, none left out: the change view lists them all.
fn all_folders(
    handed: &[HandedFile],
    yours: &HashSet<String>,
    decisions: &[DecisionView],
) -> Vec<DebriefFolder> {
    let mut out = folders(handed, yours, decisions);
    // Listed in full, past what the debrief shows.
    for f in &mut out {
        if f.files.len() < f.count as usize {
            let name = if f.name == "the top folder" {
                String::new()
            } else {
                f.name.clone()
            };
            let mut all: Vec<DebriefFile> = handed
                .iter()
                .filter(|h| match h.path.rsplit_once('/') {
                    Some((dir, _)) => format!("{dir}/") == name,
                    None => name.is_empty(),
                })
                .map(|h| DebriefFile {
                    path: h.path.clone(),
                    added: u32::try_from(h.added).unwrap_or(0),
                    removed: u32::try_from(h.removed).unwrap_or(0),
                    yours: yours.contains(&h.path),
                    decisions: decisions
                        .iter()
                        .filter(|d| d.path.as_deref() == Some(h.path.as_str()))
                        .map(|d| d.n)
                        .collect(),
                    shown: h.skip.is_none(),
                })
                .collect();
            all.sort_by_key(|f| (f.decisions.is_empty() && !f.yours, f.path.clone()));
            f.files = all;
        }
        f.open = true;
    }
    out
}

/// One file of a debrief's change, whole as it was handed over, the lines
/// it took out where they were, and each decision beside its first line.
pub async fn diff(app: &Shared, id: i64, path: &str) -> ApiResult<DebriefDiffView> {
    let v = view(app, id).await?;
    let l = load(app, id).await?;
    // A file the work didn't change, as the repository had it then.
    let Some(kept) = l.files.iter().find(|f| f.path == path) else {
        return crate::code::unchanged(app, l.handover.as_ref(), path).await;
    };
    // A big change keeps only so much code (`handover::ALL_TEXT`): a file
    // past it is listed with none, so its lines are read again from the
    // work, for a link to them to have something to show.
    let again = if not_kept(kept) {
        read_again(app, l.handover.as_ref(), path).await
    } else {
        None
    };
    let file = again.as_ref().unwrap_or(kept);
    Ok(file_diff(file, l.yours.contains(path), |lines| {
        let mut notes = Vec::new();
        for d in &v.approach {
            let Some(p) = parsed_decision(&l, d.n) else {
                continue;
            };
            let Some(first) = p
                .lines
                .iter()
                .find(|x| x.path == path)
                .and_then(|x| x.ranges.first().map(|r| r.from).or(Some(1)))
            else {
                continue;
            };
            let at = lines
                .iter()
                .position(|x| x.kind != DebriefLineKind::Removed && x.n.is_some_and(|n| n >= first))
                .unwrap_or(0);
            notes.push(DiffNote {
                at: u32::try_from(at + 1).unwrap_or(1),
                n: d.n,
                title: d.title.clone(),
                status: d.status,
                approach: true,
            });
        }
        notes
    }))
}

/// Whether a file changed, but a handover kept none of its code: it came
/// after there was no more room.
fn not_kept(file: &HandedFile) -> bool {
    file.skip.is_none()
        && file.text.is_none()
        && file.hunks.trim() == "[]"
        && file.added + file.removed > 0
}

/// A file of a handover read again from the work, as its change is now: for
/// one whose code wasn't kept. None when the work isn't there any more, or
/// the file isn't in its change.
async fn read_again(app: &Shared, handover: Option<&Handover>, path: &str) -> Option<HandedFile> {
    let opened = handover?.opened?;
    let open = crate::reader::opened(app, opened).await.ok()?;
    let path = path.to_string();
    tokio::task::spawn_blocking(move || {
        let change = crate::reader::change(&open).ok()?;
        let file = change.files.iter().find(|f| f.path == path)?.clone();
        let one = kelve_engine::git::Change {
            title: change.title.clone(),
            more: false,
            files: vec![file],
        };
        crate::handover::files_of(&one).0.into_iter().next()
    })
    .await
    .ok()
    .flatten()
}

/// A file as handed over, for the change view: whole, with the lines it/// A file as handed over, for the change view: whole, with the lines it
/// took out where they were, the person's own edits after as theirs, and
/// the notes beside its lines.
fn file_diff(
    file: &HandedFile,
    yours: bool,
    notes: impl FnOnce(&[DebriefLine]) -> Vec<DiffNote>,
) -> DebriefDiffView {
    let kind = if yours {
        "your edit"
    } else {
        match file.status.as_str() {
            "added" => "new",
            "deleted" => "deleted",
            _ => "changed",
        }
    };
    let shown = file.skip.is_none();
    let lines = if shown { whole(file) } else { Vec::new() };
    let notes = notes(&lines);
    DebriefDiffView {
        path: file.path.clone(),
        lang: kelve_core::code::language(&file.path).map(str::to_string),
        kind: kind.into(),
        shown,
        lines: lines
            .into_iter()
            .map(|mut x| {
                if yours && x.kind == DebriefLineKind::Added {
                    x.kind = DebriefLineKind::Yours;
                }
                x
            })
            .collect(),
        notes,
    }
}

/// What was handed over, as kept, while there's no debrief of it: its
/// files, and those the person changed after.
async fn handed(app: &Shared, id: i64) -> ApiResult<(Handover, Vec<HandedFile>, HashSet<String>)> {
    let mut conn = app.db.acquire().await?;
    let h = handovers::get(&mut conn, id).await?.ok_or_else(|| {
        ApiError::not_found("There's no such change. Go back to home to see your agent's work.")
    })?;
    let files = handovers::files(&mut conn, id).await?;
    let yours = kelve_store::candidates::edits_after(&mut conn, id)
        .await?
        .into_iter()
        .map(|e| e.path)
        .collect();
    Ok((h, files, yours))
}

/// What was handed over, file by file, while there's no debrief of it:
/// the change view's list, with no decisions.
pub async fn handover_change(app: &Shared, id: i64) -> ApiResult<DebriefChangeView> {
    let (h, files, yours) = handed(app, id).await?;
    let count = |n: i64| u32::try_from(n).unwrap_or(0);
    let title = [h.title.as_str(), h.change.as_str()]
        .into_iter()
        .find(|t| !t.trim().is_empty())
        .unwrap_or("Your agent's work")
        .to_string();
    Ok(DebriefChangeView {
        id: id.to_string(),
        title,
        files: count(h.files),
        added: count(h.added),
        removed: count(h.removed),
        folders: all_folders(&files, &yours, &[]),
    })
}

/// One file of what was handed over, while there's no debrief of it.
pub async fn handover_diff(app: &Shared, id: i64, path: &str) -> ApiResult<DebriefDiffView> {
    let (h, files, yours) = handed(app, id).await?;
    let Some(file) = files.iter().find(|f| f.path == path) else {
        return crate::code::unchanged(app, Some(&h), path).await;
    };
    Ok(file_diff(file, yours.contains(path), |_| Vec::new()))
}

/// A file as handed over, whole: its text with the lines its hunks took out
/// put back where they were. Without its text, its hunks alone, with a fold
/// for what's between.
pub(crate) fn whole(file: &HandedFile) -> Vec<DebriefLine> {
    let hunks = hunks_of(file);
    let kind = |k: &str| match k {
        "added" => DebriefLineKind::Added,
        "removed" => DebriefLineKind::Removed,
        _ => DebriefLineKind::Context,
    };
    let line = |kind, n, text: &str| DebriefLine {
        kind,
        n,
        text: text.to_string(),
        folded: 0,
    };
    let Some(text) = file.text.as_deref() else {
        let mut out = Vec::new();
        let mut last: Option<u32> = None;
        for h in &hunks {
            let first = h.lines.iter().find_map(|l| l.new);
            match (last, first) {
                (None, Some(f)) if f > 1 => out.push(DebriefLine {
                    kind: DebriefLineKind::Fold,
                    n: None,
                    text: String::new(),
                    folded: f - 1,
                }),
                (Some(a), Some(f)) if f > a + 1 => out.push(DebriefLine {
                    kind: DebriefLineKind::Fold,
                    n: None,
                    text: String::new(),
                    folded: f - a - 1,
                }),
                _ => {}
            }
            for l in &h.lines {
                out.push(line(kind(&l.kind), l.new.or(l.old), &l.text));
                if l.new.is_some() {
                    last = l.new;
                }
            }
        }
        return out;
    };
    // Lines taken out, by the line of the file they came before.
    let mut gone: BTreeMap<u32, Vec<&HunkLine>> = BTreeMap::new();
    let mut added: HashSet<u32> = HashSet::new();
    for h in &hunks {
        let mut next = h.lines.iter().find_map(|l| l.new).unwrap_or(1);
        for (i, l) in h.lines.iter().enumerate() {
            match l.kind.as_str() {
                "removed" => {
                    let before = h.lines[i..].iter().find_map(|x| x.new).unwrap_or(next);
                    gone.entry(before).or_default().push(l);
                }
                "added" => {
                    if let Some(n) = l.new {
                        added.insert(n);
                    }
                }
                _ => {}
            }
            if let Some(n) = l.new {
                next = n + 1;
            }
        }
    }
    let mut out = Vec::new();
    let count = u32::try_from(text.lines().count()).unwrap_or(u32::MAX);
    for (i, t) in text.lines().enumerate() {
        let n = u32::try_from(i + 1).unwrap_or(u32::MAX);
        for g in gone.remove(&n).unwrap_or_default() {
            out.push(line(DebriefLineKind::Removed, g.old, &g.text));
        }
        let k = if added.contains(&n) {
            DebriefLineKind::Added
        } else {
            DebriefLineKind::Context
        };
        out.push(line(k, Some(n), t));
    }
    // Taken out at the end.
    for (_, gs) in gone.range(count + 1..) {
        for g in gs {
            out.push(line(DebriefLineKind::Removed, g.old, &g.text));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use kelve_core::debrief::Range;

    fn handed(text: Option<&str>, hunks: &str) -> HandedFile {
        HandedFile {
            path: "src/retry.rs".into(),
            status: "modified".into(),
            moved_from: None,
            skip: None,
            added: 1,
            removed: 1,
            hunks: hunks.into(),
            text: text.map(str::to_string),
        }
    }

    const HUNKS: &str = r#"[{"lines":[
        {"kind":"context","old":1,"new":1,"text":"a"},
        {"kind":"removed","old":2,"new":null,"text":"b"},
        {"kind":"added","old":null,"new":2,"text":"B"},
        {"kind":"context","old":3,"new":3,"text":"c"}]}]"#;

    #[test]
    fn a_file_reads_whole_with_what_it_took_out_where_it_was() {
        let lines = whole(&handed(Some("a\nB\nc\nd\n"), HUNKS));
        let got: Vec<(DebriefLineKind, Option<u32>, &str)> = lines
            .iter()
            .map(|l| (l.kind, l.n, l.text.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                (DebriefLineKind::Context, Some(1), "a"),
                (DebriefLineKind::Removed, Some(2), "b"),
                (DebriefLineKind::Added, Some(2), "B"),
                (DebriefLineKind::Context, Some(3), "c"),
                (DebriefLineKind::Context, Some(4), "d"),
            ]
        );
        // Without its text, its hunks, after a fold for what's before.
        let far = HUNKS
            .replace("\"new\":1,", "\"new\":10,")
            .replace("\"new\":2,", "\"new\":11,")
            .replace("\"new\":3,", "\"new\":12,");
        let lines = whole(&handed(None, &far));
        assert_eq!((lines[0].kind, lines[0].folded), (DebriefLineKind::Fold, 9));
        assert_eq!(lines.len(), 5);
    }

    #[test]
    fn a_decisions_code_is_its_own_lines_and_whats_taken_out_among_them() {
        let lines = debrief::Lines {
            path: "src/retry.rs".into(),
            ranges: vec![Range::new(2, 2)],
        };
        let code = code_of(&lines, Some(&handed(None, HUNKS)), false);
        let kinds: Vec<DebriefLineKind> = code.iter().map(|l| l.kind).collect();
        assert_eq!(kinds, [DebriefLineKind::Removed, DebriefLineKind::Added]);
        // What the person changed after handover is theirs.
        let code = code_of(&lines, Some(&handed(None, HUNKS)), true);
        assert_eq!(code[1].kind, DebriefLineKind::Yours);
    }

    #[test]
    fn places_read_as_people_say_them() {
        let l = |path: &str, ranges: &[(u32, u32)]| debrief::Lines {
            path: path.into(),
            ranges: ranges.iter().map(|(a, b)| Range::new(*a, *b)).collect(),
        };
        assert_eq!(
            place(&[l("src/fetch.rs", &[(59, 66)])]),
            "src/fetch.rs, lines 59 to 66"
        );
        assert_eq!(
            place(&[l("src/args.rs", &[(15, 15)])]),
            "src/args.rs, line 15"
        );
        assert_eq!(
            place(&[l("a.rs", &[(1, 2), (5, 5)]), l("b.rs", &[])]),
            "a.rs, lines 1 to 2 and 5; b.rs"
        );
    }
}
