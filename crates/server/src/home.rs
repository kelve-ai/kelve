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

/// How lately an agent must have called kelve to be working.
const WORKING_MS: i64 = 2 * 60 * 1000;
/// How long an agent holding a job counts as working on it.
const HOLDING_MS: i64 = 10 * 60 * 1000;
/// How long a working agent's clock runs from the person's last message.
const CLOCK_MS: i64 = 3 * 60 * 60 * 1000;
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

/// The person put off the next thing to do on home: the one after it is
/// next, until something new comes.
pub async fn put_off(app: &Shared, id: &str) -> ApiResult<()> {
    if id == "hook" {
        hook_later(app);
        return Ok(());
    }
    let mut settings = (*app.settings()).clone();
    if !settings.put_off.iter().any(|p| p == id) {
        settings.put_off.push(id.to_string());
        let over = settings.put_off.len().saturating_sub(MOST_PUT_OFF);
        settings.put_off.drain(..over);
        app.save_settings(settings).await?;
    }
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

/// Home, as it is now.
pub async fn view(app: &Shared) -> ApiResult<HomeView> {
    let now = Utc::now().timestamp_millis();
    let since = now - DAYS * 24 * 60 * 60 * 1000;
    // Before kelve holds a connection of its own: this takes one too.
    let first = crate::your_agent::first_skill(app).await?;
    let mut conn = app.db.acquire().await?;
    kelve_store::asks::let_go_of_lapsed(&mut conn).await?;
    let seen = kelve_store::asks::latest_agent(&mut conn)
        .await?
        .map(|a| a.last_seen_at + WORKING_MS);
    let holding = kelve_store::asks::latest_taken(&mut conn)
        .await?
        .map(|t| t + HOLDING_MS);
    // Working: it holds a job, or it's called kelve lately and hasn't
    // handed over since the person last messaged it.
    let message = kelve_store::home::last_message_at(&mut conn).await?;
    let handover = kelve_store::home::last_handover_at(&mut conn).await?;
    let active = seen.is_some_and(|until| now < until);
    let handed_back = match (message, handover) {
        (_, None) => false,
        (Some(m), Some(h)) => h >= m,
        (None, Some(h)) => now - h < WORKING_MS,
    };
    let working = holding.is_some_and(|until| now < until) || (active && !handed_back);
    let working_since = match message {
        Some(t) if working && now - t < CLOCK_MS => Some(at(t)),
        _ => None,
    };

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
    // A debrief to go through.
    for d in debriefs.iter().filter(|d| d.state == "ready") {
        let left = crate::debriefs::left(app, d.id).await?;
        let ready = kelve_store::home::research_ready(&mut conn, d.id).await?;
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
                        "1 minute".to_string()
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
        let sub = if c.works == 0 {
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
                "See what held".to_string()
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
        None if first.is_none() && debriefs.iter().any(|d| d.state == "sent") => {
            nexts.push(make(
                "pick-first".into(),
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

    let name = crate::your_agent::shown_name(app);
    let new_here = !ever && !working && nexts.is_empty();
    if new_here && !app.settings().hints.iter().any(|h| h == SEEN_EXAMPLE) {
        nexts.push(make(
            "example".into(),
            HomeAskKind::Debrief,
            "Try the example".into(),
            "Give me something to do, as you usually would, and I’ll show you what I did here. Or see what that looks like first.".into(),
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
        HomeState::Normal if next.is_some() => ("Waiting for you", Move::Idle),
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
                format!(
                    "Checked {}: {}",
                    e.heading,
                    match e.verdict.as_str() {
                        "works" => "it makes a difference",
                        "no_difference" => "your agent does it anyway",
                        _ => "your agent still gets it wrong",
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
    let mut settings = (*app.settings()).clone();
    settings.checks_told = now;
    app.save_settings(settings).await?;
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
