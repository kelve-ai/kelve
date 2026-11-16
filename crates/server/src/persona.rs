//! The person's persona, as kelve gives it to their agent: at each moment
//! of its work, through kelve's hook (`at_moment`), and when it asks,
//! through kelve's MCP server (`ask`), chosen and said by `core::persona`.
//! Both read and write the store themselves, whether kelve's service is
//! running or not: `kelve moment` and `kelve mcp` call here with a
//! connection of their own (`store::open_for_agent`). What each event is in
//! kelve's vocabulary of moments is read from the session log before the
//! event is kept (`moments::now`); the words of a moment are matched to the
//! lines and the character's keys by meaning (`matching::find`). What each
//! agent and helper of a session was given is kept, at which moment and in
//! which form, so a line comes back whole once and short after, never
//! within its cool-down. And the persona as the app shows it (`view`,
//! `line_view`). Private: a persona is never written to a file and never
//! leaves the person's computer.

use std::path::{Path, PathBuf};

use kelve_core::agents::{Agent, Moment as At, Side};
use kelve_core::character::Spoken;
use kelve_core::hook::Moment;
use kelve_core::line::{Line, Origin};
use kelve_core::moments::Moment as Vocab;
use kelve_core::persona::{self, Now, When};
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

/// What kelve does at a moment of the agent's work: reads what the event
/// is in kelve's vocabulary from the session as it was before it; keeps
/// what the session log keeps of it; then, while the persona has lines or
/// a character and is on in this agent, says what applies, keeps that it
/// did, and gives it back to say. For an agent that can't be given text
/// then (Antigravity), it's kept for its next call to its model instead.
pub async fn at_moment(conn: &mut Conn, agent: Agent, m: &Moment) -> Result<Said> {
    let session = m.session.trim();
    if session.is_empty() {
        return Ok(Said::default());
    }
    let cwd = at_home(&m.cwd).display().to_string();
    let by = m.by.as_deref().filter(|b| !b.is_empty());
    // A run of Try it, by its folder: in the run without kelve, nothing,
    // and nothing in the person's log; in the one with it, the try's lines,
    // whether the persona is on in this agent or not, kept apart from the
    // log (`tries`).
    let tried = in_a_try(&cwd);
    // Where the run brings its own hook (Claude Code's, Cursor's), the one
    // the person installed says nothing there: only the run's speaks.
    if let Some((id, _)) = &tried
        && agent.headless().is_some_and(|h| h.files.hooks_per_run())
        && std::env::var("KELVE_TRY").ok().as_deref() != Some(id.as_str())
    {
        return Ok(Said::default());
    }
    if let Some((id, side)) = &tried {
        kelve_store::tries::keep_session(conn, session, id, side.folder(), m.transcript.as_deref())
            .await?;
        if *side == Side::Without {
            return Ok(Said::default());
        }
    }
    let only = match &tried {
        Some((id, _)) => Some(try_lines(conn, id).await?),
        None => None,
    };
    let off = crate::settings::Settings::read(conn)
        .await?
        .off
        .iter()
        .any(|o| o == agent.name());
    let speaking = m.what != "logged" && (tried.is_some() || (!off && store::is_on(conn).await?));
    // What the event is, from the session before it: so read before it's
    // kept in the log.
    let now = if speaking {
        crate::moments::now(conn, agent, m).await?
    } else {
        Vec::new()
    };
    keep(conn, agent, session, &cwd, m).await?;
    // A turn told: what the agent did after each line it was given in it
    // (`followed`). Never for a try's run, which is no one's real work.
    if tried.is_none() && matches!(m.what.as_str(), "end" | "prompt") && by.is_none() {
        crate::followed::settle(conn, agent, session).await?;
    }
    match m.what.as_str() {
        "logged" => return Ok(Said::default()),
        "hand" => {
            if agent.speaks_at(At::SubagentStart)
                && let Some(brief) = m.text.as_deref()
            {
                moments::keep_brief(conn, session, m.kind.as_deref().unwrap_or_default(), brief)
                    .await?;
            }
            if !agent.speaks_at(At::BeforeTool) {
                return Ok(Said::default());
            }
        }
        _ => {}
    }
    let held = if m.what == "next" {
        moments::take_held(conn, session).await?
    } else {
        Vec::new()
    };
    let (staged, refused) = if speaking {
        stage(
            conn,
            agent,
            m,
            session,
            by,
            &Here {
                cwd: &cwd,
                now: &now,
                only: only.as_deref(),
            },
        )
        .await?
    } else {
        (String::new(), false)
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
        refuse: (refused || matches!(m.what.as_str(), "plan" | "question")) && !text.is_empty(),
        text,
    })
}

/// Where in the agent's work the hook's event is, as the stage reads it,
/// if it says anything there. After a tool, only where the agent takes
/// nothing before one: the moments before it come then. The first request
/// to its model of a turn, where that carries the person's message, is
/// their message.
fn when(agent: Agent, m: &Moment, now: &[Vocab]) -> Option<When> {
    Some(match m.what.as_str() {
        "start" => When::Start,
        "compacted" => When::Compacted,
        "subagent" => When::Subagent,
        "prompt" => When::Prompt,
        // The first change, where its call can be refused: refused once
        // with each line for it, since given beside the call it'd come too
        // late (the call goes on).
        "before"
            if now.contains(&Vocab::BeforeFirstChange)
                && agent
                    .ways(At::BeforeTool)
                    .iter()
                    .any(|(_, w)| w.lands == kelve_core::agents::Lands::Refusal) =>
        {
            When::FirstChange
        }
        "before" | "hand" | "failed" | "back" => When::Tool,
        "read" | "edit" | "ran" if !agent.speaks_at(At::BeforeTool) => When::Tool,
        "next" if now.contains(&Vocab::Message) => When::Prompt,
        "next" => When::Step,
        "plan" => When::Plan,
        "question" => When::Question,
        // Never held when it ends asking the person something: they answer.
        "end" if !m.again && !m.text.as_deref().is_some_and(kelve_core::tries::asks) => When::End,
        _ => return None,
    })
}

/// Where a moment is: the folder the agent works in, the moment in kelve's
/// vocabulary, and, in a try's run, the lines it gives.
#[derive(Clone, Copy)]
struct Here<'a> {
    cwd: &'a str,
    now: &'a [Vocab],
    only: Option<&'a [i64]>,
}

/// What the stage says at a moment, kept as given to the agent or helper
/// it's said to. What it was given is read and written in one transaction
/// that takes the store's write lock first, so two of the agent's calls at
/// once never both give the same line.
async fn stage(
    conn: &mut Conn,
    agent: Agent,
    m: &Moment,
    session: &str,
    by: Option<&str>,
    here: &Here<'_>,
) -> Result<(String, bool)> {
    let Here { cwd, now, only } = *here;
    let Some(when) = when(agent, m, now) else {
        return Ok((String::new(), false));
    };
    let starts = agent.speaks_at(if by.is_some() {
        At::SubagentStart
    } else {
        At::Start
    });
    // A tool step that's no moment for a line, where the start was given
    // as it should be: nothing to say, and nothing to read.
    if when == When::Tool && now.is_empty() && starts {
        return Ok((String::new(), false));
    }
    // What's matched: the person's message, a helper's brief (kept from
    // when it was handed over, where its start doesn't say), the plan, the
    // question, or the agent's latest words, from its transcript.
    let words = match when {
        When::Step => match latest_words(agent, m, by) {
            Some(words) => Some(words),
            None => return Ok((String::new(), false)),
        },
        When::Prompt if m.what == "next" => m.step.as_ref().and_then(|s| s.text.clone()),
        When::Subagent if m.text.is_none() => {
            let kind = m.kind.as_deref().unwrap_or_default();
            moments::take_brief(conn, session, kind).await?
        }
        When::Prompt | When::Subagent | When::Plan | When::Question => m.text.clone(),
        _ => None,
    };
    let evidence = match when {
        When::End => {
            let turn = session_log::turn(conn, session, by).await?;
            let events = session_log::from(conn, session, by, turn.seq).await?;
            Some(persona::evidence(agent, &events, m.text.as_deref()))
        }
        _ => None,
    };
    // As the agent is about to say it's done with changes unchecked, the
    // lines that read like checking them.
    let matched_to = match &evidence {
        Some(e) if e.shows() => Some(persona::UNCHECKED.to_string()),
        Some(_) => None,
        None => words.clone(),
    };
    let found = match matched_to {
        Some(text) => crate::matching::find(conn, &text).await?,
        None => Vec::new(),
    };
    let claimed =
        when == When::Tool && now.iter().any(|v| matches!(v, Vocab::TestFails { .. })) && {
            let events = session_log::from(conn, session, None, 0).await?;
            persona::claimed(&events, by)
        };
    let character = match when {
        When::Plan | When::Question | When::Step => Spoken::default(),
        When::Tool if starts && !claimed => Spoken::default(),
        _ => spoken(conn).await?,
    };
    let root = root_of(Path::new(cwd)).map_or_else(|| cwd.to_string(), |r| r.display().to_string());
    let mut live = lines::live(conn).await?;
    if let Some(only) = only {
        live.retain(|l| only.contains(&l.id));
    }
    let at = Now {
        when,
        moments: now,
        text: words.as_deref(),
        found: &found,
        reader: m.kind.as_deref().is_some_and(|k| agent.reader(k)),
        helper: by.is_some(),
        claimed,
        evidence: evidence.as_ref(),
        root: &root,
    };
    let subagent = by.unwrap_or_default();
    let call = m
        .call
        .as_deref()
        .or_else(|| m.step.as_ref().and_then(|s| s.call.as_deref()));
    let mut tx = conn.begin_with("BEGIN IMMEDIATE").await?;
    let compacted = match when {
        When::Compacted => true,
        // A helper that starts again has compacted its conversation.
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
    let refused = gave.iter().any(|g| g.form == persona::Form::Refused);
    for g in gave {
        store::give(
            &mut tx,
            &store::Gift {
                session,
                subagent,
                line: g.line,
                moment: g.moment,
                form: g.form,
                root: Some(&root),
                calls: past.calls,
                call,
                counted: only.is_none(),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok((said, refused))
}

/// Which try and run a folder is in, if it's in one of kelve's tries.
fn in_a_try(cwd: &str) -> Option<(String, Side)> {
    let root = crate::config::data_dir().join(kelve_core::tries::ROOT);
    kelve_core::tries::place(cwd, &root.display().to_string())
}

/// The lines a try gives, by id: the persona's as it started.
async fn try_lines(conn: &mut Conn, id: &str) -> Result<Vec<i64>> {
    Ok(kelve_store::tries::get(conn, id)
        .await?
        .and_then(|t| serde_json::from_str(&t.lines).ok())
        .unwrap_or_default())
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
/// want, facing what it says: the two of their lines at most that it reads
/// like, by meaning, whole, or that there are none. Each line it gives is
/// counted as given.
pub async fn ask(conn: &mut Conn, facing: &str) -> Result<String> {
    let live = lines::live(conn).await?;
    let found = crate::matching::find(conn, facing).await?;
    let (text, gave) = persona::answer(&found, &live);
    lines::counted(conn, &gave).await?;
    Ok(text)
}

/// The character as it's given: its core, from what's compiled of their
/// file while it's of the file as it is, else a paragraph from the file
/// and how they word things in their flows; its voice and phrases; and the
/// keys with moments of their own they filled.
pub async fn spoken(conn: &mut Conn) -> Result<Spoken> {
    let p = store::get(conn).await?;
    let current = p
        .compiled
        .as_ref()
        .is_some_and(|c| c.from == p.character && !c.core.trim().is_empty());
    let voice = if current {
        Vec::new()
    } else {
        let theirs = flows::theirs(conn).await?;
        let texts: Vec<&str> = theirs.iter().map(String::as_str).collect();
        kelve_core::character::voice(&texts)
    };
    Ok(Spoken::of(
        &p.name,
        &p.character,
        p.compiled.as_ref(),
        &voice,
    ))
}

/// What a session starts with now: the character and the lines, as the
/// agent's hook gives them.
pub async fn at_start(conn: &mut Conn) -> Result<String> {
    let live = lines::live(conn).await?;
    let character = spoken(conn).await?;
    let start = Now::new(When::Start, "");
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
    // By the sandbox's folders at the top, in their order.
    let nodes = crate::sandbox::tree(app).await?;
    let mut areas: Vec<AreaLines> = nodes
        .iter()
        .filter(|n| n.parent.is_none() && n.folder())
        .map(|n| (n.place, n.id, n.name.clone()))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|(_, _, name)| AreaLines {
            area: kelve_core::task::slug(&name),
            title: name,
            lines: Vec::new(),
        })
        .collect();
    let counts: std::collections::HashMap<i64, (i64, i64)> = {
        let mut conn = app.db.acquire().await?;
        kelve_store::followed::by_line(&mut conn)
            .await?
            .into_iter()
            .map(|(id, judged, followed)| (id, (judged, followed)))
            .collect()
    };
    for l in &live {
        let mut view = line_view(l);
        let (judged, followed) = counts.get(&l.id).copied().unwrap_or_default();
        view.count = kelve_core::followed::counted(
            kelve_core::followed::Check::of(l).is_some(),
            l.used.given,
            judged,
            followed,
        );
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
        Origin::Task { task, lines, title } => {
            let title = crate::content::get()
                .task(task)
                .map(|t| t.title.clone())
                .or_else(|| (!title.is_empty()).then(|| title.clone()))
                .unwrap_or_else(|| "One of your tasks".to_string());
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
