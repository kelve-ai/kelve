//! The person's persona, as kelve gives it: the stage, which gives its
//! character and lines to their agent through kelve's hook at the moments
//! they apply (`at_moment`), chosen and said by `core::persona`, and keeps
//! what each session was given. While the persona has an active line or a
//! character (`is_on`), the hook gives them; everything else it does
//! carries on. And the persona as the app shows it (`view`, `line_view`). Private: a
//! persona is never written to a file and never leaves the person's
//! computer.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use kelve_core::agents::{Agent, Moment as At};
use kelve_core::line::{Line, Origin};
use kelve_core::persona::{self, Moment, When};
use kelve_core::views::{AreaLines, LineView, PersonaView};
use kelve_store::{lines, persona as store};

use crate::error::ApiResult;
use crate::moment::MomentIn;
use crate::state::Shared;

/// Whether the persona has an active line or a character: then kelve's
/// hook gives them.
pub async fn is_on(app: &Shared) -> ApiResult<bool> {
    let mut conn = app.db.acquire().await?;
    Ok(store::is_on(&mut conn).await?)
}

/// What the stage gives the session at a moment, and keeps that it did:
/// nothing at a moment it says nothing at. At the person's message, the
/// lines SQLite's text search finds are those chosen whole from.
pub async fn at_moment(
    app: &Shared,
    session: &str,
    m: &MomentIn,
    agent: Option<Agent>,
) -> ApiResult<String> {
    let before = agent.is_some_and(|a| a.speaks_at(At::BeforeTool));
    let Some(when) = When::of(&m.what, before) else {
        return Ok(String::new());
    };
    let starts = agent.is_some_and(|a| a.speaks_at(At::Start));
    let root = repo_of(&m.cwd).await;
    let mut conn = app.db.acquire().await?;
    if when == When::Compacted {
        store::compacted(&mut conn, session).await?;
    }
    let live = lines::live(&mut conn).await?;
    let mut past = store::past(&mut conn, session).await?;
    if past.since.is_none() {
        store::began(&mut conn, session).await?;
        past.since = Some(kelve_store::now());
    }
    let found: Option<Vec<i64>> = match when {
        When::Prompt => {
            Some(lines::search(&mut conn, m.prompt.as_deref().unwrap_or_default()).await?)
        }
        _ => None,
    };
    let call = m
        .call
        .as_deref()
        .or_else(|| m.step.as_ref().and_then(|s| s.call.as_deref()));
    let at = Moment {
        file: m.file.as_deref(),
        tool: m.tool.as_deref(),
        command: m.command.as_deref(),
        asked: m.prompt.as_deref(),
        call,
        found: found.as_deref(),
        ..Moment::new(when, &root)
    };
    drop(conn);
    let character = match when {
        When::Start | When::Compacted => crate::jobs::paragraph(app).await?,
        _ if !starts && past.given().is_empty() => crate::jobs::paragraph(app).await?,
        _ => String::new(),
    };
    let (text, gave) = persona::stage(&at, &live, &character, &past, starts);
    let mut conn = app.db.acquire().await?;
    for (line, way) in gave {
        store::give(
            &mut conn,
            session,
            line,
            way.name(),
            Some(&root),
            past.calls,
            call,
        )
        .await?;
    }
    Ok(text)
}

/// What a session starts with now: the character and the lines, as the
/// agent's hook gives them.
pub async fn at_start(app: &Shared) -> ApiResult<String> {
    let mut conn = app.db.acquire().await?;
    let live = lines::live(&mut conn).await?;
    drop(conn);
    let character = crate::jobs::paragraph(app).await?;
    let start = Moment::new(When::Start, "");
    let chosen = persona::choose(&start, &live, &[]);
    Ok(persona::say(When::Start, &character, &chosen))
}

/// The persona as the app shows it: its name, the agents it's on in, its
/// look, its character as written, its active lines by area, in the
/// content's order, and what a session starts with.
pub async fn view(app: &Shared) -> ApiResult<PersonaView> {
    let mut conn = app.db.acquire().await?;
    let p = store::get(&mut conn).await?;
    let live = lines::live(&mut conn).await?;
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
                title: l.area.clone(),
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
        start: at_start(app).await?,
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

/// How long a folder's repository is remembered: a moment's worth of tool
/// calls asks for it again and again, and repositories don't move.
const REPO_REMEMBERED: Duration = Duration::from_secs(10);

/// The repositories folders were lately found in, by folder.
static REPOS: LazyLock<Mutex<HashMap<String, (String, Instant)>>> = LazyLock::new(Default::default);

/// The repository a folder is in, as kelve names roots, or the folder:
/// looked up once in a while, and remembered between.
async fn repo_of(dir: &str) -> String {
    if let Ok(repos) = REPOS.lock()
        && let Some((root, at)) = repos.get(dir)
        && at.elapsed() < REPO_REMEMBERED
    {
        return root.clone();
    }
    let at = PathBuf::from(dir);
    let root = tokio::task::spawn_blocking(move || root_of(&at))
        .await
        .ok()
        .flatten()
        .map_or_else(|| dir.to_string(), |r| r.display().to_string());
    if let Ok(mut repos) = REPOS.lock() {
        if repos.len() >= 256 {
            repos.clear();
        }
        repos.insert(dir.to_string(), (root.clone(), Instant::now()));
    }
    root
}

/// The root of the git repository a folder is in: the nearest folder
/// holding `.git`, a folder or a worktree's file. Nothing is run.
fn root_of(dir: &Path) -> Option<PathBuf> {
    let dir = std::fs::canonicalize(dir).ok()?;
    dir.ancestors()
        .find(|d| d.join(".git").exists())
        .map(Path::to_path_buf)
}
