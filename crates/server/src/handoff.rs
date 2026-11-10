//! Work handed over as it's finished: as the person's agent ends its turn,
//! having edited files it hasn't handed over in kelve since, its hook says
//! to hand the work over, if it's finished, which the agent decides: once
//! for each piece of work, from its first edit till it's handed over, so an
//! agent that says it isn't finished hears no more of it while it works.
//! And when it commits, pushes or opens a pull request for work it hasn't
//! handed over, to hand it over then, once for each commit. Work handed over
//! since it was last edited is handed over: a commit changes nothing in it.
//! The agent hands over its branch since its base, committed or not, so
//! handing it over again brings the same work up to date, never another.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use kelve_core::hook::Handover;

use crate::error::ApiResult;
use crate::state::Shared;

/// How many things opened lately are looked through for the work.
const LATELY: i64 = 50;

/// The commits the agent has been told to hand over, since kelve started: it's
/// told once.
static TOLD: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

/// Each folder a session was told, as a turn ended, to hand its work over
/// in, and its last edit there then: it's told once for each piece of work,
/// till that's handed over. Every folder is kept, not only the last, so work
/// in one, a subagent's in another worktree say, never brings back what was
/// said of another.
static TOLD_DONE: LazyLock<Mutex<HashMap<String, Vec<Told>>>> = LazyLock::new(Default::default);

/// A folder a session was told of, and its last edit there then.
type Told = (String, i64);

/// A folder as the hook gives it, with a `~` for the home folder put right.
pub fn at_home(path: &str) -> PathBuf {
    match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => std::env::home_dir().map_or_else(
            || PathBuf::from(path),
            |h| h.join(rest.trim_start_matches('/')),
        ),
        _ => PathBuf::from(path),
    }
}

/// How the agent is told to hand its work over: the same each time, as it
/// is now.
const HOW: &str = "with kelve's hand_over tool, once: the branch it'll merge into as base, a short title, and a line on what you changed and why, whether you're in a worktree or not and whether it's committed or not. Handing it over again brings the same work up to date in kelve.";

/// What kelve says after the agent committed, pushed or opened a pull
/// request: to hand the work over in kelve, when its commit, the branch
/// named or else the one checked out, wasn't handed over since it was made,
/// nor anything there since `session` last edited it, and the agent hasn't
/// been told already; else nothing.
pub async fn after(app: &Shared, session: &str, handover: &Handover) -> ApiResult<String> {
    let Some(at) = handover.dir.as_deref().map(at_home) else {
        return Ok(String::new());
    };
    // Handed over since the agent last edited it there: committing it,
    // pushing it or asking for it to be merged changes nothing in kelve.
    let edit = {
        let mut conn = app.db.acquire().await?;
        kelve_store::moments::last_edit(&mut conn, session).await?
    };
    if let Some((root, edited)) = edit
        && overlap(Path::new(&root), &at)
        && opened_since(app, &root, edited).await?
    {
        return Ok(String::new());
    }
    let spec = handover.branch.clone().unwrap_or_else(|| "HEAD".into());
    let found = tokio::task::spawn_blocking(move || kelve_engine::git::head(&at, &spec))
        .await
        .ok()
        .flatten();
    let Some((commit, made)) = found else {
        return Ok(String::new());
    };
    if shown(app, &commit, made).await? {
        return Ok(String::new());
    }
    if !TOLD
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(commit)
    {
        return Ok(String::new());
    }
    Ok(format!(
        "You've committed or pushed work you haven't handed over in kelve: hand your work over now, {HOW} Then carry on."
    ))
}

/// What kelve says as the agent's turn ends, or, for an agent that can't say
/// so, as the person writes again: when it edited files in a git repository
/// and hasn't handed work over in that folder since, to hand it over if it's
/// finished, once for each piece of work; else nothing. The agent's answer,
/// that it isn't finished, is the signal it isn't: kelve says no more till
/// the work is handed over, and a commit, push or pull request asks again
/// (`after`). Outside a git repository there's no work to hand over.
pub async fn done(app: &Shared, session: &str) -> ApiResult<String> {
    let edit = {
        let mut conn = app.db.acquire().await?;
        kelve_store::moments::last_edit(&mut conn, session).await?
    };
    let Some((root, edited)) = edit else {
        return Ok(String::new());
    };
    if opened_since(app, &root, edited).await? {
        return Ok(String::new());
    }
    let at = PathBuf::from(&root);
    let in_git = matches!(
        tokio::task::spawn_blocking(move || kelve_engine::git::root_of(&at)).await,
        Ok(Some(_))
    );
    if !in_git {
        return Ok(String::new());
    }
    // Told already of this piece of work: it's the same piece till it's
    // handed over, whatever the session edits elsewhere meanwhile.
    let told = TOLD_DONE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(session)
        .cloned()
        .unwrap_or_default();
    for (was, at) in &told {
        if overlap(Path::new(was), Path::new(&root)) && !opened_since(app, &root, *at).await? {
            return Ok(String::new());
        }
    }
    {
        let mut told = TOLD_DONE.lock().unwrap_or_else(|p| p.into_inner());
        if told.len() > 512 {
            told.clear();
        }
        // What was said of this folder before was of work handed over since.
        let folders = told.entry(session.to_string()).or_default();
        folders.retain(|(was, _)| !overlap(Path::new(was), Path::new(&root)));
        folders.push((root, edited));
    }
    Ok(format!(
        "You've changed files and haven't handed them over in kelve. If you've finished what the person asked, hand your work over now, {HOW} If you haven't finished, say so in a line and carry on: kelve won't ask again till you've handed this work over."
    ))
}

/// Whether work was handed over in kelve in `root`, or a folder around it,
/// since `at`.
async fn opened_since(app: &Shared, root: &str, at: i64) -> ApiResult<bool> {
    let lately = {
        let mut conn = app.db.acquire().await?;
        kelve_store::reader::lately(&mut conn, LATELY).await?
    };
    let root = Path::new(root);
    Ok(lately
        .iter()
        .any(|o| o.opened_at >= at && overlap(Path::new(&o.root), root)))
}

/// Whether two folders are one, or one is in the other, however each is
/// named.
fn overlap(a: &Path, b: &Path) -> bool {
    let (a, b) = (
        std::fs::canonicalize(a).unwrap_or_else(|_| a.to_path_buf()),
        std::fs::canonicalize(b).unwrap_or_else(|_| b.to_path_buf()),
    );
    a.starts_with(&b) || b.starts_with(&a)
}

/// Whether the work at `commit` was handed over since it was made: handed
/// over as a change or a worktree, whose head was that commit.
async fn shown(app: &Shared, commit: &str, made: i64) -> ApiResult<bool> {
    let lately = {
        let mut conn = app.db.acquire().await?;
        kelve_store::reader::lately(&mut conn, LATELY).await?
    };
    let roots: Vec<PathBuf> = lately
        .into_iter()
        .filter(|o| o.kind == "change" && o.opened_at >= made)
        .map(|o| PathBuf::from(o.root))
        .collect();
    let commit = commit.to_string();
    Ok(tokio::task::spawn_blocking(move || {
        roots
            .iter()
            .any(|r| kelve_engine::git::head(r, "HEAD").is_some_and(|(id, _)| id == commit))
    })
    .await
    .unwrap_or(false))
}
