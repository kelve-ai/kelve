//! The log: the person's agent's sessions, from the session log kelve's
//! hook keeps on every agent (and while a tab is open, noticed as the hook
//! writes it, `watch`), filled out from the agent's own session file
//! where kelve can read one (`engine::transcript`). A session is read as a
//! flow (`core::session::as_flow`), a line each, with each reminder kelve
//! gave it in its place, and under any of the agent's own lines, the lines
//! kept from what the person said it should have done instead. Private:
//! shown only to the person, and sent only for `instead`, redacted.

use std::path::PathBuf;

use kelve_core::Timestamp;
use kelve_core::agents::Agent;
use kelve_core::line::{Form, render};
use kelve_core::moments::Moment;
use kelve_core::persona::{self, CHARACTER};
use kelve_core::session::{FlowLine, Kind, as_flow, said};
use kelve_core::text::clip;
use kelve_core::views::{
    LineView, Reminder, ServerEvent, SessionLine, SessionRow, SessionView, YourWay,
};
use kelve_engine::transcript::Reading;
use kelve_store::persona::Gave;
use kelve_store::session_log::{self, Summary};
use kelve_store::{lines, persona as store};

use crate::error::{ApiError, ApiResult};
use crate::persona::line_view;
use crate::state::Shared;

/// The kinds of line that are the agent's own: what it should have done
/// instead can be said under each.
pub const ITS_OWN: [&str; 9] = [
    "read", "search", "edit", "run", "hand", "ask", "plan", "think", "say",
];

/// How many sessions' files are kept as read so far: the ones open in the
/// log, and the last few before them.
const READINGS: usize = 4;

/// The agent's own files of the sessions last opened in the log, each as
/// read so far, so a session going on now is read on from where it
/// stopped as its tab hears of each step, not read whole each time.
#[derive(Debug, Default)]
pub struct Readings(std::sync::Mutex<Vec<(PathBuf, Reading)>>);

impl Readings {
    /// The file as read so far, taken out while it's read on; a new one
    /// for a file not read lately.
    fn take(&self, path: &std::path::Path) -> Reading {
        let mut kept = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match kept.iter().position(|(p, _)| p == path) {
            Some(i) => kept.remove(i).1,
            None => Reading::default(),
        }
    }

    /// Keeps the file as read so far, the latest first, forgetting the
    /// oldest past `READINGS`.
    fn keep(&self, path: PathBuf, reading: Reading) {
        let mut kept = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.retain(|(p, _)| *p != path);
        kept.insert(0, (path, reading));
        kept.truncate(READINGS);
    }
}

/// How often an open tab's log is looked at for what kelve's hook wrote.
const LOOK_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

/// While a tab is open, looks about once a second for what kelve's hook
/// wrote to the store, which it does with no server: on one connection of
/// its own, SQLite's `data_version` changes when another commits, and then
/// where the log has got to is read. When that moved, the page hears so
/// (`ServerEvent::Log`). With no tab open, it holds no connection.
pub fn watch(app: &Shared) {
    let app = app.clone();
    tokio::spawn(async move {
        let mut conn = None;
        let mut version = None;
        let mut mark = None;
        loop {
            tokio::select! {
                () = tokio::time::sleep(LOOK_EVERY) => {},
                () = app.stopped() => return,
            }
            if app.idle_for().is_some() {
                (conn, version, mark) = (None, None, None);
                continue;
            }
            if conn.is_none() {
                conn = app.db.acquire().await.ok();
            }
            let Some(c) = conn.as_mut() else { continue };
            let Ok(now) = session_log::data_version(c).await else {
                conn = None;
                continue;
            };
            if version.replace(now) == Some(now) {
                continue;
            }
            let Ok(at) = session_log::mark(c).await else {
                continue;
            };
            if mark.replace(at).is_some_and(|was| was != at) {
                app.publish(ServerEvent::Log);
            }
        }
    });
}

/// The sessions in the log, the latest first.
pub async fn list(app: &Shared) -> ApiResult<Vec<SessionRow>> {
    let mut conn = app.db.acquire().await?;
    let all = session_log::sessions(&mut conn).await?;
    let ways: std::collections::HashMap<String, i64> = kelve_store::followed::by_session(&mut conn)
        .await?
        .into_iter()
        .collect();
    Ok(all
        .iter()
        .map(|s| SessionRow {
            your_way: ways.get(&s.session).copied().unwrap_or_default(),
            ..row(s)
        })
        .collect())
}

fn when(ms: i64) -> Timestamp {
    Timestamp(chrono::DateTime::from_timestamp_millis(ms).unwrap_or_default())
}

/// The agent as people call it.
fn agent_named(agent: &str) -> String {
    match Agent::parse(agent) {
        Some(a) => a.shown().to_string(),
        None if agent.trim().is_empty() => "Your agent".to_string(),
        None => agent.trim().to_string(),
    }
}

fn row(s: &Summary) -> SessionRow {
    let asked = s.asked.as_deref().map(said).unwrap_or_default();
    let first = asked
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    SessionRow {
        id: s.session.clone(),
        title: if first.is_empty() {
            "A session".to_string()
        } else {
            clip(first, 90)
        },
        agent: agent_named(&s.agent),
        started: when(s.first),
        minutes: ((s.last - s.first) / 60_000).max(1),
        reminders: s.reminders,
        your_way: 0,
    }
}

/// A session, read as a flow.
pub async fn one(app: &Shared, id: &str) -> ApiResult<SessionView> {
    Ok(read(app, id).await?.view)
}

/// What's offered after the caret in a line of instead under one of the
/// session's lines (`core::sandbox::offer_instead`), from the files it read
/// and edited.
pub async fn offer(app: &Shared, id: &str, before: &str) -> ApiResult<String> {
    let lines = read(app, id).await?.view.lines;
    let files: Vec<String> = lines
        .iter()
        .filter(|l| l.kind == "read" || l.kind == "edit")
        .filter_map(|l| l.text.split_once(' ').map(|(_, f)| f.to_string()))
        .collect();
    Ok(kelve_core::sandbox::offer_instead(&files, before))
}

/// A session as the page shows it, and each line as kelve's model reads it.
struct Read {
    view: SessionView,
    plain: Vec<String>,
}

/// What a session was given at one moment: one reminder.
struct Given<'a> {
    gave: Vec<&'a Gave>,
}

impl Given<'_> {
    fn first(&self) -> &Gave {
        self.gave[0]
    }
}

/// How what was given is grouped into reminders, as the log's list counts
/// them (`store::session_log::sessions`): by moment, to the agent or one of
/// its subagents, at one tool call.
fn class(g: &Gave) -> (&str, &str, i64, Option<&str>) {
    (
        g.moment.as_str(),
        g.subagent.as_str(),
        g.calls,
        g.call.as_deref(),
    )
}

/// When a reminder was given, in words, and to whom: the agent, or one of
/// its helpers (its subagents).
fn moment_named(g: &Gave) -> String {
    let helper = !g.subagent.is_empty();
    let listed = persona::Form::parse(&g.form) == Some(persona::Form::Listed);
    let when = match Moment::parse(&g.moment) {
        Some(Moment::SessionStart) => "As the session started".to_string(),
        Some(Moment::HandOff) if helper => return "As a helper started".to_string(),
        Some(Moment::HandOff) => "As it handed work to a helper".to_string(),
        Some(Moment::Message) if listed => "New since the session started".to_string(),
        Some(Moment::Message) => "At your message".to_string(),
        Some(Moment::Plan | Moment::Question) => {
            "Before its plan or question reached you".to_string()
        }
        Some(Moment::TestFails { .. }) => "When a test failed".to_string(),
        Some(Moment::SameError) => "When the same command failed again".to_string(),
        Some(Moment::BetweenSteps) => "Between its steps".to_string(),
        Some(Moment::AboutToFinish) => "Before it said it was done".to_string(),
        Some(Moment::ReportBack) => "When a helper reported back".to_string(),
        Some(m) => {
            let shown = m.shown();
            let mut c = shown.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        }
        None => "As it used a tool".to_string(),
    };
    if helper {
        format!("To a helper, {}{}", when[..1].to_lowercase(), &when[1..])
    } else {
        when
    }
}

async fn read(app: &Shared, id: &str) -> ApiResult<Read> {
    let mut conn = app.db.acquire().await?;
    let summary = session_log::sessions(&mut conn)
        .await?
        .into_iter()
        .find(|s| s.session == id)
        .ok_or_else(|| ApiError::not_found("That session isn't in the log any more."))?;
    let logged = session_log::events(&mut conn, id).await?;
    let file = session_log::transcript(&mut conn, id).await?;
    let gave = store::given_to(&mut conn, id).await?;
    let name = store::get(&mut conn).await?.name;
    let instead = lines::instead_in(&mut conn, id).await?;
    let ways = kelve_store::followed::your_way(&mut conn, id).await?;
    drop(conn);

    // Filled out from the agent's own file, where kelve can read it.
    let agent = Agent::parse(&summary.agent);
    let reader = file.and_then(|(path, kept)| Agent::parse(&kept).or(agent).map(|a| (a, path)));
    let from_file = match reader {
        Some((reads, path)) => {
            let path = PathBuf::from(path);
            let mut reading = app.readings.take(&path);
            let read = tokio::task::spawn_blocking(move || {
                let events = reading.on(reads, &path).to_vec();
                (events, reading, path)
            })
            .await;
            match read {
                Ok((events, reading, path)) => {
                    app.readings.keep(path, reading);
                    events
                }
                Err(_) => Vec::new(),
            }
        }
        None => Vec::new(),
    };
    let whole = !from_file.is_empty();
    let events = if whole { from_file } else { logged };
    let cwd = events.iter().find_map(|e| e.cwd.clone());
    let read: Vec<(FlowLine, Option<&kelve_core::session::Event>)> = events
        .iter()
        .filter_map(|e| as_flow(e, agent, cwd.as_deref()).map(|l| (l, Some(e))))
        .collect();

    // What was given, a reminder at each moment.
    let mut given: Vec<Given> = Vec::new();
    for g in &gave {
        match given.last_mut() {
            Some(last) if class(last.first()) == class(g) => last.gave.push(g),
            _ => given.push(Given { gave: vec![g] }),
        }
    }
    // Each in its place: before the tool call it was given at, or after
    // the last line before it was given.
    let place = |g: &Given| -> usize {
        let first = g.first();
        if let Some(call) = first.call.as_deref()
            && let Some(i) = read
                .iter()
                .position(|(l, _)| l.call.as_deref() == Some(call))
        {
            return i;
        }
        read.iter()
            .rposition(|(l, _)| l.at.is_some_and(|at| at <= first.at))
            .map_or(0, |i| i + 1)
    };
    let places: Vec<usize> = given.iter().map(place).collect();

    let mut conn = app.db.acquire().await?;
    let mut out: Vec<SessionLine> = Vec::new();
    let mut plain: Vec<String> = Vec::new();
    for i in 0..=read.len() {
        for (g, _) in given.iter().zip(&places).filter(|(_, p)| **p == i) {
            let mut shown: Vec<LineView> = Vec::new();
            let mut said_: Vec<String> = Vec::new();
            for x in &g.gave {
                if x.line == CHARACTER {
                    continue;
                }
                // As it was said: one line, whole, or short.
                let form = match persona::Form::parse(&x.form) {
                    Some(persona::Form::Whole | persona::Form::Refused) => Form::Moment,
                    Some(persona::Form::Short) => Form::Short,
                    _ => Form::Start,
                };
                if let Some(l) = lines::one(&mut conn, x.line).await? {
                    said_.push(render(&l, form));
                    shown.push(line_view(&l));
                }
            }
            let character = g.gave.iter().any(|x| x.line == CHARACTER);
            let text = if said_.is_empty() {
                format!(
                    "who {} is, in your words.",
                    kelve_core::character::called(&name)
                )
            } else {
                said_.join(" ")
            };
            let n = out.len() as u32 + 1;
            plain.push(format!("[{n}] kelve reminded it: {text}"));
            out.push(SessionLine {
                n,
                kind: "kelve".to_string(),
                text,
                at: Some(when(g.first().at)),
                back: None,
                failed: false,
                reminder: Some(Reminder {
                    when: moment_named(g.first()),
                    character,
                    lines: shown,
                }),
                instead: Vec::new(),
            });
        }
        let Some((l, e)) = read.get(i) else {
            continue;
        };
        let n = out.len() as u32 + 1;
        plain.push(plain_of(n, l, *e));
        let instead: Vec<LineView> = instead
            .iter()
            .filter(|(seq, _)| *seq == i64::from(n))
            .map(|(_, l)| line_view(l))
            .collect();
        out.push(SessionLine {
            n,
            kind: l.kind.to_string(),
            text: l.text.clone(),
            at: l.at.map(when),
            back: l.back.clone(),
            failed: l.failed,
            reminder: None,
            instead,
        });
    }
    // Each time it did it their way, at the session's line that showed it:
    // its tool call, else the last line by then.
    let mut your_way = Vec::new();
    for (line, call, at) in &ways {
        let shown = out.iter().position(|l| {
            l.reminder.is_none()
                && match call.as_deref() {
                    Some(c) => read_call(&read, &out, l.n, c),
                    None => false,
                }
        });
        let shown = shown.or_else(|| {
            at.and_then(|t| {
                out.iter().rposition(|l| {
                    l.reminder.is_none()
                        && l.at.as_ref().is_some_and(|a| a.0.timestamp_millis() <= t)
                })
            })
        });
        let (Some(i), Some(l)) = (shown, lines::one(&mut conn, *line).await?) else {
            continue;
        };
        your_way.push(YourWay {
            n: out[i].n,
            line: line_view(&l),
        });
    }
    let base = SessionRow {
        your_way: i64::try_from(ways.len()).unwrap_or_default(),
        ..row(&summary)
    };
    let asked = summary.asked.as_deref().map(said).unwrap_or_default();
    Ok(Read {
        view: SessionView {
            id: base.id,
            title: base.title,
            agent: base.agent,
            started: base.started,
            minutes: base.minutes,
            reminders: base.reminders,
            asked,
            whole,
            lines: out,
            your_way,
        },
        plain,
    })
}

/// Whether the session's line numbered `n` is the step with tool call
/// `call`: the lines read from the session, in order, with kelve's own
/// between them.
fn read_call(
    read: &[(FlowLine, Option<&kelve_core::session::Event>)],
    out: &[SessionLine],
    n: u32,
    call: &str,
) -> bool {
    let theirs = out
        .iter()
        .take_while(|l| l.n <= n)
        .filter(|l| l.reminder.is_none())
        .count();
    theirs
        .checked_sub(1)
        .and_then(|i| read.get(i))
        .is_some_and(|(l, _)| l.call.as_deref() == Some(call))
}

/// A line as kelve's model reads it: its number, the line, the tool and
/// what it was given, and what came back, clipped and stripped of secrets.
fn plain_of(n: u32, l: &FlowLine, e: Option<&kelve_core::session::Event>) -> String {
    let mut out = format!("[{n}] {}", l.text);
    if let Some(e) = e.filter(|e| e.kind == Some(Kind::Tool)) {
        out.push_str(&format!(
            " ({} {})",
            e.tool.as_deref().unwrap_or("tool"),
            clip(e.input.as_deref().unwrap_or_default().trim(), 600)
        ));
    }
    if l.failed {
        out.push_str(" (failed)");
    }
    if let Some(back) = &l.back {
        out.push_str(&format!("\n{}", clip(back.trim(), 600)));
    }
    kelve_core::redact::redact(&out)
}

/// A line of a session as kelve's model reads it for `instead`, with a
/// few either side and the moments it is in kelve's words
/// (`core::moments::in_session`).
#[derive(Clone, Debug)]
pub struct Around {
    pub moment: String,
    pub around: Vec<String>,
    pub moments: Vec<kelve_core::moments::Moment>,
}

/// A line of a session and a few either side, as kelve's model reads them,
/// for `instead`: None when the line isn't one of the agent's own.
pub async fn around(
    app: &Shared,
    session: &str,
    n: i64,
    either_side: i64,
) -> ApiResult<Option<Around>> {
    let read = read(app, session).await?;
    let Some(line) = read.view.lines.iter().find(|l| i64::from(l.n) == n) else {
        return Ok(None);
    };
    if !ITS_OWN.contains(&line.kind.as_str()) {
        return Ok(None);
    }
    let at = |l: &SessionLine| (i64::from(l.n) - n).abs() <= either_side && i64::from(l.n) != n;
    let around = read
        .view
        .lines
        .iter()
        .zip(&read.plain)
        .filter(|(l, _)| at(l))
        .map(|(_, p)| p.clone())
        .collect();
    let index = usize::try_from(n - 1).unwrap_or_default();
    let moment = read.plain[index].clone();
    let logged: Vec<kelve_core::moments::Logged<'_>> = read
        .view
        .lines
        .iter()
        .map(|l| kelve_core::moments::Logged {
            kind: &l.kind,
            text: &l.text,
            failed: l.failed,
        })
        .collect();
    let moments = kelve_core::moments::in_session(&logged, index);
    Ok(Some(Around {
        moment,
        around,
        moments,
    }))
}
