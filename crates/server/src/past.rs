//! Past tasks, for comparing: the person's work handed over, kept as it
//! went (`work::keep_task`), and recent commits in each repository kelve
//! knows (`from_history`); and kelve's folder for runs, kept small
//! (`sweep`).

use std::path::Path;

use kelve_core::skills::tasks;
use kelve_store::{checking, checks};

use crate::check_runs;
use crate::error::ApiResult;
use crate::state::Shared;

/// The most commits read from a repository's history as past tasks, of how
/// many looked through, newest first.
const FROM_HISTORY: usize = 30;
const HISTORY_LOOK: usize = 80;
/// The most files a commit may change and still be one task.
const MOST_TASK_FILES: usize = 40;
/// How often a repository's history is read again, for new commits.
const HISTORY_EVERY: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// When each repository's history was last read, by kelve's data folder and
/// the repository: reading it walks its commits.
static HISTORY_READ: std::sync::Mutex<std::collections::BTreeMap<String, std::time::Instant>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Whether a commit's files are a task: some, not too many, and not only
/// skills or kelve's own folder.
fn a_task_of(paths: &[String]) -> bool {
    !paths.is_empty()
        && paths.len() <= MOST_TASK_FILES
        && paths
            .iter()
            .any(|p| !p.starts_with(".kelve/") && !p.ends_with("SKILL.md"))
}

/// Keeps recent commits in each repository kelve knows as past tasks, so a
/// comparison has past tasks from the first day, before anything was
/// handed over in kelve: each from its parent to it, asking what its subject
/// asks without how it was done (`core::skills::tasks::from_commit`), kept
/// as the commit. Each repository is read again at most every ten minutes.
/// How many were new.
pub async fn from_history(app: &Shared) -> ApiResult<usize> {
    let mut roots = {
        let mut conn = app.db.acquire().await?;
        checking::known_roots(&mut conn).await?
    };
    roots.sort();
    roots.dedup();
    let data = app.config.data.display().to_string();
    let due: Vec<String> = {
        let mut read = HISTORY_READ.lock().unwrap_or_else(|p| p.into_inner());
        roots
            .into_iter()
            .filter(|r| !check_runs::inside(app, Path::new(r)))
            .filter(|r| {
                let key = format!("{data}|{r}");
                let fresh = read
                    .get(&key)
                    .is_some_and(|at| at.elapsed() < HISTORY_EVERY);
                if !fresh {
                    read.insert(key, std::time::Instant::now());
                }
                !fresh
            })
            .collect()
    };
    let mut added = 0;
    for root in due {
        let at = root.clone();
        let commits = tokio::task::spawn_blocking(move || {
            kelve_engine::git::recent_commits(Path::new(&at), FROM_HISTORY, HISTORY_LOOK)
        })
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default();
        let mut conn = app.db.acquire().await?;
        for c in commits.iter().filter(|c| a_task_of(&c.paths)) {
            let Some(request) = tasks::from_commit(&c.subject) else {
                continue;
            };
            if checks::add_commit_task(&mut conn, &root, &c.parent, &c.id, &request, c.at)
                .await?
                .is_some()
            {
                added += 1;
            }
        }
    }
    Ok(added)
}

/// Keeps kelve's folder for runs small: with no run going, everything in
/// it goes, every base with its warm build and its cloned caches; else the
/// bases no run going uses, past the few kept and the time they're kept
/// (`check_runs::sweep`). As a comparison's runs end, and as it stops.
pub async fn sweep(app: &Shared) {
    let idle = !app.runner.any();
    let (dir, keep) = (check_runs::dir(app), app.runner.bases());
    let swept = tokio::task::spawn_blocking(move || {
        if idle {
            check_runs::clear(&dir);
        } else {
            check_runs::sweep(&dir, &keep);
        }
    })
    .await;
    if let Err(e) = swept {
        tracing::warn!(error = %e, "couldn't sweep kelve's folder for runs");
    }
}
