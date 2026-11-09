//! Home (board LoopHome): the person's agent, the one skill closest to a
//! verified score as a track and the rest in a line, the top line, which
//! only tells and opens, and what happened lately, a day at a time. The
//! line under the agent's name is the jobs session's (`/api/jobs-session`).
//! Read from what kelve keeps: work handed over, what happened in the
//! person's skills, what checks found and verified scores.

use std::sync::Mutex;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use kelve_core::Timestamp;
use kelve_core::character::Move;
use kelve_core::skills::work::WorkKind;
use kelve_core::views::{
    CheckVerdict, ChecksWhen, HomeAskKind, HomeDay, HomeNext, HomeState, HomeView, PartCheck,
    ScoreSquare, ServerEvent, SkillProgress, TimelineAct, TimelineItem, TimelineKind,
};

use crate::error::ApiResult;
use crate::state::Shared;

/// How far back the timeline goes.
const DAYS: i64 = 14;
/// The most lines on the timeline.
const MOST_LINES: usize = 40;
/// How long what checks found shows as the next thing to do: a day.
const BACK_MS: i64 = 24 * 60 * 60 * 1000;

/// The day the person said "Not now" to putting kelve's hook back: it's
/// asked again the next day.
static HOOK_LATER: Mutex<Option<NaiveDate>> = Mutex::new(None);

/// The person said "Not now" to putting kelve's hook back.
pub fn hook_later(app: &Shared) {
    if let Ok(mut later) = HOOK_LATER.lock() {
        *later = Some(app.config.today());
    }
    app.publish(ServerEvent::Debriefs);
}

/// The most top lines kept as opened: the oldest go first.
const MOST_PUT_OFF: usize = 40;

/// The person opened home's top line: the one after it shows, until
/// something new comes. The hook's is asked about again tomorrow.
pub async fn put_off(app: &Shared, id: &str) -> ApiResult<()> {
    if id == "hook" {
        hook_later(app);
        return Ok(());
    }
    app.update_settings(|s| {
        if !s.put_off.iter().any(|p| p == id) {
            s.put_off.push(id.to_string());
            let over = s.put_off.len().saturating_sub(MOST_PUT_OFF);
            s.put_off.drain(..over);
        }
        Ok(())
    })
    .await?;
    app.publish(ServerEvent::Debriefs);
    Ok(())
}

fn hook_put_off(app: &Shared) -> bool {
    HOOK_LATER
        .lock()
        .ok()
        .and_then(|l| *l)
        .is_some_and(|day| day >= app.config.today())
}

/// Whether kelve's hook is gone from the settings of the agent the person
/// uses, after it had worked.
fn hook_gone(app: &Shared, heard: bool) -> Option<&'static str> {
    use kelve_core::hook::Agent;
    use kelve_core::views::AgentKind;
    let agent = match app.settings().agent {
        AgentKind::ClaudeCode => Agent::Claude,
        AgentKind::Codex => Agent::Codex,
        AgentKind::Cursor => Agent::Cursor,
        AgentKind::Gemini => Agent::Gemini,
        AgentKind::Other => return None,
    };
    let there = crate::hooks::installed(agent, &app.config.agents_home, &app.config.claude_dir);
    (heard && !there).then(|| agent.shown())
}

fn at(ms: i64) -> Timestamp {
    Timestamp(kelve_store::at(ms))
}

/// A skill's name as people read it.
fn titled(name: &str) -> String {
    WorkKind::of(name)
        .map(|w| w.label().to_string())
        .unwrap_or_else(|| {
            let words = name.replace(['-', '_'], " ");
            let mut c = words.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default()
        })
}

/// What a part's latest check found, in the six verdicts: as it decided,
/// or, for a check from before they were, as its state reads.
fn verdict_of(r: &kelve_store::home::PartResult) -> CheckVerdict {
    r.verdict
        .as_deref()
        .and_then(CheckVerdict::of)
        .unwrap_or(match r.state.as_str() {
            "works" => CheckVerdict::Changes,
            "no_difference" => CheckVerdict::AlreadyDoes,
            "unchecked" => CheckVerdict::NotEnough,
            _ => CheckVerdict::NotTakenUp,
        })
}

/// A verdict as a line says it, after a comma: "changes what your agent
/// does".
fn verdict_said(v: CheckVerdict) -> String {
    lower_first(v.words())
}

/// A sentence, lower case to start, to follow a colon or a comma.
fn lower_first(said: &str) -> String {
    let mut c = said.trim().chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

/// A part's heading as a line names it: lower case to start, unless it
/// starts with a name.
fn heading_said(heading: &str) -> String {
    let mut c = heading.chars();
    match (c.next(), heading.chars().nth(1)) {
        (Some(f), Some(n)) if f.is_uppercase() && n.is_lowercase() => {
            f.to_lowercase().chain(c).collect()
        }
        _ => heading.to_string(),
    }
}

/// Where a skill's page is: its name for the person's own, its id for a
/// project's.
fn address(skill: i64, name: &str, root: &str) -> String {
    if root.is_empty() {
        name.to_string()
    } else {
        skill.to_string()
    }
}

/// A verified score's gain, as a percentage: "+18%".
fn gain_said(gain: f64) -> String {
    let n = gain.round();
    if n >= 0.0 {
        format!("+{n:.0}%")
    } else {
        format!("{n:.0}%")
    }
}

/// How far a skill is to a verified score, in a line.
pub fn progress_said(holds: u32, score: Option<&str>) -> String {
    let of = kelve_core::first_skill::ENOUGH_WORKING;
    if let Some(s) = score {
        return format!("Verified: {s}.");
    }
    match holds {
        0 => format!("None hold yet. {of} for a verified score."),
        n if n >= of => format!("{n} parts hold. Ready for a verified score."),
        n => {
            let more = of - n;
            format!(
                "{n} {} {}. {more} more for a verified score.",
                if n == 1 { "part" } else { "parts" },
                if n == 1 { "holds" } else { "hold" },
            )
        }
    }
}

/// How many of a skill's parts hold: changed what the agent does on past
/// tasks, or followed in real work.
async fn holds_of(conn: &mut kelve_store::Conn, skill: i64) -> ApiResult<u32> {
    let being_done = crate::skill_checks::being_done(conn, skill).await?;
    let held = crate::your_agent::held_of(conn, skill).await?;
    Ok(kelve_store::skills::parts(conn, skill, false)
        .await?
        .iter()
        .filter(|p| {
            matches!(
                crate::your_agent::check_of(
                    &p.state,
                    being_done.contains(&p.id),
                    held.get(&p.id).map_or(0, |h| h.0),
                ),
                PartCheck::Works | PartCheck::Held
            )
        })
        .count() as u32)
}

/// Each skill with a verified benchmark, with its progress to a score, the
/// one to show on home first: the closest to a score, then the one worked
/// on last. The person's other skills, by title, the latest first.
async fn tracks(app: &Shared) -> ApiResult<(Option<SkillProgress>, Vec<String>)> {
    let mut conn = app.db.acquire().await?;
    let skills = kelve_store::home::skills_worked(&mut conn).await?;
    let scored = kelve_store::hosted::scored_since(&mut conn, 0, 50).await?;
    let mut best: Option<(u32, usize, SkillProgress)> = None;
    let mut titles: Vec<(usize, String)> = Vec::new();
    for (i, s) in skills.iter().enumerate() {
        let title = titled(&s.name);
        let kind = (s.kind == "like")
            .then(|| WorkKind::of(&s.work))
            .flatten()
            .filter(|k| kelve_core::first_skill::has_tasks(*k));
        let Some(kind) = kind else {
            // What holds everywhere isn't a skill to name beside the others.
            if s.work != "everywhere" {
                titles.push((i, title));
            }
            continue;
        };
        let holds = holds_of(&mut conn, s.id).await?;
        let score = scored
            .iter()
            .filter(|r| r.kind == kind.name())
            .find_map(|r| {
                serde_json::from_str::<kelve_core::hosted::ScoreView>(r.score_view.as_deref()?).ok()
            })
            .filter(|v| v.verified)
            .map(|v| gain_said(v.gain));
        let of = kelve_core::first_skill::ENOUGH_WORKING;
        let p = SkillProgress {
            name: address(s.id, &s.name, &s.root),
            title: kind.label().to_string(),
            holds: holds.min(of),
            of,
            said: progress_said(holds, score.as_deref()),
            score,
        };
        // Closest to a score: a scored one is past it, so counts as there.
        let near = if p.score.is_some() { of } else { holds.min(of) };
        let better = best
            .as_ref()
            .is_none_or(|(n, at, _)| near > *n || (near == *n && i < *at));
        if better {
            if let Some((_, at, was)) = best.take() {
                titles.push((at, was.title));
            }
            best = Some((near, i, p));
        } else {
            titles.push((i, p.title));
        }
    }
    // The first skill, before it has a part: its track from the start.
    let first = app
        .settings()
        .first_skill
        .as_deref()
        .and_then(WorkKind::of)
        .filter(|k| kelve_core::first_skill::has_tasks(*k));
    if best.is_none()
        && let Some(k) = first.filter(|k| !titles.iter().any(|(_, t)| t == k.label()))
    {
        let of = kelve_core::first_skill::ENOUGH_WORKING;
        best = Some((
            0,
            usize::MAX,
            SkillProgress {
                name: k.name().to_string(),
                title: k.label().to_string(),
                holds: 0,
                of,
                score: None,
                said: progress_said(0, None),
            },
        ));
    }
    titles.sort_by_key(|(i, _)| *i);
    let mut also: Vec<String> = Vec::new();
    for (_, t) in titles {
        if !also.contains(&t) {
            also.push(t);
        }
    }
    let track = best.map(|(_, _, p)| p);
    if let Some(t) = &track {
        also.retain(|a| *a != t.title);
    }
    Ok((track, also))
}

/// Home, as it is now.
pub async fn view(app: &Shared) -> ApiResult<HomeView> {
    let now = Utc::now().timestamp_millis();
    let since = now - DAYS * 24 * 60 * 60 * 1000;
    let first_run = crate::first_run::view(app).await?;
    let (track, also) = tracks(app).await?;
    let mut conn = app.db.acquire().await?;
    // Working: from what its hook saw, session by session (`working`).
    let working = crate::working::now(&mut conn).await?.working;

    let debriefs = kelve_store::home::debriefs_since(&mut conn, since, 60).await?;
    let skills = kelve_store::home::skill_events(&mut conn, since, 30).await?;
    let results = kelve_store::home::part_results(&mut conn, since, 30).await?;
    let scored = kelve_store::hosted::scored_since(&mut conn, since, 10).await?;
    // Checks wait for the person's yes only when they asked for that, and
    // while this week's runs last.
    let unchecked = if app.settings().checks == ChecksWhen::Ask
        && crate::skill_checks::runs_left(app).await? >= 2
    {
        kelve_store::home::unchecked(&mut conn).await?
    } else {
        Vec::new()
    };
    let heard = kelve_store::home::hook_heard(&mut conn).await?;
    let ever = !debriefs.is_empty()
        || !skills.is_empty()
        || !kelve_store::debriefs::latest(&mut conn, 1)
            .await?
            .is_empty()
        || !kelve_store::home::small(&mut conn, 0, 1).await?.is_empty();
    let settings = app.settings();
    let met = settings.hints.iter().any(|h| h == "met");

    // The top line: the first of these that's there, and that the person
    // hasn't opened.
    let mut nexts: Vec<HomeNext> = Vec::new();
    let make = |id: String, kind, title: String, sub: String, go: &str, to: &str| HomeNext {
        id,
        kind,
        title,
        sub,
        go: (!go.is_empty()).then(|| go.to_string()),
        to: (!to.is_empty()).then(|| to.to_string()),
        squares: Vec::new(),
    };
    // Something needs fixing.
    let hook = hook_gone(app, heard).filter(|_| !hook_put_off(app));
    if let Some(agent) = hook {
        nexts.push(make(
            "hook".into(),
            HomeAskKind::Hook,
            format!("kelve’s hook is gone from {agent}’s settings"),
            "Without it, your agent doesn’t hand its work over, so there’s nothing to ask about."
                .into(),
            "Open Settings",
            "settings/agent",
        ));
    }
    let failed: Vec<_> = debriefs.iter().filter(|d| d.state == "failed").collect();
    for d in &failed {
        nexts.push(make(
            format!("again:{}", d.id),
            HomeAskKind::Stalled,
            format!(
                "Your agent stopped before it asked about {}",
                title_of(&d.title, &mut conn, d.handover).await?
            ),
            "Its question can be asked for again where it was.".into(),
            "Open it",
            &format!("debrief/{}", d.id),
        ));
    }
    // Someone new: their first question, or why there isn't one yet.
    if let Some(f) = first_run.as_ref().filter(|f| !f.answered) {
        if let Some(id) = f.debrief {
            let skill = f.skill.as_deref().unwrap_or("your agent’s first skill");
            nexts.push(make(
                format!("first:{id}"),
                HomeAskKind::FirstRun,
                "Your first question".into(),
                match &f.work {
                    // The work as the question's page says it, its first
                    // sentence: "Your latest commit, walk folders, an hour ago."
                    Some(w) => {
                        let tail = w.tail.split_inclusive(". ").next().unwrap_or(&w.tail);
                        format!(
                            "{} {}{} It goes into {skill}.",
                            w.lead,
                            w.title,
                            tail.trim_end()
                        )
                    }
                    None => format!("It goes into {skill}."),
                },
                "Open it",
                "first-run",
            ));
        } else if let Some(n) = &f.none {
            nexts.push(make(
                "first:none".into(),
                HomeAskKind::FirstRun,
                n.title.clone(),
                n.lines.get(1).cloned().unwrap_or_default(),
                "",
                "",
            ));
        }
    }
    // What checks found, the latest first, each for a day, its title the
    // verdict's own words. Not enough yet is a finding, said quietly: after
    // everything else.
    let mut quiet: Vec<HomeNext> = Vec::new();
    for r in results.iter().filter(|r| r.at >= now - BACK_MS) {
        let skill = titled(&r.name);
        let to = format!(
            "skills/{}?part={}",
            address(r.skill, &r.name, &r.root),
            r.part
        );
        let squares = (0..r.of)
            .map(|i| {
                if i < r.better {
                    ScoreSquare::Better
                } else {
                    ScoreSquare::Same
                }
            })
            .collect();
        let id = format!("result:{}:{}", r.part, r.at);
        let verdict = verdict_of(r);
        let title = verdict.words().to_string();
        let part = format!("Your “{}” part", r.heading);
        // What showed it, as the check said it.
        let found = |otherwise: &str| match r.line.as_deref().map(str::trim) {
            Some(l) if !l.is_empty() => format!("{part}: {}", lower_first(l)),
            _ => format!("{part} {otherwise}"),
        };
        let question = "Open the part and its question";
        let mut next = match verdict {
            CheckVerdict::Changes => {
                // The first part to hold: then the agent is met.
                let first = !met;
                make(
                    id,
                    HomeAskKind::Held,
                    title,
                    if r.of > 0 {
                        format!(
                            "{part}: better in {} of {} past {}, redone with it and without.",
                            r.better,
                            r.of,
                            if r.of == 1 { "task" } else { "tasks" },
                        )
                    } else {
                        format!("{part}: your agent does it your way now.")
                    },
                    if first { "Meet your agent" } else { "" },
                    if first { "welcome" } else { "" },
                )
            }
            CheckVerdict::AlreadyDoes => make(
                id,
                HomeAskKind::Flat,
                title,
                format!(
                    "{part} changed nothing: your agent did it anyway, with the part and without."
                ),
                question,
                &to,
            ),
            CheckVerdict::NoClearChange => make(
                id,
                HomeAskKind::Flat,
                title,
                found("made no clear difference, with it and without."),
                question,
                &to,
            ),
            CheckVerdict::NotTakenUp => make(
                id,
                HomeAskKind::Flat,
                title,
                format!(
                    "Your agent still didn’t do what your “{}” part says, with it. Other words may do it.",
                    r.heading
                ),
                question,
                &to,
            ),
            CheckVerdict::Worse => make(
                id,
                HomeAskKind::Flat,
                title,
                found("made your agent’s work worse."),
                "",
                "",
            ),
            CheckVerdict::NotEnough => make(
                id,
                HomeAskKind::Flat,
                title,
                found("touches too little of your past work so far. It’s tried again as you work."),
                "",
                "",
            ),
        };
        if next.go.is_none() {
            next.go = Some(format!("Open the part in {skill}"));
            next.to = Some(to);
        }
        if verdict == CheckVerdict::NotEnough {
            quiet.push(next);
            continue;
        }
        next.squares = squares;
        nexts.push(next);
    }
    // A verified score, for a day.
    if let Some((r, v)) = scored.iter().find_map(|r| {
        let v =
            serde_json::from_str::<kelve_core::hosted::ScoreView>(r.score_view.as_deref()?).ok()?;
        (r.at >= now - BACK_MS).then_some((r, v))
    }) {
        let skill = WorkKind::of(&r.kind).map_or_else(|| r.kind_name.clone(), |k| k.label().into());
        nexts.push(make(
            format!("score:{}", r.id),
            HomeAskKind::Score,
            if v.verified {
                format!(
                    "Your agent’s verified score: {} on {skill} tasks",
                    gain_said(v.gain)
                )
            } else {
                format!("Your agent’s {skill} score: no clear difference yet")
            },
            format!("Against the same model without your {skill} skill."),
            "Open it in Your agent",
            "agent",
        ));
    }
    // Enough parts hold for a verified score.
    if let Some(t) = track
        .as_ref()
        .filter(|t| t.score.is_none() && t.holds >= t.of)
    {
        nexts.push(make(
            format!("ready:{}:{}", t.name, t.holds),
            HomeAskKind::Ready,
            format!("{} {} parts hold", t.holds, t.title),
            "Your agent can get a verified score.".into(),
            "Open the score in Your agent",
            "agent",
        ));
    }
    // What they taught that goes against a part: theirs to choose, there.
    for (name, id) in kelve_store::candidates::against_waiting(&mut conn).await? {
        nexts.push(make(
            format!("against:{id}"),
            HomeAskKind::Check,
            format!(
                "Something you taught goes against your {} skill",
                titled(&name)
            ),
            "Choose which it keeps, on its page.".into(),
            &format!("Open {}", titled(&name)),
            &format!("skills/{name}"),
        ));
    }
    // New parts, when checks wait for the person's yes.
    if let Some((skill, n)) = unchecked.first() {
        nexts.push(make(
            format!("check:{skill}:{n}"),
            HomeAskKind::Check,
            format!(
                "{n} new {} {} to check",
                titled(skill),
                if *n == 1 { "part" } else { "parts" }
            ),
            format!(
                "Your agent redoes past tasks where {} applies, with it and without, once you say yes.",
                if *n == 1 { "it" } else { "each part" }
            ),
            &format!("Open {}", titled(skill)),
            &format!("skills/{skill}"),
        ));
    }
    // A skill with questions to teach from: go deeper, the best first.
    drop(conn);
    let (teach, _) = crate::teach::home(app).await?;
    let mut conn = app.db.acquire().await?;
    if let Some(t) = teach.first() {
        nexts.push(make(
            format!("teach:{}:{}", t.skill.name, t.first),
            HomeAskKind::Teach,
            format!("Teach {}", t.skill.title),
            "Questions from your work, best first.".into(),
            &format!("Open {}’s questions", t.skill.title),
            &format!("teach/{}", t.skill.name),
        ));
    }

    nexts.extend(quiet);
    let next = nexts
        .into_iter()
        .find(|n| !settings.put_off.contains(&n.id));
    let state = if !ever && !working {
        HomeState::Empty
    } else if hook.is_some() || !failed.is_empty() {
        HomeState::Attention
    } else if working {
        HomeState::Working
    } else {
        HomeState::Normal
    };
    let moving = match state {
        HomeState::Empty => Move::Wave,
        HomeState::Working => Move::Work,
        _ if next.as_ref().is_some_and(|n| n.kind == HomeAskKind::Held) => Move::Happy,
        _ => Move::Idle,
    };

    // What happened, a day at a time.
    let mut items: Vec<TimelineItem> = Vec::new();
    let line = |id: String, kind, title: String, at_ms: i64, to: String| TimelineItem {
        id,
        kind,
        title,
        at: at(at_ms),
        act: Some(TimelineAct::Open),
        to: Some(to),
        squares: Vec::new(),
        note: None,
        edit: None,
    };
    // Work handed over, each piece once.
    for d in debriefs.iter().filter(|d| d.state != "failed") {
        items.push(line(
            format!("handed:{}", d.id),
            TimelineKind::Pile,
            format!(
                "Handed over: {}",
                title_of(&d.title, &mut conn, d.handover).await?
            ),
            d.made_at,
            format!("debrief/{}", d.id),
        ));
    }
    for e in skills.iter().filter(|e| e.kind != "checked") {
        let skill = titled(&e.skill);
        let title = match e.kind.as_str() {
            "made" => format!("Started your {skill} skill"),
            _ => format!("Added to {skill}: {}", heading_said(&e.heading)),
        };
        items.push(line(
            format!("{}:{}", e.kind, e.id),
            TimelineKind::Skill,
            title,
            e.at,
            format!("skills/{}", e.skill),
        ));
    }
    // What checks found, with a square for each past task redone.
    for r in &results {
        let mut item = line(
            format!("checked:{}:{}", r.part, r.at),
            TimelineKind::Check,
            format!(
                "Checked in {}: {}, {}",
                titled(&r.name),
                heading_said(&r.heading),
                verdict_said(verdict_of(r))
            ),
            r.at,
            format!(
                "skills/{}?part={}",
                address(r.skill, &r.name, &r.root),
                r.part
            ),
        );
        item.squares = (0..r.of)
            .map(|i| {
                if i < r.better {
                    ScoreSquare::Better
                } else {
                    ScoreSquare::Same
                }
            })
            .collect();
        items.push(item);
    }
    for (key, name, whole, when) in crate::your_agent::drawn_since(app, since) {
        let mut item = line(
            format!("part:{key}"),
            TimelineKind::Part,
            if whole {
                format!("Drew a new character: {name}")
            } else {
                format!("Drew a new part: {name}")
            },
            when,
            "agent/look".into(),
        );
        item.act = Some(TimelineAct::TryItOn);
        items.push(item);
    }
    for r in &scored {
        let v = r
            .score_view
            .as_deref()
            .and_then(|s| serde_json::from_str::<kelve_core::hosted::ScoreView>(s).ok());
        let skill = WorkKind::of(&r.kind).map_or_else(|| r.kind_name.clone(), |k| k.label().into());
        items.push(line(
            format!("score:{}", r.id),
            TimelineKind::Score,
            match v.filter(|v| v.verified) {
                Some(v) => format!(
                    "Verified score for {skill}: {} over the same model without your skill",
                    gain_said(v.gain)
                ),
                None => format!(
                    "A verified run on {skill} tasks, on {}: no clear difference",
                    r.model_name
                ),
            },
            r.at,
            "agent".into(),
        ));
    }
    items.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.id.cmp(&a.id)));
    items.truncate(MOST_LINES);
    let days = by_day(app, items);

    let name = crate::your_agent::shown_name(app);
    Ok(HomeView {
        state,
        name,
        moving,
        next,
        track,
        also,
        days,
        first_run: first_run.filter(|f| !f.answered),
        latest_result: crate::results::latest(app).await?,
    })
}

/// What checks of the person's skills found since kelve's hook last told
/// their agent, for it to tell them in a line before it starts: once, as
/// they send it a message.
pub async fn checks_for_agent(app: &Shared) -> ApiResult<String> {
    let now = Utc::now().timestamp_millis();
    let told = app.settings().checks_told;
    let found = {
        let mut conn = app.db.acquire().await?;
        kelve_store::home::checked_since(&mut conn, told.max(now - BACK_MS)).await?
    };
    if found.is_empty() {
        return Ok(String::new());
    }
    app.update_settings(|s| {
        s.checks_told = now;
        Ok(())
    })
    .await?;
    let lines: Vec<String> = found
        .iter()
        .map(|c| {
            let skill = titled(&c.name);
            let of = c.works + c.not;
            let tail = match (c.not, c.first_not.as_deref()) {
                (0, _) => ".".to_string(),
                (1, Some(h)) => format!(
                    ", and “{h}” changed nothing: they can rewrite it or let it go in kelve."
                ),
                (n, _) => format!(
                    ", and {n} changed nothing: they can rewrite them or let them go in kelve."
                ),
            };
            format!(
                "kelve checked {of} of the person's {skill} {} on their past work: {} {} what you do{tail}",
                if of == 1 { "part" } else { "parts" },
                c.works,
                if c.works == 1 { "changes" } else { "change" },
            )
        })
        .collect();
    Ok(format!(
        "{}\nTell them this in a line before you start on what they asked.",
        lines.join("\n")
    ))
}

/// A debrief's title, or, before it's written, what was handed over.
async fn title_of(
    title: &str,
    conn: &mut kelve_store::Conn,
    handover: Option<i64>,
) -> ApiResult<String> {
    if !title.trim().is_empty() {
        return Ok(title.to_string());
    }
    let handed = match handover {
        Some(h) => kelve_store::handovers::get(conn, h).await?,
        None => None,
    };
    Ok(handed
        .map(|h| h.title)
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "your work".into()))
}

/// Lines by the day they happened, in the person's time: "Today",
/// "Yesterday", then the date.
fn by_day(app: &Shared, items: Vec<TimelineItem>) -> Vec<HomeDay> {
    let today = app.config.today();
    let mut days: Vec<HomeDay> = Vec::new();
    let mut last: Option<NaiveDate> = None;
    for item in items {
        let day = app.config.day_of(DateTime::<Utc>::from(item.at));
        if last != Some(day) {
            last = Some(day);
            days.push(HomeDay {
                label: day_label(day, today),
                items: Vec::new(),
            });
        }
        if let Some(d) = days.last_mut() {
            d.items.push(item);
        }
    }
    days
}

fn day_label(day: NaiveDate, today: NaiveDate) -> String {
    if day == today {
        "Today".into()
    } else if day == today - Duration::days(1) {
        "Yesterday".into()
    } else {
        day.format("%A %-d %B").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_says_how_far_it_is_to_a_verified_score() {
        assert_eq!(
            progress_said(0, None),
            "None hold yet. 3 for a verified score."
        );
        assert_eq!(
            progress_said(1, None),
            "1 part holds. 2 more for a verified score."
        );
        assert_eq!(
            progress_said(2, None),
            "2 parts hold. 1 more for a verified score."
        );
        assert_eq!(
            progress_said(4, None),
            "4 parts hold. Ready for a verified score."
        );
        assert_eq!(progress_said(3, Some("+18%")), "Verified: +18%.");
        assert_eq!(gain_said(17.6), "+18%");
        assert_eq!(gain_said(-2.2), "-2%");
    }

    #[test]
    fn days_read_as_people_say_them() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 5).unwrap_or_default();
        assert_eq!(day_label(today, today), "Today");
        assert_eq!(day_label(today - Duration::days(1), today), "Yesterday");
        assert_eq!(
            day_label(today - Duration::days(3), today),
            "Monday 2 November"
        );
        assert_eq!(titled("rust"), "Rust");
        assert_eq!(
            heading_said("Walk folders with walkdir"),
            "walk folders with walkdir"
        );
        assert_eq!(
            heading_said("SQL goes in migrations"),
            "SQL goes in migrations"
        );
        assert_eq!(titled("retrying-network-calls"), "Retrying network calls");
    }
}
