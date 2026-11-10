//! What changed in a repo, read from git itself, never by running it: the
//! repo's own configuration can name programs git would run (hooks, filters,
//! pagers, diff drivers), and kelve runs nothing from what it reads. Opened
//! isolated, so nothing from the environment or the person's global git
//! setup is read either.
//!
//! The four kinds of change:
//! - what isn't committed yet, new files included, as an agent leaves them;
//! - a branch, against where it left another, as a pull request shows it;
//! - one commit, against its first parent;
//! - a pull request, read from its code host (`crate::pulls`).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gix::ObjectId;
use gix::bstr::ByteSlice;
use gix::objs::tree::EntryKind;
use serde::Serialize;
use similar::{ChangeTag, TextDiff};

use crate::read::text_of;
use crate::walk::{MAX_BYTES, Skip, by_name, walk_with_folders};

/// The most files one change lists.
pub const MAX_FILES: usize = 500;

/// Lines of context around each change, as git shows them.
const CONTEXT: usize = 3;

/// Which change to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Which {
    /// What isn't committed yet, against the last commit.
    Uncommitted,
    /// The checked-out branch, against where it left this one.
    Against(String),
    /// One commit, against its first parent.
    Commit(String),
    /// Everything since the checked-out branch left `base`, committed or
    /// not: what an agent working in a worktree has done so far.
    Since(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Added,
    Modified,
    Deleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LineKind {
    Context,
    Added,
    Removed,
}

/// One line of a hunk, with its number on each side it's on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Line {
    pub kind: LineKind,
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
}

/// A run of changed lines, with their context.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Hunk {
    pub lines: Vec<Line>,
}

/// One file's change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FileChange {
    pub path: String,
    pub status: Status,
    /// Why it isn't shown, when it isn't: a secret, a lockfile, not text.
    pub skip: Option<Skip>,
    pub hunks: Vec<Hunk>,
    pub added: u32,
    pub removed: u32,
    /// The file as it is after the change, secrets masked: what the changed
    /// lines are marked in. None when it's gone, or isn't read.
    #[serde(skip)]
    pub after: Option<String>,
    /// The file as it was before, secrets masked: for showing it whole,
    /// with what was taken out where it was. None when it's new.
    #[serde(skip)]
    pub before: Option<String>,
    /// Where it was, when the change moved it: a file taken out and one
    /// added that are mostly the same, as git finds renames. Its lines are
    /// then against the file it was.
    pub moved_from: Option<String>,
}

/// A change: what it is, and its files in path order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Change {
    /// What the change is, as people would say it: "Uncommitted changes",
    /// "first-version against main", "Fix the ledger (3f2a9c1)".
    pub title: String,
    pub files: Vec<FileChange>,
    /// Whether it had more than `MAX_FILES` files.
    pub more: bool,
}

/// Why a change couldn't be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GitError {
    #[error("That folder isn’t in a git repository.")]
    NotARepo,
    #[error("kelve couldn’t find {0:?} in this repository. Check the name, or fetch it first.")]
    Unknown(String),
    #[error("{0:?} doesn’t share any history with what’s checked out.")]
    Unrelated(String),
    #[error("kelve couldn’t read this repository: {0}")]
    Read(String),
}

/// A commit, as a reason for something may be found in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Commit {
    /// Short, as git shows it: `3f2a9c1`.
    pub id: String,
    pub subject: String,
    pub body: String,
}

/// How far back `history` looks, on the first-parent line.
const LOOK_BACK: usize = 2_000;

/// The latest commits on the checked-out line that changed `rel`, a file or
/// a folder from `dir` ("" for all of it), newest first, at most `most`.
pub fn history(dir: &Path, rel: &str, most: usize) -> Result<Vec<Commit>, GitError> {
    let (repo, root) = open(dir)?;
    let Ok(head) = repo.head_commit() else {
        // No commits yet.
        return Ok(Vec::new());
    };
    // From the repository's root, as its trees name things.
    let dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let root = std::fs::canonicalize(&root).unwrap_or(root);
    let under: Vec<String> = dir
        .strip_prefix(&root)
        .map(|p| {
            p.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let path = under
        .into_iter()
        .chain(rel.split('/').filter(|p| !p.is_empty()).map(String::from))
        .collect::<Vec<_>>()
        .join("/");
    let at = |id: ObjectId| -> Option<ObjectId> {
        let tree = repo.find_commit(id).ok()?.tree().ok()?;
        if path.is_empty() {
            return Some(tree.id);
        }
        tree.lookup_entry_by_path(&path)
            .ok()
            .flatten()
            .map(|e| e.object_id())
    };
    let walk = head
        .ancestors()
        .first_parent_only()
        .all()
        .map_err(read_err)?;
    let mut found = Vec::new();
    for info in walk.take(LOOK_BACK) {
        let Ok(info) = info else { break };
        let now = at(info.id);
        let before = info.parent_ids.first().and_then(|p| at(*p));
        if now == before {
            continue;
        }
        let Ok(commit) = repo.find_commit(info.id) else {
            continue;
        };
        let message = commit.message_raw_sloppy().to_str_lossy().into_owned();
        let (subject, body) = message.split_once('\n').unwrap_or((&message, ""));
        found.push(Commit {
            id: short(info.id),
            subject: subject.trim().to_string(),
            body: body.trim().to_string(),
        });
        if found.len() == most {
            break;
        }
    }
    Ok(found)
}

/// The most files `written_since` walks: past it, what's further on in
/// the walk isn't looked at.
pub const WRITTEN_WALK: usize = 20_000;
/// The longest it walks: an agent's hook waits on it, a fraction of a second.
pub const WRITTEN_WITHIN: std::time::Duration = std::time::Duration::from_millis(150);

/// Files written in a folder since a moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Written {
    /// Absolute paths, in path order.
    pub files: Vec<PathBuf>,
    /// Whether the walk stopped at `WRITTEN_WALK` or `WRITTEN_WITHIN` before the end.
    pub more: bool,
}

/// The files in `dir` written after `since`, in milliseconds since the
/// epoch: what an agent wrote through its shell, however it wrote it. In a
/// git repository, only those that aren't as last committed; in a folder
/// that isn't one, every file written since. Ignored files are left out, as
/// kelve's walk leaves them, and files kelve won't read by their name
/// (lockfiles, vendored or generated ones, secrets). Only files written
/// since are read, and the walk stops at `WRITTEN_WALK` files or
/// `WRITTEN_WITHIN`, so it stays fast: it runs while the agent's hook waits.
pub fn written_since(dir: &Path, since: i64) -> Result<Written, GitError> {
    let repo = open(dir).ok();
    // Where `dir` is in the repository, as its trees name things.
    let under = repo
        .as_ref()
        .and_then(|(_, root)| {
            let dir = std::fs::canonicalize(dir).ok()?;
            let root = std::fs::canonicalize(root).ok()?;
            dir.strip_prefix(&root).ok().map(|p| {
                p.components()
                    .map(|c| format!("{}/", c.as_os_str().to_string_lossy()))
                    .collect::<String>()
            })
        })
        .unwrap_or_default();
    let tree = repo
        .as_ref()
        .and_then(|(r, _)| r.head_commit().ok())
        .and_then(|c| c.tree().ok());
    // `dir` itself, so paths come back as the caller named it.
    let walked = crate::walk::walk_within(dir, WRITTEN_WALK, WRITTEN_WITHIN).map_err(read_err)?;
    let mut out = Written {
        files: Vec::new(),
        more: walked.more,
    };
    for file in walked.files {
        if file.skip.is_some() || file.bytes > MAX_BYTES {
            continue;
        }
        let at = dir.join(&file.rel);
        let written = std::fs::metadata(&at)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64);
        if !written.is_some_and(|w| w > since) {
            continue;
        }
        if let Some((repo, _)) = &repo {
            let committed = tree.as_ref().and_then(|t| {
                t.lookup_entry_by_path(format!("{under}{}", file.rel))
                    .ok()
                    .flatten()
                    .map(|e| e.object_id())
            });
            let now = std::fs::read(&at).ok().and_then(|bytes| {
                gix::objs::compute_hash(repo.object_hash(), gix::objs::Kind::Blob, &bytes).ok()
            });
            if now.is_none() || now == committed {
                continue;
            }
        }
        out.files.push(at);
    }
    Ok(out)
}

/// The id git gives a file's contents as a blob, in hex: the same text has
/// the same id in every repository.
pub fn blob_id(bytes: &[u8]) -> Option<String> {
    gix::objs::compute_hash(gix::hash::Kind::Sha1, gix::objs::Kind::Blob, bytes)
        .ok()
        .map(|id| id.to_hex().to_string())
}

fn read_err(e: impl std::fmt::Display) -> GitError {
    GitError::Read(e.to_string())
}

/// The repository a folder is in: its root, where `.git` is.
pub fn root_of(dir: &Path) -> Option<PathBuf> {
    let dir = std::fs::canonicalize(dir).ok()?;
    dir.ancestors()
        .find(|d| d.join(".git").exists())
        .map(Path::to_path_buf)
}

fn open(dir: &Path) -> Result<(gix::Repository, PathBuf), GitError> {
    let root = root_of(dir).ok_or(GitError::NotARepo)?;
    let repo =
        gix::open_opts(&root, gix::open::Options::isolated()).map_err(|_| GitError::NotARepo)?;
    Ok((repo, root))
}

/// Files in a tree, by path: the blob each is, as git records it.
fn files_in(
    repo: &gix::Repository,
    tree: Option<ObjectId>,
) -> Result<BTreeMap<String, ObjectId>, GitError> {
    let Some(tree) = tree else {
        return Ok(BTreeMap::new());
    };
    let tree = repo.find_tree(tree).map_err(read_err)?;
    let mut recorder = gix::traverse::tree::Recorder::default();
    tree.traverse()
        .breadthfirst(&mut recorder)
        .map_err(read_err)?;
    Ok(recorder
        .records
        .into_iter()
        .filter(|e| matches!(e.mode.kind(), EntryKind::Blob | EntryKind::BlobExecutable))
        .map(|e| (e.filepath.to_str_lossy().into_owned(), e.oid))
        .collect())
}

fn commit<'r>(repo: &'r gix::Repository, spec: &str) -> Result<gix::Commit<'r>, GitError> {
    repo.rev_parse_single(spec)
        .map_err(|_| GitError::Unknown(spec.to_string()))?
        .object()
        .map_err(read_err)?
        .peel_to_commit()
        .map_err(|_| GitError::Unknown(spec.to_string()))
}

/// The commit a name points at, `HEAD` or a branch, from a folder in a
/// repository: its id, and when it was made, in milliseconds since 1970.
pub fn head(dir: &Path, spec: &str) -> Option<(String, i64)> {
    let (repo, _) = open(dir).ok()?;
    let c = commit(&repo, spec).ok()?;
    let at = c.time().ok()?.seconds.saturating_mul(1000);
    Some((c.id.to_string(), at))
}

/// The branch checked out in the repository a folder is in, by its short
/// name: none when no branch is, as with a detached head.
pub fn branch(dir: &Path) -> Option<String> {
    let (repo, _) = open(dir).ok()?;
    repo.head_name()
        .ok()
        .flatten()
        .map(|n| n.shorten().to_str_lossy().into_owned())
}

/// The commit work shown as `which` started from: the last commit for what
/// isn't committed, where the branch left its base, or a commit's first
/// parent. None when it can't be read.
pub fn start_of(dir: &Path, which: &Which) -> Option<String> {
    let (repo, _) = open(dir).ok()?;
    let head = commit(&repo, "HEAD").ok()?.id;
    match which {
        Which::Uncommitted => Some(head.to_string()),
        Which::Since(base) | Which::Against(base) => {
            merge_base(&repo, head, base).ok().map(|id| id.to_string())
        }
        Which::Commit(rev) => commit(&repo, rev)
            .ok()?
            .parent_ids()
            .next()
            .map(|p| p.detach().to_string()),
    }
}

fn short(id: ObjectId) -> String {
    id.to_hex_with_len(7).to_string()
}

fn blob(repo: &gix::Repository, id: ObjectId) -> Result<Vec<u8>, GitError> {
    Ok(repo.find_object(id).map_err(read_err)?.data.clone())
}

/// Where the checked-out branch left `base`. Agents fetch and branch from
/// the remote's branch, and rarely move the local one on, so for a local
/// branch, where the work left its remote-tracking branch counts too, when
/// that's further along: else everything merged since would read as the
/// work. When neither is further along than the other, the local one's.
fn merge_base(repo: &gix::Repository, head: ObjectId, base: &str) -> Result<ObjectId, GitError> {
    let base_commit = commit(repo, base)?;
    let local = repo
        .merge_base(head, base_commit.id)
        .map_err(read_err)?
        .ok_or_else(|| GitError::Unrelated(base.to_string()))?
        .detach();
    let further = tracking(repo, base)
        .and_then(|t| repo.merge_base(head, t).ok().flatten())
        .map(|id| id.detach())
        .filter(|&t| {
            t != local
                && repo
                    .merge_base(local, t)
                    .ok()
                    .flatten()
                    .is_some_and(|m| m == local)
        });
    Ok(further.unwrap_or(local))
}

/// The commit a local branch's remote-tracking branch is at: its upstream,
/// as configured, or else `<remote>/<base>` on the first remote that has
/// one, origin first. None for anything else: a remote branch, a tag or a
/// commit is read as it's given.
fn tracking(repo: &gix::Repository, base: &str) -> Option<ObjectId> {
    let local = repo.try_find_reference(base).ok().flatten()?;
    if local.name().category() != Some(gix::refs::Category::LocalBranch) {
        return None;
    }
    let upstream = repo
        .branch_remote_tracking_ref_name(local.name(), gix::remote::Direction::Fetch)
        .and_then(Result::ok)
        .map(|name| name.as_bstr().to_str_lossy().into_owned());
    let short = local.name().shorten().to_str_lossy().into_owned();
    let mut remotes: Vec<String> = repo
        .remote_names()
        .iter()
        .map(|r| r.to_str_lossy().into_owned())
        .collect();
    remotes.sort_by_key(|r| r != "origin");
    upstream
        .into_iter()
        .chain(remotes.iter().map(|r| format!("refs/remotes/{r}/{short}")))
        .find_map(|name| commit(repo, &name).ok().map(|c| c.id))
}

/// The checked-out branch's name, or the commit's when there's no branch.
fn branch_of(repo: &gix::Repository, head: ObjectId) -> String {
    repo.head_name()
        .ok()
        .flatten()
        .map(|n| n.shorten().to_str_lossy().into_owned())
        .unwrap_or_else(|| short(head))
}

/// The files git had at a commit, for finding a file or a name beside a
/// change: every path, and the text of each kelve reads (`text_of`: secrets
/// masked), as it was then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtCommit {
    /// Each file's path, and its text: none for one kelve doesn't read, or
    /// past `budget`.
    pub files: Vec<(String, Option<String>)>,
    /// Whether there were more than `most` files, or more text than `budget`.
    pub more: bool,
}

/// Reads the files at `commit` in the repo `dir` is in: at most `most`
/// files, and `budget` bytes of their text in all.
pub fn files_at(
    dir: &Path,
    commit: &str,
    most: usize,
    budget: usize,
) -> Result<AtCommit, GitError> {
    let (repo, _) = open(dir)?;
    let all = files_in(&repo, Some(tree_at(&repo, commit)?))?;
    let mut more = all.len() > most;
    let mut left = budget;
    let mut files = Vec::with_capacity(all.len().min(most));
    for (path, id) in all.into_iter().take(most) {
        let text = if by_name(&path).is_some() {
            None
        } else {
            let size = repo.find_header(id).map_or(u64::MAX, |h| h.size());
            if size > MAX_BYTES {
                None
            } else if size > left as u64 {
                more = true;
                None
            } else {
                let text = blob(&repo, id).ok().and_then(|b| text_of(&path, &b).ok());
                if let Some(t) = &text {
                    left = left.saturating_sub(t.len());
                }
                text
            }
        };
        files.push((path, text));
    }
    Ok(AtCommit { files, more })
}

/// One file at `commit`, as `files_at` reads it: none when it isn't there,
/// or kelve doesn't read it.
pub fn file_at(dir: &Path, commit: &str, path: &str) -> Result<Option<String>, GitError> {
    if by_name(path).is_some() {
        return Ok(None);
    }
    let (repo, _) = open(dir)?;
    let Some(&id) = files_in(&repo, Some(tree_at(&repo, commit)?))?.get(path) else {
        return Ok(None);
    };
    if repo.find_header(id).map_or(u64::MAX, |h| h.size()) > MAX_BYTES {
        return Ok(None);
    }
    Ok(blob(&repo, id).ok().and_then(|b| text_of(path, &b).ok()))
}

fn tree_at(repo: &gix::Repository, spec: &str) -> Result<ObjectId, GitError> {
    Ok(commit(repo, spec)?.tree_id().map_err(read_err)?.detach())
}

/// Reads a change in the repo `dir` is in.
pub fn change(dir: &Path, which: &Which) -> Result<Change, GitError> {
    let (repo, root) = open(dir)?;
    read_change(&repo, &root, which, &|_| false, None)
}

/// What changed from one commit, or tree, to another, however far apart:
/// what a past task's work came to, from the commit it started on to what
/// the person kept.
pub fn between_commits(dir: &Path, from: &str, to: &str) -> Result<Change, GitError> {
    let (repo, _) = open(dir)?;
    let tree = |spec: &str| -> Result<ObjectId, GitError> {
        Ok(repo
            .rev_parse_single(spec)
            .map_err(|_| GitError::Unknown(spec.to_string()))?
            .object()
            .map_err(read_err)?
            .peel_to_tree()
            .map_err(|_| GitError::Unknown(spec.to_string()))?
            .id)
    };
    let (old, new) = (tree(from)?, tree(to)?);
    between(
        &repo,
        Some(old),
        Some(new),
        format!("{} to {}", short(old), short(new)),
        &|_| false,
    )
}

/// How a file or a folder stood on disk: what writing to it changes.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stat {
    modified: Option<SystemTime>,
    len: u64,
    /// Which file it is, so one moved over it isn't taken for it.
    #[cfg(unix)]
    ino: u64,
}

/// How a path stands now, never following a link: none when it isn't there.
fn stat(path: &Path) -> Option<Stat> {
    let m = std::fs::symlink_metadata(path).ok()?;
    Some(Stat {
        modified: m.modified().ok(),
        len: m.len(),
        #[cfg(unix)]
        ino: std::os::unix::fs::MetadataExt::ino(&m),
    })
}

/// How close to reading a write can be and still not be told from one
/// just after it: some disks keep times to the second, or two.
const RACY: Duration = Duration::from_secs(2);

/// The commits a change is between, as they were when it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Commits {
    head: Option<ObjectId>,
    /// The branch checked out, as titles name it.
    branch: Option<String>,
    /// What it's read against, or the one commit it is.
    base: Option<ObjectId>,
    /// And its remote-tracking branch, when it's a local branch: fetching
    /// can move where the work left it.
    tracking: Option<ObjectId>,
}

fn commits(repo: &gix::Repository, which: &Which) -> Result<Commits, GitError> {
    let base = match which {
        Which::Uncommitted => None,
        Which::Against(spec) | Which::Since(spec) | Which::Commit(spec) => {
            Some(commit(repo, spec)?.id)
        }
    };
    let tracking = match which {
        Which::Against(spec) | Which::Since(spec) => tracking(repo, spec),
        Which::Uncommitted | Which::Commit(_) => None,
    };
    Ok(Commits {
        head: repo.head_id().ok().map(|id| id.detach()),
        branch: repo
            .head_name()
            .ok()
            .flatten()
            .map(|n| n.as_bstr().to_str_lossy().into_owned()),
        base,
        tracking,
    })
}

/// What a change was read from: to tell, far more cheaply than reading it
/// again, whether it would read the same. The commits it's between and,
/// for work not yet committed, every file and folder it was read from, as
/// each stood on disk. A file written, added or taken out, or a commit
/// made, and it no longer holds.
#[derive(Clone, Debug)]
pub struct Stamp {
    dir: PathBuf,
    which: Which,
    commits: Commits,
    disk: Vec<(PathBuf, Option<Stat>)>,
    /// Something was written so close to reading it that a write just after
    /// could leave it looking the same: it's read again next time.
    racy: bool,
}

impl Stamp {
    /// Whether the change, read again now, would be what it was.
    pub fn holds(&self) -> bool {
        if self.racy {
            return false;
        }
        let Ok((repo, _)) = open(&self.dir) else {
            return false;
        };
        if commits(&repo, &self.which).as_ref() != Ok(&self.commits) {
            return false;
        }
        self.disk.iter().all(|(path, was)| stat(path) == *was)
    }
}

/// How the disk stood as a change was read: filled in as it's read.
struct Disk {
    taken: SystemTime,
    paths: Vec<(PathBuf, Option<Stat>)>,
}

impl Disk {
    fn add(&mut self, path: PathBuf) {
        let now = stat(&path);
        self.paths.push((path, now));
    }
}

/// Reads a change, as `change` does, with its stamp. Paths, from the
/// repository's root, that `leave` says are left out are neither read
/// nor part of the stamp: writing to them changes nothing.
pub fn change_stamped(
    dir: &Path,
    which: &Which,
    leave: &dyn Fn(&str) -> bool,
) -> Result<(Change, Stamp), GitError> {
    let taken = SystemTime::now();
    let (repo, root) = open(dir)?;
    let commits = commits(&repo, which)?;
    let mut disk = Disk {
        taken,
        paths: Vec::new(),
    };
    let on_disk = matches!(which, Which::Uncommitted | Which::Since(_));
    let change = read_change(&repo, &root, which, leave, on_disk.then_some(&mut disk))?;
    let since = disk
        .taken
        .checked_sub(RACY)
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let racy = disk.paths.iter().any(|(_, s)| {
        s.as_ref()
            .is_some_and(|s| s.modified.is_none_or(|m| m >= since))
    });
    Ok((
        change,
        Stamp {
            dir: dir.to_path_buf(),
            which: which.clone(),
            commits,
            disk: disk.paths,
            racy,
        },
    ))
}

fn read_change(
    repo: &gix::Repository,
    root: &Path,
    which: &Which,
    leave: &dyn Fn(&str) -> bool,
    disk: Option<&mut Disk>,
) -> Result<Change, GitError> {
    let head = repo.head_commit().ok();
    let head_tree = head
        .as_ref()
        .and_then(|c| c.tree_id().ok())
        .map(|id| id.detach());
    match which {
        Which::Uncommitted => uncommitted(repo, root, head_tree, leave, disk),
        Which::Since(base) => {
            let head = head.ok_or_else(|| GitError::Unknown("HEAD".into()))?;
            let from = merge_base(repo, head.id, base)?;
            let from_tree = repo
                .find_commit(from)
                .map_err(read_err)?
                .tree_id()
                .map_err(read_err)?
                .detach();
            let mut change = uncommitted(repo, root, Some(from_tree), leave, disk)?;
            change.title = format!("{} since {base}", branch_of(repo, head.id));
            Ok(change)
        }
        Which::Against(base) => {
            let head = head.ok_or_else(|| GitError::Unknown("HEAD".into()))?;
            let from = merge_base(repo, head.id, base)?;
            let from_tree = repo
                .find_commit(from)
                .map_err(read_err)?
                .tree_id()
                .map_err(read_err)?
                .detach();
            let branch = repo
                .head_name()
                .ok()
                .flatten()
                .map(|n| n.shorten().to_str_lossy().into_owned())
                .unwrap_or_else(|| short(head.id));
            between(
                repo,
                Some(from_tree),
                head_tree,
                format!("{branch} against {base}"),
                leave,
            )
        }
        Which::Commit(spec) => {
            let c = commit(repo, spec)?;
            let tree = c.tree_id().map_err(read_err)?.detach();
            let parent = match c.parent_ids().next() {
                Some(p) => Some(
                    repo.find_commit(p.detach())
                        .map_err(read_err)?
                        .tree_id()
                        .map_err(read_err)?
                        .detach(),
                ),
                None => None,
            };
            let summary = c
                .message_raw_sloppy()
                .lines()
                .next()
                .unwrap_or_default()
                .to_str_lossy()
                .trim()
                .to_string();
            let title = if summary.is_empty() {
                format!("Commit {}", short(c.id))
            } else {
                format!("{summary} ({})", short(c.id))
            };
            between(repo, parent, Some(tree), title, leave)
        }
    }
}

/// Two trees' differences.
fn between(
    repo: &gix::Repository,
    old: Option<ObjectId>,
    new: Option<ObjectId>,
    title: String,
    leave: &dyn Fn(&str) -> bool,
) -> Result<Change, GitError> {
    let before = files_in(repo, old)?;
    let after = files_in(repo, new)?;
    let paths: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    let mut files = Vec::new();
    let mut more = false;
    for path in paths.into_iter().filter(|p| !leave(p)) {
        let (a, b) = (before.get(path), after.get(path));
        if a == b {
            continue;
        }
        if files.len() == MAX_FILES {
            more = true;
            break;
        }
        let old_bytes = a.map(|id| blob(repo, *id)).transpose()?;
        let new_bytes = b.map(|id| blob(repo, *id)).transpose()?;
        files.push(file_change(
            path,
            old_bytes.as_deref(),
            new_bytes.as_deref(),
        ));
    }
    pair_moves(&mut files);
    Ok(Change { title, files, more })
}

/// What isn't committed: the files on disk against the last commit, new
/// files included and ignored ones left out. A file whose size and times
/// match git's index is what the index says, as git itself decides, so a
/// large repo isn't read whole.
fn uncommitted(
    repo: &gix::Repository,
    root: &Path,
    head: Option<ObjectId>,
    leave: &dyn Fn(&str) -> bool,
    disk: Option<&mut Disk>,
) -> Result<Change, GitError> {
    let mut committed = files_in(repo, head)?;
    committed.retain(|p, _| !leave(p));
    let index = repo.index_or_empty().map_err(read_err)?;
    let options = gix::index::entry::stat::Options::default();
    let stamp = index.timestamp();
    let mut known: BTreeMap<String, ObjectId> = BTreeMap::new();
    for entry in index.entries() {
        let path = entry.path(&index).to_str_lossy().into_owned();
        let on_disk = root.join(&path);
        let Ok(meta) = gix::index::fs::Metadata::from_path_no_follow(&on_disk) else {
            continue;
        };
        let Ok(stat) = gix::index::entry::Stat::from_fs(&meta) else {
            continue;
        };
        if entry.stat.matches(&stat, options) && !entry.stat.is_racy(stamp, options) {
            known.insert(path, entry.id);
        }
    }
    let (mut walked, mut folders) = walk_with_folders(root).map_err(read_err)?;
    walked.files.retain(|f| !leave(&f.rel));
    folders.retain(|f| !leave(f));
    let on_disk: BTreeSet<&str> = walked.files.iter().map(|f| f.rel.as_str()).collect();
    // How each file and folder stands, before any is read: one written
    // after this no longer matches.
    if let Some(disk) = disk {
        disk.add(repo.index_path());
        disk.add(repo.common_dir().join("info").join("exclude"));
        for folder in &folders {
            disk.add(root.join(folder));
        }
        for file in &walked.files {
            disk.add(root.join(&file.rel));
        }
        for path in committed.keys().filter(|p| !on_disk.contains(p.as_str())) {
            disk.add(root.join(path));
        }
    }
    let hash_kind = repo.object_hash();
    let mut now: BTreeMap<String, Option<ObjectId>> = BTreeMap::new();
    for file in &walked.files {
        let id = match known.get(&file.rel) {
            Some(id) => Some(*id),
            None if file.bytes > MAX_BYTES => None,
            None => std::fs::read(root.join(&file.rel)).ok().and_then(|bytes| {
                gix::objs::compute_hash(hash_kind, gix::objs::Kind::Blob, &bytes).ok()
            }),
        };
        now.insert(file.rel.clone(), id);
    }
    let mut files = Vec::new();
    let mut more = false;
    let paths: BTreeSet<&str> = committed
        .keys()
        .map(String::as_str)
        .chain(on_disk.iter().copied())
        .collect();
    for path in paths {
        let was = committed.get(path);
        let is = now.get(path);
        let changed = match (was, is) {
            (Some(a), Some(Some(b))) => a != b,
            (Some(_), Some(None)) => true,
            // Committed, but not on disk: deleted, unless it's only ignored now.
            (Some(_), None) => !root.join(path).exists(),
            (None, Some(_)) => true,
            (None, None) => false,
        };
        if !changed {
            continue;
        }
        if files.len() == MAX_FILES {
            more = true;
            break;
        }
        let old_bytes = was.map(|id| blob(repo, *id)).transpose()?;
        let new_bytes = if is.is_some() {
            std::fs::read(root.join(path)).ok()
        } else {
            None
        };
        let change = file_change(path, old_bytes.as_deref(), new_bytes.as_deref());
        // Only line endings differ, or nothing did: not a change worth showing.
        if change.skip.is_none() && change.hunks.is_empty() && change.status == Status::Modified {
            continue;
        }
        files.push(change);
    }
    pair_moves(&mut files);
    Ok(Change {
        title: "Uncommitted changes".into(),
        files,
        more,
    })
}

/// One file's change, from its bytes before and after.
fn file_change(path: &str, old: Option<&[u8]>, new: Option<&[u8]>) -> FileChange {
    let read = |bytes: Option<&[u8]>| bytes.map(|b| text_of(path, b)).transpose();
    texts_change(path, read(old), read(new))
}

/// One file's change, from its text before and after as kelve reads it:
/// none where it wasn't there, or why it wasn't read.
pub(crate) fn texts_change(
    path: &str,
    old: Result<Option<String>, Skip>,
    new: Result<Option<String>, Skip>,
) -> FileChange {
    let status = match (&old, &new) {
        (Ok(None), _) => Status::Added,
        (_, Ok(None)) => Status::Deleted,
        _ => Status::Modified,
    };
    let (before, after) = match (old, new) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(skip), _) | (_, Err(skip)) => {
            return FileChange {
                path: path.to_string(),
                status,
                skip: Some(skip),
                hunks: Vec::new(),
                added: 0,
                removed: 0,
                after: None,
                before: None,
                moved_from: None,
            };
        }
    };
    let (hunks, added, removed) = hunks(
        before.as_deref().unwrap_or(""),
        after.as_deref().unwrap_or(""),
    );
    FileChange {
        path: path.to_string(),
        status,
        skip: None,
        hunks,
        added,
        removed,
        after,
        before,
        moved_from: None,
    }
}

/// How alike a file taken out and one added must be to be one file moved,
/// as git's own default: half their lines the same.
const MOVED_ALIKE: f32 = 0.5;
/// The most pairs compared for files moved and changed: past that, only
/// files moved as they were are found.
const MOST_COMPARED: usize = 2_500;

/// Finds the files a change moved: each file taken out, paired with one
/// added that's the same, or mostly the same, the same name first. The
/// two become one file, at its new path, changed against the old.
fn pair_moves(files: &mut Vec<FileChange>) {
    let gone: Vec<usize> = (0..files.len())
        .filter(|&i| files[i].status == Status::Deleted && files[i].before.is_some())
        .collect();
    let new: Vec<usize> = (0..files.len())
        .filter(|&i| files[i].status == Status::Added && files[i].after.is_some())
        .collect();
    if gone.is_empty() || new.is_empty() {
        return;
    }
    let name = |p: &str| p.rsplit('/').next().unwrap_or(p).to_string();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    // The same text, moved as it was.
    for &g in &gone {
        if let Some(&n) = new
            .iter()
            .find(|&&n| !taken.contains(&n) && files[n].after == files[g].before)
        {
            pairs.push((g, n));
            taken.insert(n);
        }
    }
    // Mostly the same: the most alike first.
    let left: Vec<usize> = gone
        .iter()
        .copied()
        .filter(|g| !pairs.iter().any(|(p, _)| p == g))
        .collect();
    if left.len() * new.len() <= MOST_COMPARED {
        let mut alike: Vec<(f32, bool, usize, usize)> = Vec::new();
        for &g in &left {
            for &n in new.iter().filter(|n| !taken.contains(n)) {
                let (Some(a), Some(b)) = (&files[g].before, &files[n].after) else {
                    continue;
                };
                let ratio = TextDiff::from_lines(a.as_str(), b.as_str()).ratio();
                if ratio >= MOVED_ALIKE {
                    alike.push((ratio, name(&files[g].path) == name(&files[n].path), g, n));
                }
            }
        }
        alike.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.total_cmp(&a.0)));
        let mut done: BTreeSet<usize> = BTreeSet::new();
        for (_, _, g, n) in alike {
            if done.contains(&g) || taken.contains(&n) {
                continue;
            }
            pairs.push((g, n));
            done.insert(g);
            taken.insert(n);
        }
    }
    for &(g, n) in &pairs {
        let before = files[g].before.clone().unwrap_or_default();
        let after = files[n].after.clone().unwrap_or_default();
        let (hunks, added, removed) = hunks(&before, &after);
        let from = files[g].path.clone();
        let f = &mut files[n];
        f.status = Status::Modified;
        f.hunks = hunks;
        f.added = added;
        f.removed = removed;
        f.before = Some(before);
        f.moved_from = Some(from);
    }
    let gone: BTreeSet<usize> = pairs.iter().map(|(g, _)| *g).collect();
    let mut i = 0;
    files.retain(|_| {
        i += 1;
        !gone.contains(&(i - 1))
    });
}

/// Every line of a file through a change, in order: the lines it kept and
/// added, numbered as they are after it, and the lines it took out, where
/// they were. One hunk, with all of its context.
pub fn whole(old: &str, new: &str) -> Hunk {
    let old = old.replace("\r\n", "\n");
    let new = new.replace("\r\n", "\n");
    let diff = TextDiff::from_lines(&old, &new);
    let number = |n: Option<usize>| n.and_then(|n| u32::try_from(n + 1).ok());
    let lines = diff
        .iter_all_changes()
        .map(|change| Line {
            kind: match change.tag() {
                ChangeTag::Equal => LineKind::Context,
                ChangeTag::Insert => LineKind::Added,
                ChangeTag::Delete => LineKind::Removed,
            },
            old: number(change.old_index()),
            new: number(change.new_index()),
            text: change.value().trim_end_matches('\n').to_string(),
        })
        .collect();
    Hunk { lines }
}

/// The hunks between two texts, ignoring how lines end, with the count of
/// lines added and removed.
pub fn hunks(old: &str, new: &str) -> (Vec<Hunk>, u32, u32) {
    let old = old.replace("\r\n", "\n");
    let new = new.replace("\r\n", "\n");
    let diff = TextDiff::from_lines(&old, &new);
    let (mut added, mut removed) = (0, 0);
    let mut out = Vec::new();
    for group in diff.grouped_ops(CONTEXT) {
        let mut lines = Vec::new();
        for op in group {
            for change in diff.iter_changes(&op) {
                let kind = match change.tag() {
                    ChangeTag::Equal => LineKind::Context,
                    ChangeTag::Insert => {
                        added += 1;
                        LineKind::Added
                    }
                    ChangeTag::Delete => {
                        removed += 1;
                        LineKind::Removed
                    }
                };
                let number = |n: Option<usize>| n.and_then(|n| u32::try_from(n + 1).ok());
                lines.push(Line {
                    kind,
                    old: number(change.old_index()),
                    new: number(change.new_index()),
                    text: change.value().trim_end_matches('\n').to_string(),
                });
            }
        }
        out.push(Hunk { lines });
    }
    (out, added, removed)
}

/// The most commits `patches` reads of one change: past them, the rest
/// count as new.
pub const MOST_PATCHES: usize = 400;

/// The repository a folder is in, as every worktree of it shares it: its
/// git folder, in full. None when it isn't in one.
pub fn repository(dir: &Path) -> Option<String> {
    let (repo, _) = open(dir).ok()?;
    let common = repo.common_dir();
    let common = std::fs::canonicalize(common).unwrap_or_else(|_| common.to_path_buf());
    Some(common.display().to_string())
}

/// A file's change as its patch: the lines it adds and takes out. A file
/// that isn't read, as a secret or an image, is its path and its status.
fn file_patch(f: &FileChange) -> kelve_core::covered::FilePatch {
    let mut added = Vec::new();
    let mut removed = Vec::new();
    for l in f.hunks.iter().flat_map(|h| &h.lines) {
        match l.kind {
            LineKind::Added => added.push(l.text.clone()),
            LineKind::Removed => removed.push(l.text.clone()),
            LineKind::Context => {}
        }
    }
    if f.skip.is_some() {
        added.push(format!("{:?} {:?}", f.status, f.skip));
    }
    if let Some(from) = &f.moved_from {
        removed.push(format!("moved from {from}"));
    }
    kelve_core::covered::FilePatch::new(&f.path, added, removed)
}

/// The commit a change's commits end at, and the one they start after, if
/// any.
type Range = (ObjectId, Option<ObjectId>);

/// Where a change's commits start, and whether what isn't committed is
/// part of it: none for a change with no commits of its own.
fn range_of(repo: &gix::Repository, which: &Which) -> Result<(Option<Range>, bool), GitError> {
    let head = repo.head_commit().ok().map(|c| c.id);
    Ok(match which {
        Which::Uncommitted => (None, true),
        Which::Since(base) | Which::Against(base) => {
            let head = head.ok_or_else(|| GitError::Unknown("HEAD".into()))?;
            let from = merge_base(repo, head, base)?;
            (Some((head, Some(from))), matches!(which, Which::Since(_)))
        }
        Which::Commit(spec) => {
            let c = commit(repo, spec)?;
            let parent = c.parent_ids().next().map(|p| p.detach());
            (Some((c.id, parent)), false)
        }
    })
}

/// A change by its patches (`core::covered`): each commit it holds that
/// isn't a merge, oldest first, with each file's patch, and what isn't
/// committed, file by file. What a merge brings is in the commits it
/// merges. At most `MOST_PATCHES` commits are read.
pub fn patches(
    dir: &Path,
    which: &Which,
    leave: &dyn Fn(&str) -> bool,
) -> Result<kelve_core::covered::Patches, GitError> {
    use kelve_core::covered::{CommitPatch, Patches};
    let (repo, root) = open(dir)?;
    let common = repo.common_dir();
    let common = std::fs::canonicalize(common).unwrap_or_else(|_| common.to_path_buf());
    let mut out = Patches {
        repo: common.display().to_string(),
        ..Default::default()
    };
    let (range, with_uncommitted) = range_of(&repo, which)?;
    if let Some((tip, from)) = range {
        let ids: Vec<ObjectId> = if matches!(which, Which::Commit(_)) {
            vec![tip]
        } else {
            let walk = repo
                .rev_walk([tip])
                .with_hidden(from)
                .all()
                .map_err(read_err)?;
            let mut ids = Vec::new();
            for info in walk {
                let info = info.map_err(read_err)?;
                if info.parent_ids.len() > 1 {
                    continue;
                }
                if ids.len() == MOST_PATCHES {
                    out.more = true;
                    break;
                }
                ids.push(info.id);
            }
            ids
        };
        for id in ids.into_iter().rev() {
            let c = repo.find_commit(id).map_err(read_err)?;
            let tree = c.tree_id().map_err(read_err)?.detach();
            let parent = match c.parent_ids().next() {
                Some(p) => Some(
                    repo.find_commit(p.detach())
                        .map_err(read_err)?
                        .tree_id()
                        .map_err(read_err)?
                        .detach(),
                ),
                None => None,
            };
            let subject = c
                .message_raw_sloppy()
                .lines()
                .next()
                .unwrap_or_default()
                .to_str_lossy()
                .trim()
                .to_string();
            let change = between(&repo, parent, Some(tree), String::new(), leave)?;
            out.commits.push(CommitPatch {
                id: id.to_string(),
                subject,
                files: change.files.iter().map(file_patch).collect(),
            });
        }
    }
    if with_uncommitted {
        let head_tree = repo
            .head_commit()
            .ok()
            .and_then(|c| c.tree_id().ok())
            .map(|id| id.detach());
        let change = uncommitted(&repo, &root, head_tree, leave, None)?;
        out.uncommitted = change.files.iter().map(file_patch).collect();
    }
    Ok(out)
}

/// A commit made since another, as `made_since` reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub id: String,
    /// When it was made, as its committer says, in ms since 1970.
    pub at: i64,
    /// Whether it merges others.
    pub merge: bool,
    /// Whether it's on the checked-out line, first parent after first
    /// parent: not one a merge brought in from elsewhere.
    pub on_line: bool,
    /// The files it changed, against its first parent.
    pub paths: Vec<String>,
}

/// The commits on what's checked out since `from`, newest first, at most
/// `MOST_PATCHES`: when each was made, and the files it changed.
pub fn made_since(dir: &Path, from: &str) -> Result<Vec<Made>, GitError> {
    made_between(dir, from, "HEAD")
}

/// The commits in `to` that aren't in `from`, newest first, at most
/// `MOST_PATCHES`: when each was made, and the files it changed.
pub fn made_between(dir: &Path, from: &str, to: &str) -> Result<Vec<Made>, GitError> {
    let (repo, _) = open(dir)?;
    let head = commit(&repo, to)?.id;
    let from = commit(&repo, from)?.id;
    // The line `to` is on, first parent after first parent, back to `from`.
    let mut line = HashSet::new();
    let mut at = Some(head);
    while let Some(id) = at.filter(|id| *id != from && line.len() < MOST_PATCHES) {
        line.insert(id);
        at = repo
            .find_commit(id)
            .ok()
            .and_then(|c| c.parent_ids().next().map(|p| p.detach()));
    }
    let walk = repo
        .rev_walk([head])
        .with_hidden([from])
        .all()
        .map_err(read_err)?;
    let mut out = Vec::new();
    for info in walk.take(MOST_PATCHES) {
        let info = info.map_err(read_err)?;
        let c = repo.find_commit(info.id).map_err(read_err)?;
        let at = c.time().map_err(read_err)?.seconds.saturating_mul(1000);
        let tree = c.tree_id().map_err(read_err)?.detach();
        let parent = match info.parent_ids.first() {
            Some(p) => Some(
                repo.find_commit(*p)
                    .map_err(read_err)?
                    .tree_id()
                    .map_err(read_err)?
                    .detach(),
            ),
            None => None,
        };
        let before = files_in(&repo, parent)?;
        let after = files_in(&repo, Some(tree))?;
        let paths = before
            .keys()
            .chain(after.keys())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|p| before.get(*p) != after.get(*p))
            .cloned()
            .collect();
        out.push(Made {
            id: info.id.to_string(),
            at,
            merge: info.parent_ids.len() > 1,
            on_line: line.contains(&info.id),
            paths,
        });
    }
    Ok(out)
}

/// A commit on the checked-out line, as a past task is read from it: the
/// work between its parent and it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recent {
    /// In full, as is its parent.
    pub id: String,
    pub parent: String,
    /// When it was made, as its committer says, in ms since 1970.
    pub at: i64,
    /// Its message's first line, and the rest.
    pub subject: String,
    pub body: String,
    /// The files it changed against its parent.
    pub paths: Vec<String>,
}

/// The latest commits on the checked-out line, first parent only, newest
/// first, at most `most` of the `look` read: each with one parent, so no
/// merge and not the first, with the files it changed.
pub fn recent_commits(dir: &Path, most: usize, look: usize) -> Result<Vec<Recent>, GitError> {
    let (repo, _) = open(dir)?;
    let Ok(head) = repo.head_commit() else {
        // No commits yet.
        return Ok(Vec::new());
    };
    let walk = head
        .ancestors()
        .first_parent_only()
        .all()
        .map_err(read_err)?;
    let mut out = Vec::new();
    for info in walk.take(look) {
        let Ok(info) = info else { break };
        let [parent] = info.parent_ids.as_slice() else {
            continue;
        };
        let c = repo.find_commit(info.id).map_err(read_err)?;
        let at = c.time().map_err(read_err)?.seconds.saturating_mul(1000);
        let tree = c.tree_id().map_err(read_err)?.detach();
        let before = repo
            .find_commit(*parent)
            .map_err(read_err)?
            .tree_id()
            .map_err(read_err)?
            .detach();
        let (before, after) = (files_in(&repo, Some(before))?, files_in(&repo, Some(tree))?);
        let paths: Vec<String> = before
            .keys()
            .chain(after.keys())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|p| before.get(*p) != after.get(*p))
            .cloned()
            .collect();
        let message = c.message_raw_sloppy().to_str_lossy().into_owned();
        let (subject, body) = message.split_once('\n').unwrap_or((&message, ""));
        out.push(Recent {
            id: info.id.to_string(),
            parent: parent.to_string(),
            at,
            subject: subject.trim().to_string(),
            body: body.trim().to_string(),
            paths,
        });
        if out.len() == most {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]
    use super::*;

    #[test]
    fn hunks_number_both_sides_and_keep_context() {
        let old = "a\nb\nc\nd\ne\nf\ng\nh\ni\n";
        let new = "a\nb\nc\nD\ne\nf\ng\nh\ni\nj\n";
        let (hunks, added, removed) = hunks(old, new);
        assert_eq!((added, removed), (2, 1));
        assert_eq!(
            hunks.len(),
            1,
            "changes this close share a hunk, as in git: {hunks:#?}"
        );
        let first = &hunks[0].lines;
        assert_eq!(
            first[0],
            Line {
                kind: LineKind::Context,
                old: Some(1),
                new: Some(1),
                text: "a".into()
            }
        );
        assert!(
            first
                .iter()
                .any(|l| l.kind == LineKind::Removed && l.text == "d" && l.old == Some(4))
        );
        assert!(
            first
                .iter()
                .any(|l| l.kind == LineKind::Added && l.text == "D" && l.new == Some(4))
        );
        // Line endings alone are no change.
        assert!(super::hunks("a\r\nb\r\n", "a\nb\n").0.is_empty());
    }

    #[test]
    fn a_secret_file_changes_without_being_read() {
        let c = file_change(".env", Some(b"KEY=a"), Some(b"KEY=b"));
        assert_eq!(c.skip, Some(Skip::Secret));
        assert!(c.hunks.is_empty());
        let c = file_change("a.rs", None, Some(b"fn a() {}\n"));
        assert_eq!((c.status, c.added), (Status::Added, 1));
        assert_eq!(c.after.as_deref(), Some("fn a() {}\n"));
    }

    /// Runs git for a test's fixture, never kelve: with no global or system
    /// configuration, and a fixed author.
    fn git(dir: &Path, args: &[&str]) {
        let ran = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.com",
                "-c",
                "commit.gpgsign=false",
                // A commit starts git's maintenance in the background, which
                // makes and removes a lock in .git while a test reads it.
                "-c",
                "maintenance.auto=false",
            ])
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .expect("git runs");
        assert!(
            ran.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }

    fn repo() -> PathBuf {
        let dir = crate::tests::folder(&[
            ("src/ledger.rs", "fn reserve() {}\n\nfn settle() {}\n"),
            ("src/main.rs", "fn main() {}\n"),
            ("README.md", "# Ledger\n"),
            (".gitignore", "target/\n"),
        ]);
        git(&dir, &["init", "-q", "-b", "main"]);
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "Start the ledger"]);
        dir
    }

    #[test]
    fn recent_commits_are_read_newest_first_with_their_parent_and_files() {
        let dir = repo();
        let (first, _) = head(&dir, "HEAD").unwrap();
        std::fs::write(dir.join("src/ledger.rs"), "fn reserve() {}\n").unwrap();
        git(
            &dir,
            &[
                "commit",
                "-qam",
                "ledger: settle goes\n\nIt was never called.",
            ],
        );
        let got = recent_commits(&dir, 10, 50).unwrap();
        // The first commit has no parent, so it's no past task.
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].parent, first);
        assert_eq!(got[0].subject, "ledger: settle goes");
        assert_eq!(got[0].body, "It was never called.");
        assert_eq!(got[0].paths, ["src/ledger.rs"]);
        assert_eq!(head(&dir, "HEAD").unwrap().0, got[0].id);
    }

    #[test]
    fn files_at_a_commit_as_they_were_then_with_secrets_left_out() {
        let dir = repo();
        let (first, _) = head(&dir, "HEAD").unwrap();
        std::fs::write(dir.join("src/ledger.rs"), "fn changed_later() {}\n").unwrap();
        std::fs::write(dir.join(".env"), "KEY=abc\n").unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "Later"]);
        let at = files_at(&dir, &first, 100, 1_000_000).unwrap();
        assert!(!at.more);
        let ledger = at.files.iter().find(|(p, _)| p == "src/ledger.rs").unwrap();
        assert_eq!(
            ledger.1.as_deref(),
            Some("fn reserve() {}\n\nfn settle() {}\n")
        );
        assert!(
            !at.files.iter().any(|(p, _)| p == ".env"),
            "it wasn't there then"
        );
        let now = files_at(&dir, "HEAD", 100, 1_000_000).unwrap();
        assert_eq!(
            now.files
                .iter()
                .find(|(p, _)| p == ".env")
                .map(|f| f.1.is_none()),
            Some(true)
        );
        assert_eq!(
            file_at(&dir, &first, "src/main.rs").unwrap().as_deref(),
            Some("fn main() {}\n")
        );
        assert_eq!(file_at(&dir, &first, "src/gone.rs").unwrap(), None);
        assert_eq!(file_at(&dir, "HEAD", ".env").unwrap(), None);
        // Past what it reads, the rest is listed with no text.
        let few = files_at(&dir, &first, 100, 10).unwrap();
        assert!(few.more);
        assert_eq!(few.files.len(), 4);
        assert!(files_at(&dir, "no-such-commit", 100, 10).is_err());
    }

    #[test]
    fn a_commit_merged_or_cherry_picked_has_the_same_patches_and_a_worktree_the_same_repository() {
        let dir = repo();
        git(&dir, &["checkout", "-q", "-b", "fix"]);
        std::fs::write(
            dir.join("src/ledger.rs"),
            "fn reserve() { hold() }\n\nfn settle() {}\n",
        )
        .unwrap();
        git(&dir, &["commit", "-qam", "Hold on reserve"]);
        std::fs::write(dir.join("src/main.rs"), "fn main() { run() }\n").unwrap();
        let fix = patches(&dir, &Which::Since("main".into()), &|_| false).unwrap();
        assert_eq!(fix.commits.len(), 1);
        assert_eq!(fix.commits[0].subject, "Hold on reserve");
        assert_eq!(
            fix.commits[0].files[0].added,
            vec!["fn reserve() { hold() }"]
        );
        assert_eq!(
            fix.uncommitted.len(),
            1,
            "what isn't committed is part of it"
        );
        git(&dir, &["checkout", "-q", "src/main.rs"]);
        // Picked onto main past another commit: another id, the same patch.
        git(&dir, &["checkout", "-q", "main"]);
        std::fs::write(dir.join("README.md"), "# Ledger\n\nMoney in, money out.\n").unwrap();
        git(&dir, &["commit", "-qam", "Say what it is"]);
        git(&dir, &["cherry-pick", "fix"]);
        let picked = patches(&dir, &Which::Commit("HEAD".into()), &|_| false).unwrap();
        assert_ne!(picked.commits[0].id, fix.commits[0].id);
        assert_eq!(picked.commits[0].files, fix.commits[0].files);
        // A merge is read as the commits it merges, never as one of its own.
        git(&dir, &["checkout", "-q", "-b", "both", "HEAD~1"]);
        git(&dir, &["merge", "-q", "--no-edit", "fix"]);
        let both = patches(&dir, &Which::Against("main~2".into()), &|_| false).unwrap();
        let mut subjects: Vec<&str> = both.commits.iter().map(|c| c.subject.as_str()).collect();
        subjects.sort_unstable();
        assert_eq!(subjects, vec!["Hold on reserve", "Say what it is"]);
        let made = made_since(&dir, "main~2").unwrap();
        assert_eq!(made.len(), 3);
        assert_eq!(made.iter().filter(|m| m.merge).count(), 1);
        // What the merge brought in isn't on the line checked out.
        let brought: Vec<&Made> = made.iter().filter(|m| !m.on_line).collect();
        assert_eq!(brought.len(), 1);
        assert!(!brought[0].merge);
        // Between two points, as a later handover's head is read.
        assert_eq!(made_between(&dir, "main~2", "HEAD").unwrap(), made);
        assert!(
            made.iter()
                .any(|m| !m.merge && m.paths == vec!["README.md".to_string()])
        );
        // Every worktree of a repository is that repository.
        let tree = dir.with_extension("tree");
        git(
            &dir,
            &["worktree", "add", "-q", tree.to_str().unwrap(), "fix"],
        );
        assert_eq!(repository(&tree), repository(&dir));
        assert!(repository(&dir).unwrap().ends_with(".git"));
        std::fs::remove_dir_all(&tree).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn written_since_finds_files_written_after_a_moment_that_git_sees_changed() {
        let dir = repo();
        let ms = |t: std::time::SystemTime| {
            t.duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
        };
        // Written before the moment: not since, whatever git says of it.
        std::fs::write(dir.join("README.md"), "# Ledger, changed before\n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let moment = ms(std::time::SystemTime::now());
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("src/ledger.rs"), "fn reserve() { todo!() }\n").unwrap();
        std::fs::write(dir.join("src/new.rs"), "fn new() {}\n").unwrap();
        // Written again as it was committed, ignored, or a lockfile: none.
        std::fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::write(dir.join("target/out.rs"), "fn out() {}\n").unwrap();
        std::fs::write(dir.join("Cargo.lock"), "# lock\n").unwrap();
        let found = written_since(&dir, moment).unwrap();
        assert!(!found.more);
        let root = std::fs::canonicalize(&dir).unwrap();
        let rel: Vec<String> = found
            .files
            .iter()
            .map(|p| {
                std::fs::canonicalize(p)
                    .unwrap()
                    .strip_prefix(&root)
                    .unwrap()
                    .display()
                    .to_string()
                    // As written on every platform: `src\new.rs` on Windows.
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(rel, ["src/ledger.rs", "src/new.rs"]);
        // From a folder inside it, as kelve may have opened it.
        let inside = written_since(&dir.join("src"), moment).unwrap();
        assert_eq!(
            inside.files,
            [dir.join("src/ledger.rs"), dir.join("src/new.rs")]
        );
    }

    #[test]
    fn written_since_in_a_folder_that_isnt_a_repository_is_every_file_written_since() {
        let dir = crate::tests::folder(&[
            ("notes.md", "# Notes\n"),
            ("drafts/a.py", "print(1)\n"),
            (".gitignore", "out/\n"),
        ]);
        std::thread::sleep(std::time::Duration::from_millis(20));
        let moment = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("drafts/a.py"), "print(2)\n").unwrap();
        std::fs::create_dir_all(dir.join("out")).unwrap();
        std::fs::write(dir.join("out/b.py"), "print(3)\n").unwrap();
        let found = written_since(&dir, moment).unwrap();
        let names: Vec<String> = found
            .files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            ["a.py"],
            "what's ignored is left out, as kelve walks"
        );
        assert!(!found.more);
    }

    #[test]
    fn history_finds_the_commits_that_changed_a_file_or_a_folder() {
        let dir = repo();
        std::fs::write(dir.join("src/ledger.rs"), "fn reserve() {}\n").unwrap();
        git(
            &dir,
            &["commit", "-q", "-am", "Drop settle\n\nNothing calls it."],
        );
        std::fs::write(dir.join("README.md"), "# Ledger, again\n").unwrap();
        git(&dir, &["commit", "-q", "-am", "Say what it is"]);

        let file = history(&dir, "src/ledger.rs", 10).unwrap();
        let said: Vec<&str> = file.iter().map(|c| c.subject.as_str()).collect();
        assert_eq!(said, ["Drop settle", "Start the ledger"]);
        assert_eq!(file[0].body, "Nothing calls it.");
        assert_eq!(file[0].id.len(), 7);
        let folder = history(&dir, "src", 10).unwrap();
        assert_eq!(folder.len(), 2);
        assert_eq!(history(&dir, "", 1).unwrap()[0].subject, "Say what it is");
        // From a folder inside the repository, its paths are its own.
        assert_eq!(history(&dir.join("src"), "ledger.rs", 10).unwrap().len(), 2);
        assert!(history(&dir, "nowhere.rs", 10).unwrap().is_empty());
    }

    /// Every file under `.git`, with its bytes, to show nothing wrote there.
    fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk_into(at: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for entry in std::fs::read_dir(at).expect("readable").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk_into(&path, out);
                } else {
                    out.insert(path.clone(), std::fs::read(&path).expect("readable"));
                }
            }
        }
        let mut out = BTreeMap::new();
        walk_into(&dir.join(".git"), &mut out);
        out
    }

    fn paths(c: &Change) -> Vec<(&str, Status)> {
        c.files
            .iter()
            .map(|f| (f.path.as_str(), f.status))
            .collect()
    }

    #[test]
    fn a_file_moved_is_one_file_changed_against_where_it_was() {
        let dir = repo();
        std::fs::create_dir_all(dir.join("src/books")).unwrap();
        // Moved as it was, and moved with a line changed.
        std::fs::rename(dir.join("src/main.rs"), dir.join("src/start.rs")).unwrap();
        std::fs::remove_file(dir.join("src/ledger.rs")).unwrap();
        std::fs::write(
            dir.join("src/books/ledger.rs"),
            "fn reserve() {}\n\nfn settle(cost: f64) {}\n",
        )
        .unwrap();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "Move the books"]);
        for which in [Which::Commit("HEAD".into()), Which::Uncommitted] {
            let c = change(&dir, &which).expect("read");
            if which == Which::Uncommitted {
                assert!(c.files.is_empty(), "nothing left uncommitted");
                continue;
            }
            assert_eq!(
                paths(&c),
                [
                    ("src/books/ledger.rs", Status::Modified),
                    ("src/start.rs", Status::Modified),
                ]
            );
            let ledger = &c.files[0];
            assert_eq!(ledger.moved_from.as_deref(), Some("src/ledger.rs"));
            assert_eq!((ledger.added, ledger.removed), (1, 1));
            assert_eq!(c.files[1].moved_from.as_deref(), Some("src/main.rs"));
            assert_eq!((c.files[1].added, c.files[1].removed), (0, 0));
        }
    }

    #[test]
    fn uncommitted_work_includes_new_files_and_leaves_ignored_ones_out() {
        let dir = repo();
        std::fs::write(
            dir.join("src/ledger.rs"),
            "fn reserve() {}\n\nfn settle(cost: f64) {}\n",
        )
        .unwrap();
        std::fs::write(dir.join("src/price.rs"), "fn most() {}\n").unwrap();
        std::fs::remove_file(dir.join("README.md")).unwrap();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::write(dir.join("target/out.rs"), "fn built() {}\n").unwrap();
        std::fs::write(dir.join(".env"), "KEY=abc\n").unwrap();
        let before = snapshot(&dir);
        let c = change(&dir, &Which::Uncommitted).expect("read");
        assert_eq!(c.title, "Uncommitted changes");
        assert_eq!(
            paths(&c),
            [
                (".env", Status::Added),
                ("README.md", Status::Deleted),
                ("src/ledger.rs", Status::Modified),
                ("src/price.rs", Status::Added),
            ]
        );
        assert_eq!(c.files[0].skip, Some(Skip::Secret), "listed, never read");
        let ledger = &c.files[2];
        assert_eq!((ledger.added, ledger.removed), (1, 1));
        assert!(
            ledger
                .after
                .as_deref()
                .is_some_and(|t| t.contains("settle(cost"))
        );
        // Read from a subfolder, it's the same repo.
        assert_eq!(
            paths(&change(&dir.join("src"), &Which::Uncommitted).expect("read")),
            paths(&c)
        );
        assert_eq!(snapshot(&dir), before, "nothing in .git changed");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Every file and folder in `dir`, git's own too, as written a minute
    /// ago: nothing in it is too new to tell from a write after it.
    fn age(dir: &Path) {
        let then = SystemTime::now() - Duration::from_secs(60);
        let mut at = vec![dir.to_path_buf()];
        while let Some(path) = at.pop() {
            if path.is_dir() {
                at.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
            }
            touchable(&path).set_modified(then).unwrap();
        }
    }

    /// A file or folder opened so its times can be set.
    #[cfg(not(windows))]
    fn touchable(path: &Path) -> std::fs::File {
        std::fs::File::open(path).unwrap()
    }

    /// A file or folder opened so its times can be set: on Windows, that
    /// takes asking for it, and a folder opens only with backup semantics.
    #[cfg(windows)]
    fn touchable(path: &Path) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        std::fs::File::options()
            .access_mode(FILE_WRITE_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
            .unwrap()
    }

    /// A change read with its stamp, once nothing's too new: the stamp holds.
    fn stamped(dir: &Path, which: &Which) -> Stamp {
        age(dir);
        let (_, stamp) = change_stamped(dir, which, &|p| p.starts_with(".kelve/")).expect("read");
        assert!(stamp.holds(), "nothing changed");
        stamp
    }

    #[test]
    fn a_stamp_holds_until_work_not_committed_moves_on() {
        let dir = repo();
        git(&dir, &["checkout", "-q", "-b", "agent/fix"]);
        std::fs::write(dir.join("src/main.rs"), "fn main() { retry(); }\n").unwrap();
        std::fs::create_dir_all(dir.join("empty")).unwrap();
        for which in [Which::Uncommitted, Which::Since("main".into())] {
            // A file the change has, written again.
            let stamp = stamped(&dir, &which);
            std::fs::write(dir.join("src/main.rs"), "fn main() { again(); }\n").unwrap();
            assert!(!stamp.holds(), "{which:?}: a changed file written");
            // A file it doesn't have yet, changed.
            let stamp = stamped(&dir, &which);
            std::fs::write(dir.join("src/ledger.rs"), "fn reserve() {}\n").unwrap();
            assert!(!stamp.holds(), "{which:?}: an unchanged file written");
            // A file added, in a folder it has, one with nothing in it, and one new.
            for added in ["src/new.rs", "empty/new.rs", "brand/new/new.rs"] {
                let stamp = stamped(&dir, &which);
                std::fs::create_dir_all(dir.join(added).parent().unwrap()).unwrap();
                std::fs::write(dir.join(added), "fn new() {}\n").unwrap();
                assert!(!stamp.holds(), "{which:?}: {added} added");
            }
            // A file taken out.
            let stamp = stamped(&dir, &which);
            std::fs::remove_file(dir.join("README.md")).unwrap();
            assert!(!stamp.holds(), "{which:?}: a file taken out");
            // A commit.
            let stamp = stamped(&dir, &which);
            git(&dir, &["add", "."]);
            git(&dir, &["commit", "-q", "-m", "More"]);
            assert!(!stamp.holds(), "{which:?}: a commit made");
            // Ignored files, and paths it leaves out, aren't part of it.
            std::fs::create_dir_all(dir.join("target")).unwrap();
            std::fs::create_dir_all(dir.join(".kelve/read")).unwrap();
            let stamp = stamped(&dir, &which);
            std::fs::write(dir.join("target/out.rs"), "fn built() {}\n").unwrap();
            std::fs::write(dir.join(".kelve/read/a.json"), "{}\n").unwrap();
            assert!(stamp.holds(), "{which:?}: only what it leaves out written");
            std::fs::write(dir.join("README.md"), "# Ledger\n").unwrap();
        }
        // Written just now, a file could be written again unseen: it's read again.
        std::fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
        let (_, stamp) = change_stamped(&dir, &Which::Uncommitted, &|_| false).expect("read");
        assert!(!stamp.holds(), "too new to tell");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_stamp_on_commits_holds_until_they_move_on() {
        let dir = repo();
        git(&dir, &["checkout", "-q", "-b", "agent/fix"]);
        std::fs::write(dir.join("src/retry.rs"), "fn retry() {}\n").unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "Retry with jitter"]);
        let against = Which::Against("main".into());
        let one = Which::Commit("HEAD".into());
        // Work not committed isn't part of either.
        let stamps = [stamped(&dir, &against), stamped(&dir, &one)];
        std::fs::write(dir.join("src/main.rs"), "fn main() { retry(); }\n").unwrap();
        assert!(stamps.iter().all(Stamp::holds), "nothing committed");
        // A commit on the branch, or on what it's against.
        git(&dir, &["commit", "-q", "-am", "Call it"]);
        assert!(stamps.iter().all(|s| !s.holds()), "a commit on the branch");
        let stamp = stamped(&dir, &against);
        git(&dir, &["checkout", "-q", "main"]);
        git(&dir, &["checkout", "-q", "-b", "other"]);
        assert!(!stamp.holds(), "another branch checked out");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_worktree_is_read_since_its_base_committed_or_not_with_its_commits() {
        let dir = repo();
        git(&dir, &["checkout", "-q", "-b", "agent/fix"]);
        std::fs::write(dir.join("src/retry.rs"), "fn retry() {}\n").unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "Retry with jitter"]);
        // Still working: a change not committed yet.
        std::fs::write(dir.join("src/main.rs"), "fn main() { retry(); }\n").unwrap();
        let c = change(&dir, &Which::Since("main".into())).expect("read");
        assert_eq!(c.title, "agent/fix since main");
        assert_eq!(
            paths(&c),
            [
                ("src/main.rs", Status::Modified),
                ("src/retry.rs", Status::Added)
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_branch_is_read_against_where_it_left_and_a_commit_against_its_parent() {
        let dir = repo();
        git(&dir, &["checkout", "-q", "-b", "agent"]);
        std::fs::write(dir.join("src/price.rs"), "fn most() {}\n").unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "Add prices"]);
        // main moves on too, which the branch didn't change.
        git(&dir, &["checkout", "-q", "main"]);
        std::fs::write(dir.join("src/main.rs"), "fn main() { run() }\n").unwrap();
        git(&dir, &["commit", "-q", "-am", "Run"]);
        git(&dir, &["checkout", "-q", "agent"]);
        let c = change(&dir, &Which::Against("main".into())).expect("read");
        assert_eq!(c.title, "agent against main");
        assert_eq!(paths(&c), [("src/price.rs", Status::Added)]);
        let c = change(&dir, &Which::Commit("HEAD".into())).expect("read");
        assert!(c.title.starts_with("Add prices ("), "{}", c.title);
        assert_eq!(paths(&c), [("src/price.rs", Status::Added)]);
        // The first commit has no parent: everything in it is new.
        let c = change(&dir, &Which::Commit("main~1".into())).expect("read");
        assert_eq!(c.files.len(), 4);
        assert!(matches!(
            change(&dir, &Which::Against("nowhere".into())),
            Err(GitError::Unknown(_))
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A repo whose local main is at its first commit, with a remote, and a
    /// second commit, merged elsewhere, that only `ahead` is at.
    fn with_a_remote(ahead: &str) -> PathBuf {
        let dir = repo();
        git(
            &dir,
            &["remote", "add", "origin", "https://example.com/ledger.git"],
        );
        git(&dir, &["update-ref", "refs/remotes/origin/main", "main"]);
        std::fs::write(dir.join("src/main.rs"), "fn main() { run() }\n").unwrap();
        git(&dir, &["commit", "-q", "-am", "Run"]);
        git(&dir, &["update-ref", ahead, "HEAD"]);
        if ahead != "refs/heads/main" {
            git(&dir, &["reset", "-q", "--hard", "HEAD~1"]);
        }
        // The agent's work, from the second commit.
        git(&dir, &["checkout", "-q", "-b", "agent", ahead]);
        std::fs::write(dir.join("src/retry.rs"), "fn retry() {}\n").unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "Retry"]);
        dir
    }

    #[test]
    fn a_branch_from_a_fetched_main_is_read_from_where_it_left_that_not_a_stale_local_one() {
        let dir = with_a_remote("refs/remotes/origin/main");
        let ours = [("src/retry.rs", Status::Added)];
        let c = change(&dir, &Which::Against("main".into())).expect("read");
        assert_eq!(c.title, "agent against main");
        assert_eq!(paths(&c), ours);
        let c = change(&dir, &Which::Since("main".into())).expect("read");
        assert_eq!(c.title, "agent since main");
        assert_eq!(paths(&c), ours);
        // Fetching again can move where it left: it's read again.
        let stamp = stamped(&dir, &Which::Against("main".into()));
        git(&dir, &["update-ref", "refs/remotes/origin/main", "agent"]);
        assert!(!stamp.holds(), "origin/main moved on");
        // A branch's upstream, as configured, comes before origin's.
        git(
            &dir,
            &["remote", "add", "fork", "https://example.com/fork.git"],
        );
        git(&dir, &["update-ref", "refs/remotes/fork/main", "agent~1"]);
        git(&dir, &["update-ref", "refs/remotes/origin/main", "main"]);
        git(&dir, &["config", "branch.main.remote", "fork"]);
        git(&dir, &["config", "branch.main.merge", "refs/heads/main"]);
        let c = change(&dir, &Which::Against("main".into())).expect("read");
        assert_eq!(paths(&c), ours);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_local_main_ahead_of_its_remote_is_read_from_and_any_other_base_as_given() {
        let dir = with_a_remote("refs/heads/main");
        let c = change(&dir, &Which::Against("main".into())).expect("read");
        assert_eq!(paths(&c), [("src/retry.rs", Status::Added)]);
        // origin/main, a tag or a commit, each at the first commit.
        git(&dir, &["tag", "v1", "main~1"]);
        let first = head(&dir, "main~1").expect("a commit").0;
        for base in ["origin/main", "v1", first.as_str()] {
            let c = change(&dir, &Which::Against(base.into())).expect("read");
            assert_eq!(
                paths(&c),
                [
                    ("src/main.rs", Status::Modified),
                    ("src/retry.rs", Status::Added)
                ],
                "{base}"
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn outside_a_repo_says_so() {
        let dir = crate::tests::folder(&[("a.rs", "fn a() {}\n")]);
        assert_eq!(change(&dir, &Which::Uncommitted), Err(GitError::NotARepo));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod blob_ids {
    #[test]
    fn a_files_blob_id_is_gits() {
        // `printf 'hello\n' | git hash-object --stdin`
        assert_eq!(
            super::blob_id(b"hello\n").as_deref(),
            Some("ce013625030ba8dba906f756967f9e9ca394464a")
        );
    }
}
