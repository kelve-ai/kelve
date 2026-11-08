//! Home (docs/skills.md): the person's agent and how far it's come, the one
//! thing to do next, if anything, and what happened lately, a day at a time.
//! Read from what kelve keeps: debriefs and handovers, research and
//! explanations asked for, and what happened in the person's skills.

use std::sync::Mutex;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use kelve_core::Timestamp;
use kelve_core::character::Move;
use kelve_core::skills::work::WorkKind;
use kelve_core::views::{
    ChecksWhen, HomeAskKind, HomeDay, HomeNext, HomeState, HomeView, ServerEvent, TimelineAct,
    TimelineItem, TimelineKind,
};

use crate::error::ApiResult;
use crate::state::Shared;

/// How far back the timeline goes.
const DAYS: i64 = 14;
/// The most lines on the timeline.
const MOST_LINES: usize = 40;
/// How long what checks found shows as the next thing to do: a day.
const BACK_MS: i64 = 24 * 60 * 60 * 1000;
/// The hint that says the person has seen the example.
const SEEN_EXAMPLE: &str = "example";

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

/// The most things kept as put off: the oldest go first.
const MOST_PUT_OFF: usize = 40;
/// The ask to pick what the agent gets better at first, by its id.
const PICK_FIRST: &str = "pick-first";
/// How long "Not now" to that ask holds: a week, not until the next handover.
const WEEK_MS: i64 = 7 * 24 * 60 * 60 * 1000;

/// The person put off the next thing to do on home: the one after it is
/// next, until something new comes. Picking what the agent gets better at
/// first is asked again in a week.
pub async fn put_off(app: &Shared, id: &str) -> ApiResult<()> {
    if id == "hook" {
        hook_later(app);
        return Ok(());
    }
    if id == PICK_FIRST {
        let until = Utc::now().timestamp_millis() + WEEK_MS;
        app.update_settings(|s| {
            s.first_later = until;
            Ok(())
        })
        .await?;
        app.publish(ServerEvent::Debriefs);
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

/// Whether the next thing to do is kelve waiting on the person: a debrief to
/// go through, a check or a run to confirm, a question put to them. Not
/// telling their agent to do kelve's jobs, and not the example.
fn waits_on_you(next: &HomeNext) -> bool {
    next.id != "example"
        && matches!(
            next.kind,
            HomeAskKind::Debrief | HomeAskKind::Check | HomeAskKind::Fits | HomeAskKind::First
        )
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

/// Home, as it is now.
pub async fn view(app: &Shared) -> ApiResult<HomeView> {
    let now = Utc::now().timestamp_millis();
    let since = now - DAYS * 24 * 60 * 60 * 1000;
    // Before kelve holds a connection of its own: this takes one too.
    let first = crate::your_agent::first_skill(app).await?;
    let mut conn = app.db.acquire().await?;
    // Working: from what its hook saw, session by session (`working`).
    let at_work = crate::working::now(&mut conn).await?;
    let working = at_work.working;
    let working_since = at_work.since.map(at);

    let debriefs = kelve_store::home::debriefs_since(&mut conn, since, 60).await?;
    let small = kelve_store::home::small(&mut conn, since, 30).await?;
    let skills = kelve_store::home::skill_events(&mut conn, since, 30).await?;
    let scored = kelve_store::hosted::scored_since(&mut conn, since, 10).await?;
    let research = kelve_store::home::research_waiting(&mut conn).await?;
    let explaining = kelve_store::home::explanations_waiting(&mut conn).await?;
    // Checks are offered only when the person agrees to each, and while
    // this week's runs last.
    let unchecked = if app.settings().checks == ChecksWhen::Ask
        && crate::skill_checks::runs_left(app).await? >= 2
    {
        kelve_store::home::unchecked(&mut conn).await?
    } else {
        Vec::new()
    };
    let fits_ready = kelve_store::checking::pairs_ready(&mut conn).await?;
    let heard = kelve_store::home::hook_heard(&mut conn).await?;
    let ever = !debriefs.is_empty()
        || !small.is_empty()
        || !skills.is_empty()
        || !kelve_store::debriefs::latest(&mut conn, 1)
            .await?
            .is_empty()
        || !kelve_store::home::small(&mut conn, 0, 1).await?.is_empty();

    // The one thing to do next: the first of these that's there, and that
    // the person hasn't put off.
    let mut nexts: Vec<HomeNext> = Vec::new();
    let make =
        |id: String, kind, title: String, sub: String, to: Option<String>, alt: &str| HomeNext {
            id,
            kind,
            title,
            sub,
            to,
            alt: alt.to_string(),
        };
    // Something needs fixing.
    let hook = hook_gone(app, heard).filter(|_| !hook_put_off(app));
    if let Some(agent) = hook {
        nexts.push(make(
            "hook".into(),
            HomeAskKind::Hook,
            "Put kelve’s hook back".into(),
            format!("It’s gone from {agent}’s settings, so I can’t send you debriefs."),
            None,
            "Not now",
        ));
    }
    let failed: Vec<_> = debriefs.iter().filter(|d| d.state == "failed").collect();
    for d in &failed {
        nexts.push(make(
            format!("again:{}", d.id),
            HomeAskKind::Stalled,
            format!(
                "Ask me again to write up {}",
                title_of(&d.title, &mut conn, d.handover).await?
            ),
            "I stopped before I finished its debrief.".into(),
            None,
            "Not now",
        ));
    }
    // The day's debrief: once a day, its choices from every piece of work
    // waiting, the best first. On the first day, and with one piece of work
    // waiting, that piece's own debrief, as below.
    drop(conn);
    let sitting = crate::sitting::summary(app).await?;
    let mut conn = app.db.acquire().await?;
    let first_day = !kelve_store::sitting::any_sent(&mut conn).await?;
    let once_a_day = !first_day && sitting.works.len() >= 2;
    if once_a_day {
        let n = sitting.left;
        let pieces = sitting.works.len();
        let minutes = kelve_core::sitting::minutes(n);
        nexts.push(make(
            format!("today:{}", app.config.today()),
            HomeAskKind::Debrief,
            "Debrief today’s work".into(),
            format!(
                "{} I made in {pieces} pieces of work{}. About {}.",
                if n == 1 {
                    "1 choice".to_string()
                } else {
                    format!("{n} choices")
                },
                if n == 1 { "" } else { ", the best first" },
                if minutes == 1 {
                    "a minute".to_string()
                } else {
                    format!("{minutes} minutes")
                }
            ),
            Some(format!("debrief/{}", crate::sitting::TODAY)),
            "Not today",
        ));
    }
    // A debrief to go through.
    for d in debriefs.iter().filter(|d| d.state == "ready") {
        let ready = kelve_store::home::research_ready(&mut conn, d.id).await?;
        // Its choices are the day's: in its sitting, ended today, or faded.
        if !ready && !first_day && (once_a_day || sitting.ended || !sitting.works.contains(&d.id)) {
            continue;
        }
        let left = crate::debriefs::left(app, d.id).await?;
        let (title, sub) = if ready {
            (
                format!("Read what I found for {}", d.title),
                "You asked me to look into something in its debrief.".to_string(),
            )
        } else if left == 0 {
            (
                format!("Read the debrief of {}", d.title),
                "What I did, and nothing to teach me this time.".to_string(),
            )
        } else {
            let minutes = (left * 3).div_ceil(4).max(1);
            (
                format!("Debrief {}", d.title),
                format!(
                    "{} you could teach me from. About {}.",
                    if left == 1 {
                        "1 choice".to_string()
                    } else {
                        format!("{left} choices")
                    },
                    if minutes == 1 {
                        "a minute".to_string()
                    } else {
                        format!("{minutes} minutes")
                    }
                ),
            )
        };
        nexts.push(make(
            format!("debrief:{}", d.id),
            HomeAskKind::Debrief,
            title,
            sub,
            Some(format!("debrief/{}", d.id)),
            "Not this one",
        ));
    }
    // What checks found lately, when some of it changed nothing.
    for c in kelve_store::home::checked_since(&mut conn, now - BACK_MS)
        .await?
        .into_iter()
        .filter(|c| c.not > 0)
    {
        let skill = titled(&c.name);
        let of = c.works + c.not;
        let sub = if c.works == 0 && of == 1 {
            format!(
                "The {skill} part I checked changed nothing on your past tasks. A part with an example of what to do usually holds."
            )
        } else if c.works == 0 {
            format!(
                "None of the {of} {skill} parts I checked changed what I do on your past tasks. A part with an example of what to do usually holds."
            )
        } else {
            format!(
                "{} of the {of} {skill} parts I checked {} what I do. {}",
                c.works,
                if c.works == 1 { "changes" } else { "change" },
                match (c.not, c.first_not.as_deref()) {
                    (1, Some(h)) => format!("“{h}” changed nothing: rewrite it, or let it go."),
                    (1, None) => "One changed nothing: rewrite it, or let it go.".to_string(),
                    (n, _) => format!("{n} changed nothing: rewrite them, or let them go."),
                }
            )
        };
        let address = if c.root.is_empty() {
            c.name.clone()
        } else {
            c.skill.to_string()
        };
        nexts.push(make(
            format!("back:{}:{}", c.skill, c.latest),
            HomeAskKind::Check,
            if c.works == 0 {
                format!("Look again at your {skill} parts")
            } else {
                "See what works".to_string()
            },
            sub,
            Some(format!("skills/{address}")),
            "Later",
        ));
    }
    // Two versions of past work to pick between.
    if fits_ready > 0 {
        nexts.push(make(
            format!("fits:{fits_ready}"),
            HomeAskKind::Fits,
            "Pick the one you’d keep".into(),
            if fits_ready == 1 {
                "I redid one of your past tasks twice, once with your skills. You don’t know which is which.".into()
            } else {
                format!("I redid {fits_ready} of your past tasks twice, once with your skills. You don’t know which is which.")
            },
            Some("agent/fits".into()),
            "Later",
        ));
    }
    // What they taught that goes against a part: theirs to choose.
    for (name, id) in kelve_store::candidates::against_waiting(&mut conn).await? {
        nexts.push(make(
            format!("against:{id}"),
            HomeAskKind::Check,
            format!("Choose what your {} skill keeps", titled(&name)),
            "Something you taught goes against a part of it.".into(),
            Some(format!("skills/{name}")),
            "Later",
        ));
    }
    // New parts, when checks wait for the person's yes.
    if let Some((skill, n)) = unchecked.first() {
        let runs = n * 2 * crate::skill_checks::TASKS;
        nexts.push(make(
            format!("check:{skill}:{n}"),
            HomeAskKind::Check,
            format!(
                "Check {n} new {} {}",
                titled(skill),
                if *n == 1 { "part" } else { "parts" }
            ),
            format!(
                "I redo {} of your past tasks, with and without {}: about {runs} runs, when I’m next free. Your own work isn’t touched.",
                crate::skill_checks::TASKS,
                if *n == 1 { "it" } else { "each part" }
            ),
            Some(format!("skills/{skill}")),
            "Not now",
        ));
    }
    // What it's getting better at first: the next step there.
    match first.as_ref().and_then(kelve_core::first_skill::next) {
        Some(n) => {
            let f = first.as_ref();
            nexts.push(make(
                format!(
                    "first:{}:{}:{}",
                    n.to,
                    f.map_or(0, |f| f.picked),
                    f.map_or(0, |f| f.of)
                ),
                HomeAskKind::First,
                n.title,
                n.sub,
                Some(n.to),
                "Not yet",
            ));
        }
        None if first.is_none()
            && debriefs.iter().any(|d| d.state == "sent")
            && now >= app.settings().first_later =>
        {
            nexts.push(make(
                PICK_FIRST.into(),
                HomeAskKind::First,
                "Pick what I get better at first".into(),
                "You can test what you’ve taught me sooner if it’s one kind of work.".into(),
                Some("agent/first".into()),
                "Not now",
            ));
        }
        None => {}
    }

    // What waits for it, in its words.
    let mut waiting: Vec<String> = Vec::new();
    match research.len() {
        0 => {}
        1 => waiting.push("look into your question".into()),
        n => waiting.push(format!("look into your {n} questions")),
    }
    for e in explaining.iter().take(2) {
        waiting.push(format!("explain {}", e.title));
    }
    for d in debriefs
        .iter()
        .filter(|d| d.state == "waiting" || d.state == "writing")
        .take(1)
    {
        waiting.push(format!(
            "write up {}",
            title_of(&d.title, &mut conn, d.handover).await?
        ));
    }
    if !waiting.is_empty() && !working {
        let list = match waiting.as_slice() {
            [one] => one.clone(),
            [first, rest @ ..] => format!("{first}, and {}", rest.join(", ")),
            [] => String::new(),
        };
        nexts.push(make(
            format!("jobs:{}", waiting.len()),
            HomeAskKind::Jobs,
            "Tell me to do kelve’s jobs".into(),
            format!("Next time I work, I’ll {list}. To start now, tell me: Do kelve’s jobs."),
            None,
            "Later",
        ));
    }

    // While the first debrief is written, the example fills the wait.
    let seen_example = app.settings().hints.iter().any(|h| h == SEEN_EXAMPLE);
    let first_writing = matches!(debriefs.as_slice(), [d] if d.state == "writing")
        && kelve_store::debriefs::latest(&mut conn, 2).await?.len() == 1;
    if first_writing && !seen_example {
        nexts.push(make(
            "example".into(),
            HomeAskKind::Debrief,
            "While I write, try the example".into(),
            "A debrief I wrote of an example project, to see how it goes. Yours is here in about a minute.".into(),
            Some("debrief/example".into()),
            "Not now",
        ));
    }

    let name = crate::your_agent::shown_name(app);
    let new_here = !ever && !working && nexts.is_empty();
    // Before the first debrief: work the agent did before kelve, to debrief
    // now rather than at its next handover. What it was asked to offer, while
    // that waits for an answer; then the latest, from here.
    let mut earlier = Vec::new();
    let mut looked = false;
    if new_here {
        let found = crate::earlier::found(app, &mut conn).await?;
        looked = app.settings().first_folder.is_some();
        let asked = app
            .settings()
            .offered
            .clone()
            .filter(|o| now - o.at < crate::earlier::ASKED_MS)
            .filter(|o| found.iter().any(|f| f.key() == o.key));
        if let Some(o) = asked {
            nexts.push(make(
                format!("offer:{}", o.key),
                HomeAskKind::Earlier,
                "Say yes where you talk to me".into(),
                format!(
                    "I asked if I should debrief “{}”, the latest work in {}. Say yes there, or here.",
                    o.title, o.project
                ),
                None,
                "Not now",
            ));
        }
        if let Some(f) = found.first() {
            nexts.push(make(
                format!("earlier:{}", f.key()),
                HomeAskKind::Earlier,
                format!("Debrief the latest work in {}", f.project),
                format!(
                    "“{}”, {}. I write it up in about a minute, then you teach me from the choices in it.",
                    f.title,
                    crate::earlier::when_said(app, f.at)
                ),
                None,
                "Not now",
            ));
        }
        earlier = found.iter().map(crate::earlier::view).collect();
    }
    if new_here && !seen_example {
        nexts.push(make(
            "example".into(),
            HomeAskKind::Debrief,
            "Try the example".into(),
            if looked && earlier.is_empty() {
                "There’s no recent work of mine to look back on yet. Give me something to do, as you usually would, and you’ll debrief it here. Or see what that looks like first."
            } else {
                "Give me something to do, as you usually would, and I’ll show you what I did here. Or see what that looks like first."
            }
            .into(),
            Some("debrief/example".into()),
            "Not now",
        ));
    }
    let settings = app.settings();
    let next = nexts
        .into_iter()
        .find(|n| !settings.put_off.contains(&n.id));
    let state = if new_here {
        HomeState::Empty
    } else if hook.is_some() || !failed.is_empty() {
        HomeState::Attention
    } else if working {
        HomeState::Working
    } else {
        HomeState::Normal
    };
    let (status, moving) = match state {
        HomeState::Empty => ("New here", Move::Wave),
        HomeState::Attention => ("Needs you", Move::Idle),
        HomeState::Working => ("Working", Move::Work),
        HomeState::Normal if next.as_ref().is_some_and(waits_on_you) => {
            ("Waiting for you", Move::Idle)
        }
        HomeState::Normal => ("All set", Move::Idle),
    };
    let status = status.to_string();

    // What happened, a day at a time.
    let mut items: Vec<TimelineItem> = Vec::new();
    for d in &debriefs {
        let title = title_of(&d.title, &mut conn, d.handover).await?;
        let (kind, title, when) = match d.state.as_str() {
            "sent" => (TimelineKind::Done, title, d.sent_at.unwrap_or(d.updated_at)),
            "failed" => (
                TimelineKind::Failed,
                format!("Couldn’t write up {title}"),
                d.updated_at,
            ),
            "ready" => (TimelineKind::Debrief, title, d.updated_at),
            _ => (
                TimelineKind::Debrief,
                format!("Writing up {title}"),
                d.updated_at,
            ),
        };
        items.push(TimelineItem {
            id: format!("debrief:{}", d.id),
            kind,
            title,
            at: at(when),
            act: Some(TimelineAct::Open),
            to: Some(format!("debrief/{}", d.id)),
            squares: Vec::new(),
        });
    }
    for h in &small {
        items.push(TimelineItem {
            id: format!("handover:{}", h.id),
            kind: TimelineKind::Small,
            title: if h.title.trim().is_empty() {
                "A small change".into()
            } else {
                h.title.clone()
            },
            at: at(h.at),
            act: Some(TimelineAct::DebriefIt),
            to: None,
            squares: Vec::new(),
        });
    }
    for e in &skills {
        let skill = titled(&e.skill);
        let (kind, title) = match e.kind.as_str() {
            "made" => (TimelineKind::Skill, format!("Started a new skill: {skill}")),
            "added" => (
                TimelineKind::Skill,
                format!("Added to {skill}: {}", e.heading),
            ),
            _ => (
                TimelineKind::Check,
                // The part's state, in the one word every page uses for it.
                format!(
                    "Checked “{}”: {}",
                    e.heading,
                    match e.verdict.as_str() {
                        "works" => "Works",
                        "no_difference" => "Changed nothing",
                        _ => "Failed",
                    }
                ),
            ),
        };
        items.push(TimelineItem {
            id: format!("{}:{}", e.kind, e.id),
            kind,
            title,
            at: at(e.at),
            act: Some(TimelineAct::SeeIt),
            to: Some(format!("skills/{}", e.skill)),
            squares: Vec::new(),
        });
    }
    for (key, name, whole, when) in crate::your_agent::drawn_since(app, since) {
        items.push(TimelineItem {
            id: format!("part:{key}"),
            kind: TimelineKind::Part,
            title: if whole {
                format!("Drew a new character: {name}")
            } else {
                format!("Drew a new part: {name}")
            },
            at: at(when),
            act: Some(TimelineAct::TryItOn),
            to: Some("agent/look".into()),
            squares: Vec::new(),
        });
    }
    for h in kelve_store::home::held_events(&mut conn, since, 20).await? {
        items.push(TimelineItem {
            id: format!("held:{}", h.debrief),
            kind: TimelineKind::Held,
            title: format!(
                "Followed {} you taught it in {}",
                if h.held == 1 {
                    "1 thing".to_string()
                } else {
                    format!("{} things", h.held)
                },
                h.title
            ),
            at: at(h.at),
            act: Some(TimelineAct::SeeIt),
            to: Some(format!("debrief/{}", h.debrief)),
            squares: Vec::new(),
        });
    }
    for r in &scored {
        items.push(TimelineItem {
            id: format!("score:{}", r.id),
            kind: TimelineKind::Score,
            title: format!(
                "A verified run on {} tasks, on {}",
                r.kind_name, r.model_name
            ),
            at: at(r.at),
            act: Some(TimelineAct::SeeIt),
            to: Some(format!("agent/score/{}", r.id)),
            squares: Vec::new(),
        });
    }
    items.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.id.cmp(&a.id)));
    items.truncate(MOST_LINES);
    let days = by_day(app, items);

    let meter = first.as_ref().map(kelve_core::first_skill::meter);
    // The loop's reward, first: what the agent followed of what it was taught.
    let held = {
        let mut conn = app.db.acquire().await?;
        kelve_store::home::held_since(&mut conn, crate::your_agent::week_start(app)).await?
    };
    let held_line = (held > 0).then(|| {
        format!(
            "Followed {} you taught it this week.",
            if held == 1 {
                "1 thing".to_string()
            } else {
                format!("{held} things")
            }
        )
    });
    Ok(HomeView {
        state,
        name,
        status,
        working_since,
        moving,
        next,
        days,
        held_line,
        first_skill: first,
        meter,
        earlier,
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
    fn days_read_as_people_say_them() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 5).unwrap_or_default();
        assert_eq!(day_label(today, today), "Today");
        assert_eq!(day_label(today - Duration::days(1), today), "Yesterday");
        assert_eq!(
            day_label(today - Duration::days(3), today),
            "Monday 2 November"
        );
        assert_eq!(titled("rust"), "Rust");
        assert_eq!(titled("retrying-network-calls"), "Retrying network calls");
    }
}
