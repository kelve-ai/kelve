//! What the person changed after their agent handed over, however they
//! committed it: the agent's own commits as its hook sees them made
//! (`handover::on_commit`), and commits the person makes in their own
//! terminal, or anywhere else, seen lazily, the next time kelve hears
//! from the agent or the person, all by comparing what's checked out with
//! the latest handover. What they changed is kept as evidence and learned from,
//! and the commit is what they kept of the work, for checks. Only the
//! person's own edits count: a commit another agent session made, as its
//! hook saw it, or made while another was working in that repository, from
//! any of its worktrees, is an agent's, and so is a file any agent's hook
//! saw it write since the handover. As the agent's command ends, anything
//! written during it is the agent's, not the person's, whatever commits it;
//! what the person wrote and the agent that handed over committed is still
//! theirs. Nor is a merge the person's, or what a merge brought in from
//! elsewhere, or a commit made before the handover, or one a later
//! handover, from any worktree, handed over.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use kelve_engine::git::Which;
use kelve_store::candidates::NewEvidence;
use kelve_store::{agent_loop as store, candidates, handovers};

use crate::error::{ApiError, ApiResult};
use crate::handover::{Edited, as_diff, edited_after};
use crate::state::Shared;

/// How long after a handover a commit is compared with it.
const FOR: i64 = 7 * 24 * 60 * 60 * 1000;
/// How long before an agent session first did anything in a repository,
/// and after it last did, a commit there counts as made while it worked:
/// before, as it reads and plans; after, briefly, as its last command ends.
/// Long after it handed over, a commit is the person's.
const BEFORE_WORK: i64 = 10 * 60 * 1000;
const AFTER_WORK: i64 = 2 * 60 * 1000;
/// Looks for commits made since the latest handover in the repository `dir`
/// is in, the agent's or the person's, and compares them with what was
/// handed over, once each: how many files the person changed. Cheap when
/// nothing was committed: a look at what's checked out, and one query.
/// `committed_by` is the session whose hook saw it commit: what another
/// session than the one that handed over committed then is its own.
pub async fn look(
    app: &Shared,
    dir: &str,
    written_from: Option<i64>,
    committed_by: Option<&str>,
) -> ApiResult<usize> {
    let at = PathBuf::from(dir);
    let Some(root) = tokio::task::spawn_blocking(move || kelve_engine::git::root_of(&at))
        .await
        .map_err(ApiError::internal)?
    else {
        return Ok(0);
    };
    let root_s = root.display().to_string();
    let h = {
        let mut conn = app.db.acquire().await?;
        handovers::latest_in(&mut conn, &root_s, kelve_store::now() - FOR).await?
    };
    let Some(h) = h.filter(|h| !h.head.is_empty()) else {
        return Ok(0);
    };
    let dir = root.clone();
    let head = tokio::task::spawn_blocking(move || kelve_engine::git::head(&dir, "HEAD"))
        .await
        .map_err(ApiError::internal)?
        .map(|(id, _)| id)
        .unwrap_or_default();
    let compared = {
        let mut conn = app.db.acquire().await?;
        store::compared_of(&mut conn, h.id).await?
    };
    if head.is_empty() || head == h.head || head == compared {
        return Ok(0);
    }
    compare(app, &h, &root, &head, written_from, committed_by).await
}

/// The files the person changed in commits of their own since a handover:
/// those of commits on the line checked out that aren't merges or brought
/// in by one, made after the handover, while no other agent session was
/// working in the repository, from any of its worktrees, not by another
/// agent as its hook saw it commit, since `agent_from`, and not handed over
/// later.
async fn theirs(
    app: &Shared,
    h: &handovers::Handover,
    root: &Path,
    agent_from: Option<i64>,
) -> ApiResult<HashSet<String>> {
    let dir = root.to_path_buf();
    let since = h.head.clone();
    let made = tokio::task::spawn_blocking(move || kelve_engine::git::made_since(&dir, &since))
        .await
        .map_err(ApiError::internal)?;
    let made = match made {
        Ok(m) => m,
        Err(e) => {
            tracing::debug!(error = %e, "couldn't read the commits made since a handover");
            return Ok(HashSet::new());
        }
    };
    let at_work = {
        let mut conn = app.db.acquire().await?;
        handovers::agents_at_work(&mut conn, h.at - FOR, &h.session).await?
    };
    // Which of those folders are this repository, from any worktree.
    let roots: Vec<String> = at_work.iter().map(|(r, _, _)| r.clone()).collect();
    let here = root.to_path_buf();
    let same: Vec<bool> = tokio::task::spawn_blocking(move || {
        let repo = kelve_engine::git::repository(&here);
        roots
            .iter()
            .map(|r| repo.is_some() && kelve_engine::git::repository(Path::new(r)) == repo)
            .collect()
    })
    .await
    .map_err(ApiError::internal)?;
    let spans: Vec<(i64, i64)> = at_work
        .iter()
        .zip(same)
        .filter(|(_, same)| *same)
        .map(|((_, first, last), _)| (first - BEFORE_WORK, last + AFTER_WORK))
        .collect();
    // The agent that handed over writing on: what it wrote is its own, file
    // by file (`compare`), and what the person wrote and it committed is
    // still theirs.
    let later = {
        let mut conn = app.db.acquire().await?;
        handovers::heads_after(&mut conn, h.id, h.at).await?
    };
    // What a later handover, in any worktree of this repository, handed
    // over: an agent's work, whoever committed it.
    let (here, since) = (root.to_path_buf(), h.head.clone());
    let covered: HashSet<String> = tokio::task::spawn_blocking(move || {
        let repo = kelve_engine::git::repository(&here);
        later
            .iter()
            .filter(|(r, _)| repo.is_some() && kelve_engine::git::repository(Path::new(r)) == repo)
            .filter_map(|(_, head)| kelve_engine::git::made_between(&here, &since, head).ok())
            .flatten()
            .map(|m| m.id)
            .collect()
    })
    .await
    .map_err(ApiError::internal)?;
    Ok(made
        .into_iter()
        .filter(|m| !m.merge && m.on_line)
        // Made before the work was handed over: other work, merged since.
        // Its time is to the second, so it may read a moment early.
        .filter(|m| m.at + 1_000 >= h.at)
        .filter(|m| !covered.contains(&m.id))
        // Its time is to the second, so it may read a moment before the command began.
        .filter(|m| agent_from.is_none_or(|from| m.at < from - 1_000))
        .filter(|m| !spans.iter().any(|(from, to)| (*from..=*to).contains(&m.at)))
        .flat_map(|m| m.paths)
        .collect())
}

/// Compares what's committed now with a handover: the files the person
/// changed, each kept as evidence, and learned from.
async fn compare(
    app: &Shared,
    h: &handovers::Handover,
    root: &Path,
    head: &str,
    written_from: Option<i64>,
    committed_by: Option<&str>,
) -> ApiResult<usize> {
    let (handed, by_agent) = {
        let mut conn = app.db.acquire().await?;
        let handed = handovers::files(&mut conn, h.id).await?;
        // What any agent's hook saw it write since, whichever session.
        let agents = handovers::edited_by_agents_since(&mut conn, h.at).await?;
        (handed, agents)
    };
    // Another agent session committed just now: what it committed is its own.
    let agent_from = committed_by
        .filter(|s| !h.session.is_empty() && *s != h.session)
        .map(|_| written_from.unwrap_or(h.at));
    let theirs = theirs(app, h, root, agent_from).await?;
    let dir = root.to_path_buf();
    let since = h.head.clone();
    let committed = tokio::task::spawn_blocking(move || {
        kelve_engine::git::change_stamped(&dir, &Which::Against(since), &crate::reader::is_kelves)
    })
    .await
    .map_err(ApiError::internal)?;
    let committed = match committed {
        Ok((c, _)) => c,
        Err(e) => {
            tracing::debug!(error = %e, "couldn't read what was committed since a handover");
            return Ok(0);
        }
    };
    let edits: Vec<Edited> = edited_after(&handed, &committed)
        .into_iter()
        .filter(|e| {
            theirs.contains(&e.path)
                && !by_agent
                    .iter()
                    .any(|(r, p)| same_file(&Path::new(r).join(p), &root.join(&e.path)))
                && !crate::handover::written_since(root, &e.path, written_from)
        })
        .collect();
    let mut ids = Vec::with_capacity(edits.len());
    {
        let mut conn = app.db.acquire().await?;
        for e in &edits {
            ids.push(
                candidates::add_evidence(
                    &mut conn,
                    &NewEvidence {
                        kind: "edit",
                        session: &h.session,
                        root: &h.root,
                        handover: Some(h.id),
                        path: &e.path,
                        text: &as_diff(e),
                        ..Default::default()
                    },
                )
                .await?,
            );
        }
    }
    compared(app, h.id, head, &ids).await?;
    Ok(edits.len())
}

/// A commit was compared with a handover: it's what the person kept of the
/// work, the same commit isn't compared again, and what they changed, as
/// evidence, is learned from.
pub async fn compared(app: &Shared, handover: i64, head: &str, edits: &[i64]) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    store::compared_head(&mut conn, handover, head).await?;
    store::kept_at(&mut conn, handover, head, !edits.is_empty()).await?;
    for id in edits {
        store::unlearn(&mut conn, *id).await?;
    }
    drop(conn);
    if !edits.is_empty() {
        super::learn::from_edits(app, handover).await?;
    }
    Ok(())
}

/// Whether two paths are one file, however each is named.
fn same_file(a: &Path, b: &Path) -> bool {
    let a = std::fs::canonicalize(a).unwrap_or_else(|_| a.to_path_buf());
    let b = std::fs::canonicalize(b).unwrap_or_else(|_| b.to_path_buf());
    a == b
}
