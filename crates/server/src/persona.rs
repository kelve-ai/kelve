//! The person's persona, as kelve gives it: the stage, which gives its
//! records to their agent through kelve's hook at the moments they apply
//! (`at_moment`), chosen and said by `core::persona`, and keeps what each
//! session was given. While the persona has an active record (`is_on`),
//! the hook gives records; everything else it does carries on. Private: a
//! persona is never written to a file and never leaves the person's
//! computer.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use kelve_core::hook::Agent;
use kelve_core::persona::{self, Moment, When};
use kelve_store::persona as store;

use crate::error::ApiResult;
use crate::moment::MomentIn;
use crate::state::Shared;

/// Whether the persona has an active record: then kelve's hook gives
/// records.
pub async fn is_on(app: &Shared) -> ApiResult<bool> {
    let mut conn = app.db.acquire().await?;
    Ok(store::is_on(&mut conn).await?)
}

/// What the stage gives the session at a moment, and keeps that it did:
/// nothing at a moment it says nothing at. At the person's message, the
/// records SQLite's text search finds are those chosen whole from.
pub async fn at_moment(
    app: &Shared,
    session: &str,
    m: &MomentIn,
    agent: Option<Agent>,
) -> ApiResult<String> {
    let before = agent.is_some_and(|a| a.before_tool().is_some());
    let Some(when) = When::of(&m.what, before) else {
        return Ok(String::new());
    };
    let starts = agent.is_some_and(|a| a.on_start().is_some());
    let root = repo_of(&m.cwd).await;
    let mut conn = app.db.acquire().await?;
    if when == When::Compacted {
        store::compacted(&mut conn, session).await?;
    }
    let records = store::live(&mut conn).await?;
    let mut past = store::past(&mut conn, session).await?;
    if past.since.is_none() {
        store::began(&mut conn, session).await?;
        past.since = Some(kelve_store::now());
    }
    let found: Option<Vec<i64>> = match when {
        When::Prompt => {
            Some(store::search(&mut conn, m.prompt.as_deref().unwrap_or_default()).await?)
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
    let (text, gave) = persona::stage(&at, &records, &past, starts);
    for (record, way) in gave {
        store::give(
            &mut conn,
            session,
            record,
            way.name(),
            Some(&root),
            past.calls,
            call,
        )
        .await?;
    }
    Ok(text)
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
