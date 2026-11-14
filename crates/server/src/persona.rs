//! The person's persona, as kelve gives it to their agent: at each moment
//! of its work, through kelve's hook (`at_moment`), and when it asks,
//! through kelve's MCP server (`ask`), chosen and said by `core::persona`.
//! Both read and write the store themselves, whether kelve's service is
//! running or not: `kelve moment` and `kelve mcp` call here with a
//! connection of their own (`store::open_for_agent`). What each agent and
//! subagent of a session was given is kept, so each line is said to each
//! once, and again after it compacts. And the persona as the app shows it
//! (`view`, `line_view`). Private: a persona is never written to a file and never leaves
//! the person's computer.

use std::path::{Path, PathBuf};

use kelve_core::agents::{Agent, Moment as At};
use kelve_core::hook::Moment;
use kelve_core::line::{Line, Origin};
use kelve_core::persona::{self, When};
use kelve_core::session::{Ended, Kind};
use kelve_core::views::{AreaLines, LineView, PersonaView};
use kelve_store::session_log::{self, NewEvent};
use kelve_store::{Conn, Result, flows, lines, moments, persona as store};
use sqlx::Connection;

use crate::error::ApiResult;
use crate::state::Shared;

/// What kelve says to the agent at a moment, and how: as the reason the
/// call it's about to make is refused, or the moment's other way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    pub refuse: bool,
}

/// What kelve does at a moment of the agent's work: keeps what the session
/// log keeps of it; then, while the persona has lines or a character and
/// is on in this agent, says what applies, keeps that it did, and gives it
/// back to say. For an agent
/// that can't be given text then (Antigravity), it's kept for its next
/// call to its model instead.
pub async fn at_moment(conn: &mut Conn, agent: Agent, m: &Moment) -> Result<Said> {
    let session = m.session.trim();
    if session.is_empty() {
        return Ok(Said::default());
    }
    let cwd = at_home(&m.cwd).display().to_string();
    keep(conn, agent, session, &cwd, m).await?;
    let by = m.by.as_deref().filter(|b| !b.is_empty());
    match m.what.as_str() {
        "logged" => return Ok(Said::default()),
        "hand" => {
            let brief = m.text.as_deref().unwrap_or_default();
            moments::keep_brief(conn, session, m.kind.as_deref().unwrap_or_default(), brief)
                .await?;
            return Ok(Said::default());
        }
        _ => {}
    }
    let held = if m.what == "next" {
        moments::take_held(conn, session).await?
    } else {
        Vec::new()
    };
    let off = crate::settings::Settings::read(conn)
        .await?
        .off
        .iter()
        .any(|o| o == agent.name());
    let staged = if !off && store::is_on(conn).await? {
        stage(conn, agent, m, session, by, &cwd).await?
    } else {
        String::new()
    };
    let text = held
        .into_iter()
        .chain(Some(staged).filter(|t| !t.is_empty()))
        .collect::<Vec<_>>()
        .join("\n\n");
    if m.hold && !text.is_empty() {
        moments::hold_for(conn, session, &text).await?;
        return Ok(Said::default());
    }
    Ok(Said {
        refuse: matches!(m.what.as_str(), "plan" | "question") && !text.is_empty(),
        text,
    })
}

/// Which of the stage's moments the hook's is, if it says anything there,
/// with the session log read where it decides: a command that failed
/// twice; else a test run that failed before the agent changed any test.
async fn when(
    conn: &mut Conn,
    agent: Agent,
    m: &Moment,
    session: &str,
    by: Option<&str>,
) -> Result<Option<When>> {
    Ok(Some(match m.what.as_str() {
        "start" => When::Start,
        "compacted" => When::Compacted,
        "subagent" => When::Subagent,
        "prompt" => When::Prompt,
        "before" => When::Tool,
        "read" | "edit" | "ran" if !agent.speaks_at(At::BeforeTool) => When::Tool,
        "failed" if failed_twice(conn, session, by, m.command.as_deref()).await? => When::Stuck,
        "failed"
            if m.command.as_deref().is_some_and(persona::runs_tests)
                && !changed_a_test(conn, agent, session, by).await? =>
        {
            When::Red
        }
        "next" => When::Step,
        "plan" => When::Plan,
        "question" => When::Question,
        "end" if !m.again => When::End,
        _ => return Ok(None),
    }))
}

/// Whether the agent (or subagent) changed a test file in this session, by
/// the session log: a test going red after that is likely its own.
async fn changed_a_test(
    conn: &mut Conn,
    agent: Agent,
    session: &str,
    by: Option<&str>,
) -> Result<bool> {
    let events = session_log::from(conn, session, by, 0).await?;
    Ok(persona::changed_a_test(agent, &events))
}

/// Whether the command that just failed failed before in the agent's turn:
/// it's been run twice, and failed both times.
async fn failed_twice(
    conn: &mut Conn,
    session: &str,
    by: Option<&str>,
    command: Option<&str>,
) -> Result<bool> {
    let Some(command) = command else {
        return Ok(false);
    };
    let turn = session_log::turn(conn, session, by).await?;
    let events = session_log::from(conn, session, by, turn.seq).await?;
    let failed = events
        .iter()
        .filter(|e| e.kind == Some(Kind::Tool) && e.ended == Some(Ended::Failed))
        .filter(|e| e.by.as_deref() == by)
        .filter(|e| {
            let input = e
                .input
                .as_deref()
                .and_then(|i| serde_json::from_str(i).ok())
                .unwrap_or_default();
            kelve_core::hook::command_in(&input).as_deref() == Some(command)
        })
        .count();
    Ok(failed >= 2)
}

/// What the stage says at a moment, kept as given to the agent or
/// subagent it's said to. What it was given is read and written in one
/// transaction that takes the store's write lock first, so two of the
/// agent's calls at once never both give the same line.
async fn stage(
    conn: &mut Conn,
    agent: Agent,
    m: &Moment,
    session: &str,
    by: Option<&str>,
    cwd: &str,
) -> Result<String> {
    let Some(when) = when(conn, agent, m, session, by).await? else {
        return Ok(String::new());
    };
    // What's matched: between steps, the agent's latest words, from its
    // transcript; as a subagent starts, what it was handed, where its start
    // doesn't say.
    let read = match when {
        When::Step => match latest_words(agent, m, by) {
            Some(words) => Some(words),
            None => return Ok(String::new()),
        },
        When::Subagent if m.text.is_none() => {
            let kind = m.kind.as_deref().unwrap_or_default();
            moments::take_brief(conn, session, kind).await?
        }
        _ => None,
    };
    let text = read.as_deref().or(m.text.as_deref());
    let evidence = match when {
        When::End => {
            let turn = session_log::turn(conn, session, by).await?;
            let events = session_log::from(conn, session, by, turn.seq).await?;
            let e = persona::evidence(agent, &events, m.text.as_deref());
            if !e.shows() {
                return Ok(String::new());
            }
            Some(e)
        }
        _ => None,
    };
    let root = root_of(Path::new(cwd)).map_or_else(|| cwd.to_string(), |r| r.display().to_string());
    let live = lines::live(conn).await?;
    let found = match (when, text) {
        (When::Subagent | When::Prompt | When::Plan | When::Question | When::Step, Some(text)) => {
            Some(lines::search(conn, text).await?)
        }
        _ => None,
    };
    let starts = agent.speaks_at(if by.is_some() {
        At::SubagentStart
    } else {
        At::Start
    });
    // The character, for the agent itself, at a moment that may say it.
    let character = match when {
        When::Start | When::Compacted | When::Prompt | When::Tool if by.is_none() => {
            paragraph(conn).await?
        }
        _ => String::new(),
    };
    let at = persona::Moment {
        when,
        root: &root,
        file: m.file.as_deref(),
        tool: m.tool.as_deref(),
        command: m.command.as_deref(),
        text,
        found: found.as_deref(),
        reader: m.kind.as_deref().is_some_and(|k| agent.reader(k)),
        evidence: evidence.as_ref(),
    };
    let subagent = by.unwrap_or_default();
    let call = m
        .call
        .as_deref()
        .or_else(|| m.step.as_ref().and_then(|s| s.call.as_deref()));
    let mut tx = conn.begin_with("BEGIN IMMEDIATE").await?;
    let compacted = match when {
        When::Compacted => true,
        // A subagent that starts again has compacted its conversation.
        When::Subagent => session_log::starts(&mut tx, session, subagent).await? > 1,
        _ => false,
    };
    if compacted {
        store::compacted(&mut tx, session, subagent).await?;
    }
    let turn = session_log::turn(&mut tx, session, by).await?;
    let mut past = store::past(&mut tx, session, subagent, turn).await?;
    if past.since.is_none() {
        store::began(&mut tx, session).await?;
        past.since = Some(kelve_store::now());
    }
    let (said, gave) = persona::stage(&at, &live, &character, &past, starts);
    for (line, way) in gave {
        store::give(
            &mut tx,
            &store::Gift {
                session,
                subagent,
                line,
                way,
                root: Some(&root),
                calls: past.calls,
                call,
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(said)
}

/// The agent's latest words and reasoning summaries, from the end of its
/// transcript, or of a subagent's own where it keeps one (Claude Code's, in
/// `<session>/subagents/`).
fn latest_words(agent: Agent, m: &Moment, by: Option<&str>) -> Option<String> {
    let session = PathBuf::from(m.transcript.as_deref().filter(|p| readable(p))?);
    let path = by
        .map(|id| {
            session
                .with_extension("")
                .join("subagents")
                .join(format!("agent-{id}.jsonl"))
        })
        .filter(|p| p.is_file())
        .unwrap_or(session);
    let events = kelve_engine::transcript::tail(agent, &path);
    kelve_core::session::latest(&events)
}

/// What kelve's MCP tool answers when the agent asks what the person would
/// want, facing what it says: up to three of their lines, whole, or that
/// there are none. Each line it gives is counted as given.
pub async fn ask(conn: &mut Conn, facing: &str) -> Result<String> {
    let live = lines::live(conn).await?;
    let found = lines::search(conn, facing).await?;
    let (text, gave) = persona::answer(facing, &live, Some(&found));
    lines::counted(conn, &gave).await?;
    Ok(text)
}

/// The character's paragraph, as a session starts: its name, as written,
/// and how they word things in their flows.
pub async fn paragraph(conn: &mut Conn) -> Result<String> {
    let p = store::get(conn).await?;
    let theirs = flows::theirs(conn).await?;
    let texts: Vec<&str> = theirs.iter().map(String::as_str).collect();
    Ok(kelve_core::character::paragraph(
        &p.name,
        &p.character,
        &kelve_core::character::voice(&texts),
    ))
}

/// What a session starts with now: the character and the lines, as the
/// agent's hook gives them.
pub async fn at_start(conn: &mut Conn) -> Result<String> {
    let live = lines::live(conn).await?;
    let character = paragraph(conn).await?;
    let start = persona::Moment::new(When::Start, "");
    let (said, _) = persona::stage(&start, &live, &character, &persona::Past::default(), true);
    Ok(said)
}

/// The persona as the app shows it: its name, the agents it's on in, its
/// look, its character as written, its active lines by area, in the
/// content's order, and what a session starts with.
pub async fn view(app: &Shared) -> ApiResult<PersonaView> {
    let mut conn = app.db.acquire().await?;
    let p = store::get(&mut conn).await?;
    let live = lines::live(&mut conn).await?;
    let start = at_start(&mut conn).await?;
    drop(conn);
    let content = crate::content::get();
    let mut areas: Vec<AreaLines> = content
        .areas
        .iter()
        .map(|a| AreaLines {
            area: a.id.clone(),
            title: a.title.clone(),
            lines: Vec::new(),
        })
        .collect();
    for l in &live {
        let view = line_view(l);
        match areas.iter_mut().find(|a| a.area == l.area) {
            Some(a) => a.lines.push(view),
            None => areas.push(AreaLines {
                area: l.area.clone(),
                title: if l.area == kelve_core::line::LOG {
                    "Log".to_string()
                } else {
                    l.area.clone()
                },
                lines: vec![view],
            }),
        }
    }
    areas.retain(|a| !a.lines.is_empty());
    Ok(PersonaView {
        name: p.name,
        agents: crate::agents::settings(app).connected,
        look: p.look,
        character: p.character,
        areas,
        start,
    })
}

/// A line as the app shows it, with where it came from in words: the
/// task and the line of their flow, or the log.
pub fn line_view(l: &Line) -> LineView {
    let mut view = LineView::of(l);
    view.place = match &l.origin {
        Origin::Task { task, lines } => {
            let title = crate::content::get()
                .task(task)
                .map_or_else(|| task.clone(), |t| t.title.clone());
            match lines.first() {
                Some(n) => format!("{title}, line {n}"),
                None => title,
            }
        }
        Origin::Session { .. } => "The log".to_string(),
        Origin::Unknown => String::new(),
    };
    view
}

/// A folder as the hook gives it, with a `~` for the home folder put right.
fn at_home(path: &str) -> PathBuf {
    match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => std::env::home_dir().map_or_else(
            || PathBuf::from(path),
            |h| h.join(rest.trim_start_matches('/')),
        ),
        _ => PathBuf::from(path),
    }
}

/// The root of the git repository a folder is in: the nearest folder
/// holding `.git`, a folder or a worktree's file. Nothing is run.
fn root_of(dir: &Path) -> Option<PathBuf> {
    let dir = std::fs::canonicalize(dir).ok()?;
    dir.ancestors()
        .find(|d| d.join(".git").exists())
        .map(Path::to_path_buf)
}

/// Keeps what the session log keeps of a moment, and where its session's
/// transcript is. Secrets are stripped again before anything is kept.
async fn keep(conn: &mut Conn, agent: Agent, session: &str, cwd: &str, m: &Moment) -> Result<()> {
    if let Some(path) = m.transcript.as_deref().filter(|p| readable(p)) {
        session_log::keep_transcript(conn, session, agent.name(), path).await?;
    }
    let Some(step) = &m.step else {
        return Ok(());
    };
    if Kind::parse(&step.kind).is_none() {
        return Ok(());
    }
    let clean = |t: &Option<String>| t.as_deref().map(kelve_core::redact::redact);
    let (input, error, text) = (clean(&step.input), clean(&step.error), clean(&step.text));
    let ended = step
        .ended
        .as_deref()
        .and_then(Ended::parse)
        .map(Ended::name);
    session_log::log(
        conn,
        session,
        agent.name(),
        &NewEvent {
            kind: &step.kind,
            call: step.call.as_deref(),
            tool: step.tool.as_deref(),
            input: input.as_deref(),
            ended,
            size: step.size,
            error: error.as_deref(),
            text: text.as_deref(),
            cwd: Some(cwd).filter(|c| !c.is_empty()),
            subagent: step.subagent.as_deref(),
        },
    )
    .await?;
    Ok(())
}

/// Whether a transcript's path is one kelve would read: absolute, a JSONL
/// file.
fn readable(path: &str) -> bool {
    let p = Path::new(path);
    p.is_absolute() && p.extension().is_some_and(|e| e == "jsonl")
}
