//! Work the person's agent did before kelve, for a first debrief now rather
//! than at its next handover (docs/skills.md). Looked for in the folder the
//! agent opened kelve from, the folders its hook saw it work in, and those
//! Claude Code's own list of projects names, from git's own files, running
//! nothing: what isn't committed yet, or the latest commits, as many as make
//! a piece read in a few minutes. Never a whole branch against its base: a
//! first debrief is a small, real piece of work, not days of it. The first
//! question starts by itself, of the latest work in a language kelve can
//! score, wherever it was (`first_run`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

use chrono::{DateTime, Utc};
use kelve_engine::git::{self, Change, Which};
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// The most commits read as one piece of work: the latest, from the one
/// checked out back.
const COMMITS: usize = 5;
/// The most lines the latest commits change, read as one piece: a few
/// minutes' reading. The latest commit alone is offered however big.
const BITE: u32 = 400;
/// The folders looked in of those the agent opened kelve from or its hook
/// saw.
const FOLDERS: i64 = 3;
/// The folders looked in of those Claude Code worked in lately.
const CLAUDE_FOLDERS: usize = 5;
/// The most pieces of work listed.
const MOST: usize = 6;
/// The repositories looked in of those near the folders kelve knows: beside
/// and under them, worked in lately.
const NEARBY: usize = 5;
/// How far below a known folder's parent a repository is looked for: one
/// folder of projects in another, as `~/projects/kelve-v2/kelve`.
const NEARBY_DEPTH: usize = 2;
/// The most folders looked at, looking nearby: a big folder of projects
/// stays quick.
const NEARBY_FOLDERS: usize = 200;
/// How lately a nearby repository must have been worked in (ms): a fortnight.
const NEARBY_MS: i64 = 14 * 24 * 60 * 60 * 1000;
/// How long what was found in a folder holds before it's read again (ms).
const HOLDS_MS: i64 = 60_000;

/// A piece of earlier work, as found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub root: PathBuf,
    /// The project, by its folder's name: "fetch".
    pub project: String,
    pub which: Which,
    /// What it did: the commit's subject, or what isn't committed yet.
    pub title: String,
    pub files: usize,
    /// When it was done (ms).
    pub at: i64,
    /// How many commits it is: none for what isn't committed yet.
    pub commits: usize,
    /// The kind of work it's mostly in, by the lines it changed: what its
    /// first skill would be.
    pub kind: Option<kelve_core::skills::work::WorkKind>,
    /// The language most of its lines are in, as a sentence names it:
    /// "Nix" is none kelve knows, "shell". None when kelve can't tell.
    pub language: Option<String>,
}

impl Found {
    /// How it's named between kelve and the page: the change, as `open`
    /// takes its words, and the folder.
    pub fn key(&self) -> String {
        format!("{}\n{}", words(&self.which), self.root.display())
    }

    /// What it is, in a line under its title.
    pub fn sub(&self) -> String {
        let files = if self.files == 1 {
            "1 file".to_string()
        } else {
            format!("{} files", self.files)
        };
        match self.commits {
            0 => format!("Not committed yet, {files}"),
            1 => format!("The latest commit, {files}"),
            n => format!("The latest {n} commits, {files}"),
        }
    }
}

/// A change as `open` and the reader take its words.
fn words(which: &Which) -> String {
    match which {
        Which::Uncommitted => "uncommitted".into(),
        Which::Against(base) => format!("against {base}"),
        Which::Since(base) => format!("since {base}"),
        Which::Commit(id) => format!("commit {id}"),
    }
}

/// How many lines a change changed, in the files that are read.
fn lines(change: &Change) -> u32 {
    change
        .files
        .iter()
        .filter(|f| f.skip.is_none())
        .map(|f| f.added + f.removed)
        .sum()
}

/// The files a change reads, with the lines each changed.
fn changed_lines(change: &Change) -> impl Iterator<Item = (&str, u32)> {
    change
        .files
        .iter()
        .filter(|f| f.skip.is_none())
        .map(|f| (f.path.as_str(), f.added + f.removed))
}

/// The kind of work a change is mostly in, by its lines.
fn kind_of(change: &Change) -> Option<kelve_core::skills::work::WorkKind> {
    kelve_core::skills::work::dominant(changed_lines(change))
}

/// The language most of a change's lines are in, as a sentence names it.
fn language_of(change: &Change) -> Option<String> {
    let mut lines: Vec<(&str, u32)> = Vec::new();
    for (path, n) in changed_lines(change) {
        let Some(lang) = kelve_core::code::language(path) else {
            continue;
        };
        match lines.iter_mut().find(|(l, _)| *l == lang) {
            Some((_, total)) => *total += n,
            None => lines.push((lang, n)),
        }
    }
    // Its code first, as with its kind: settings and docs only with no code.
    let aside = |l: &str| matches!(l, "markdown" | "json" | "yaml" | "ini" | "properties");
    let most = |code: bool| {
        lines
            .iter()
            .filter(|(l, _)| aside(l) != code)
            .max_by_key(|(l, n)| (*n, std::cmp::Reverse(*l)))
            .map(|(l, _)| kelve_core::code::named(l))
    };
    most(true).or_else(|| most(false))
}

/// Enough changed to have choices in it, as a debrief's due is judged.
fn big_enough(change: &Change) -> bool {
    lines(change) > kelve_core::due::LINES
}

/// The latest time a file in a change was written: when work not yet
/// committed was done.
fn written_at(root: &Path, change: &Change) -> Option<i64> {
    change
        .files
        .iter()
        .filter_map(|f| std::fs::metadata(root.join(&f.path)).ok()?.modified().ok())
        .max()
        .map(|t| DateTime::<Utc>::from(t).timestamp_millis())
}

/// A repository's project, by its folder's name: a worktree's is the
/// checkout it was made from, not the worktree's own folder.
fn project_of(root: &Path) -> String {
    let main = git::repository(root)
        .map(PathBuf::from)
        .filter(|common| common.file_name().is_some_and(|n| n == ".git"))
        .and_then(|common| common.parent().map(Path::to_path_buf));
    main.as_deref()
        .unwrap_or(root)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The earlier work in the repository a folder is in, latest first: what
/// isn't committed yet, then the latest commits on the line checked out, as
/// many as stay a few minutes' reading. Only what's big enough to have
/// choices in it. However old: the offer says when it was done.
pub fn in_folder(dir: &Path, now: i64) -> Vec<Found> {
    let Some(root) = git::root_of(dir) else {
        return Vec::new();
    };
    let project = project_of(&root);
    let found = |which: Which, title: String, change: &Change, at: i64, commits: usize| Found {
        root: root.clone(),
        project: project.clone(),
        which,
        title,
        files: change.files.len(),
        at,
        commits,
        kind: kind_of(change),
        language: language_of(change),
    };
    let mut out = Vec::new();
    if let Ok(change) = git::change(&root, &Which::Uncommitted)
        && big_enough(&change)
    {
        let at = written_at(&root, &change).unwrap_or(now);
        out.push(found(
            Which::Uncommitted,
            "What isn’t committed yet".into(),
            &change,
            at,
            0,
        ));
    }
    // The latest commits, back to a merge, which would bring a whole
    // branch with it.
    let latest: Vec<git::Commit> = git::history(&root, "", COMMITS)
        .unwrap_or_default()
        .into_iter()
        .take_while(|c| !c.subject.starts_with("Merge "))
        .collect();
    let Some((newest, at)) = latest
        .first()
        .and_then(|c| Some((c, git::head(&root, &c.id)?.1)))
    else {
        return out;
    };
    // The most of them that stay a bite, and at least the latest.
    let mut piece: Option<(Which, Change, usize)> = None;
    for n in 1..=latest.len() {
        let which = if n == 1 {
            Which::Commit(newest.id.clone())
        } else {
            match git::head(&root, &format!("{}^", latest[n - 1].id)) {
                Some((parent, _)) => Which::Against(parent),
                None => break,
            }
        };
        let Ok(change) = git::change(&root, &which) else {
            break;
        };
        if n > 1 && lines(&change) > BITE {
            break;
        }
        piece = Some((which, change, n));
    }
    if let Some((which, change, n)) = piece.filter(|(_, c, _)| big_enough(c)) {
        out.push(found(which, newest.subject.clone(), &change, at, n));
    }
    out
}

/// What was found in each folder, with when it was looked for (ms).
type Lately = HashMap<PathBuf, (i64, Vec<Found>)>;

/// What was found lately, by folder: home asks often, and reading commits
/// isn't free.
static FOUND: LazyLock<Mutex<Lately>> = LazyLock::new(|| Mutex::new(HashMap::new()));

async fn in_folder_lately(dir: PathBuf, now: i64) -> Vec<Found> {
    if let Ok(found) = FOUND.lock()
        && let Some((at, f)) = found.get(&dir)
        && now - at < HOLDS_MS
    {
        return f.clone();
    }
    let at = dir.clone();
    let f = tokio::task::spawn_blocking(move || in_folder(&at, now))
        .await
        .unwrap_or_default();
    if let Ok(mut found) = FOUND.lock() {
        found.insert(dir, (now, f.clone()));
    }
    f
}

/// A folder's name as Claude Code writes it into the name of its own folder
/// for a project: every character but an ASCII letter or digit as `-`, one
/// for each UTF-16 unit, as its JavaScript does.
fn claude_name(name: &str) -> String {
    name.chars()
        .flat_map(|c| {
            let n = if c.is_ascii_alphanumeric() {
                0
            } else {
                c.len_utf16()
            };
            std::iter::repeat_n('-', n).chain((n == 0).then_some(c))
        })
        .collect()
}

/// The folder a project in Claude Code's list is, from its folder's name:
/// the project's path with `/`, `.` and more written as `-`, so each `-`
/// may be any of them, and the folders on disk say which. None when no
/// folder fits, as when it's been deleted, or its name was too long to
/// keep whole.
pub fn claude_folder(name: &str) -> Option<PathBuf> {
    let rest = name.strip_prefix('-')?;
    folder_under(Path::new("/"), rest, 0)
}

/// The folder under `dir` whose path from it, named as Claude Code names
/// it, is `rest`: a whole match before a folder to look in.
fn folder_under(dir: &Path, rest: &str, depth: usize) -> Option<PathBuf> {
    if rest.is_empty() || depth > 64 {
        return None;
    }
    let mut deeper = Vec::new();
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let named = claude_name(&name);
        let path = entry.path();
        if rest == named {
            if path.is_dir() {
                return Some(path);
            }
        } else if let Some(after) = rest.strip_prefix(&named).and_then(|r| r.strip_prefix('-'))
            && path.is_dir()
        {
            deeper.push((path, after.to_string()));
        }
    }
    deeper
        .into_iter()
        .find_map(|(path, after)| folder_under(&path, &after, depth + 1))
}

/// The repositories Claude Code worked in lately, the latest first, at most
/// `most`: from its own list of projects (`projects/` in its folder), by
/// each one's name and when it last changed, as a session began there,
/// never what's in it. Not by when what's in it changed: that can be
/// many transcripts touched at once, long after. A worktree is a
/// repository of its own; a folder that's gone, or isn't in a repository,
/// is passed over.
pub fn claude_worked_in(claude_dir: &Path, most: usize) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(claude_dir.join("projects")) else {
        return Vec::new();
    };
    let mut named: Vec<(SystemTime, String)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            Some((e.metadata().ok()?.modified().ok()?, name))
        })
        .collect();
    named.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut out: Vec<PathBuf> = Vec::new();
    for (_, name) in named {
        if out.len() >= most {
            break;
        }
        if let Some(root) = claude_folder(&name).and_then(|dir| git::root_of(&dir))
            && !out.contains(&root)
        {
            out.push(root);
        }
    }
    out
}

/// When work was last done in a repository (ms): its last commit, or
/// something staged since, from git's own files, running nothing.
fn last_worked(root: &Path) -> Option<i64> {
    let committed = git::head(root, "HEAD").map(|(_, at)| at);
    // The index, in the repository's own folder: a worktree's `.git` is a
    // file that names it.
    let git_dir = {
        let dot = root.join(".git");
        if dot.is_file() {
            std::fs::read_to_string(&dot)
                .ok()
                .and_then(|t| t.strip_prefix("gitdir:").map(|p| PathBuf::from(p.trim())))
                .map(|p| if p.is_absolute() { p } else { root.join(p) })
        } else {
            Some(dot)
        }
    };
    let staged = git_dir
        .and_then(|d| std::fs::metadata(d.join("index")).ok())
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_millis()).ok());
    committed.max(staged)
}

/// The repositories near the folders kelve knows, worked in since `since`
/// (ms), the latest first, at most `most`: those beside and under each
/// one's parent, `NEARBY_DEPTH` down, as people keep their projects
/// together. The work of a session begun in one project and done in
/// another is found this way. Only folder names and git's own files are
/// read; a home folder or the top of the disk is never looked through.
pub fn near(known: &[PathBuf], since: i64, most: usize) -> Vec<PathBuf> {
    let home = std::env::home_dir();
    let mut parents: Vec<PathBuf> = Vec::new();
    for root in known {
        if let Some(parent) = root.parent()
            && parent.parent().is_some()
            && home.as_deref() != Some(parent)
            && !parents.iter().any(|p| p == parent)
        {
            parents.push(parent.to_path_buf());
        }
    }
    let skip = |name: &str| {
        name.starts_with('.')
            || matches!(
                name,
                "node_modules" | "target" | "dist" | "build" | "vendor"
            )
    };
    let mut repos: Vec<(i64, PathBuf)> = Vec::new();
    let mut looked = 0;
    let mut todo: Vec<(PathBuf, usize)> = parents.into_iter().map(|p| (p, 0)).collect();
    while let Some((dir, depth)) = todo.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            if looked >= NEARBY_FOLDERS {
                break;
            }
            let Ok(kind) = e.file_type() else { continue };
            if !kind.is_dir() || e.file_name().to_str().is_none_or(skip) {
                continue;
            }
            looked += 1;
            let path = e.path();
            if path.join(".git").exists() {
                if let Some(at) = last_worked(&path).filter(|at| *at >= since)
                    && !known.contains(&path)
                {
                    repos.push((at, path));
                }
            } else if depth + 1 < NEARBY_DEPTH {
                todo.push((path, depth + 1));
            }
        }
    }
    repos.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    repos.into_iter().take(most).map(|(_, p)| p).collect()
}

/// The repositories near the folders kelve knows, as last looked for: when
/// (ms), for which folders, and what was found. Home asks often.
type NearLately = Option<(i64, Vec<PathBuf>, Vec<PathBuf>)>;
static NEAR: LazyLock<Mutex<NearLately>> = LazyLock::new(|| Mutex::new(None));

async fn near_lately(known: Vec<PathBuf>, now: i64) -> Vec<PathBuf> {
    if let Ok(read) = NEAR.lock()
        && let Some((at, for_known, found)) = read.as_ref()
        && now - at < HOLDS_MS
        && *for_known == known
    {
        return found.clone();
    }
    let k = known.clone();
    let found = tokio::task::spawn_blocking(move || near(&k, now - NEARBY_MS, NEARBY))
        .await
        .unwrap_or_default();
    if let Ok(mut read) = NEAR.lock() {
        *read = Some((now, known, found.clone()));
    }
    found
}

/// The repositories Claude Code worked in lately, by its folder, with when
/// they were read (ms).
type ClaudeLately = HashMap<PathBuf, (i64, Vec<PathBuf>)>;

/// What Claude Code's list said lately: home asks often.
static CLAUDE: LazyLock<Mutex<ClaudeLately>> = LazyLock::new(|| Mutex::new(HashMap::new()));

async fn claude_worked_in_lately(claude_dir: PathBuf, now: i64) -> Vec<PathBuf> {
    if let Ok(read) = CLAUDE.lock()
        && let Some((at, roots)) = read.get(&claude_dir)
        && now - at < HOLDS_MS
    {
        return roots.clone();
    }
    let dir = claude_dir.clone();
    let roots = tokio::task::spawn_blocking(move || claude_worked_in(&dir, CLAUDE_FOLDERS))
        .await
        .unwrap_or_default();
    if let Ok(mut read) = CLAUDE.lock() {
        read.insert(claude_dir, (now, roots.clone()));
    }
    roots
}

/// The folders kelve knows the agent works in: the one it first opened
/// kelve from, then those its hook saw it work in lately, then those Claude
/// Code worked in lately.
async fn folders(app: &Shared, conn: &mut kelve_store::Conn) -> ApiResult<Vec<PathBuf>> {
    let mut out: Vec<PathBuf> = Vec::new();
    let first = app.settings().first_folder.clone();
    let lately = kelve_store::moments::roots_lately(conn, FOLDERS).await?;
    for dir in first.into_iter().chain(lately) {
        let dir = PathBuf::from(dir);
        let root = git::root_of(&dir).unwrap_or(dir);
        if !out.contains(&root) {
            out.push(root);
        }
    }
    out.truncate(FOLDERS as usize);
    let now = Utc::now().timestamp_millis();
    for root in claude_worked_in_lately(app.config.claude_dir.clone(), now).await {
        if !out.contains(&root) {
            out.push(root);
        }
    }
    // And those near them, worked in lately: a session begun in one project
    // may have done its work in another beside it.
    let nearby = near_lately(out.clone(), now).await;
    for root in nearby {
        if !out.contains(&root) {
            out.push(root);
        }
    }
    Ok(out)
}

/// Earlier work, latest first, each piece once: a commit or a branch seen
/// from two worktrees of one repository is the same work.
fn latest_first(all: &mut Vec<Found>) {
    all.sort_by_key(|f| std::cmp::Reverse(f.at));
    let mut keys = HashSet::new();
    let mut seen = HashSet::new();
    all.retain(|f| {
        keys.insert(f.key())
            && (f.which == Which::Uncommitted || seen.insert((f.title.clone(), f.at)))
    });
}

/// The earlier work in every folder kelve knows the agent works in, latest
/// first. Given the connection its caller holds.
pub async fn found(app: &Shared, conn: &mut kelve_store::Conn) -> ApiResult<Vec<Found>> {
    let now = Utc::now().timestamp_millis();
    let mut all = Vec::new();
    for dir in folders(app, conn).await? {
        all.extend(in_folder_lately(dir, now).await);
    }
    latest_first(&mut all);
    all.truncate(MOST);
    Ok(all)
}

/// When it was done, as people say it: "today", "yesterday", "on Thursday",
/// "on 2 November".
pub fn when_said(app: &Shared, at: i64) -> String {
    let today = app.config.today();
    let day = app
        .config
        .day_of(DateTime::<Utc>::from_timestamp_millis(at).unwrap_or_default());
    let ago = (today - day).num_days();
    match ago {
        ..=0 => "today".into(),
        1 => "yesterday".into(),
        2..=6 => day.format("on %A").to_string(),
        _ => day.format("on %-d %B").to_string(),
    }
}

/// What kelve asked the agent to offer, as the person first opened kelve.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offered {
    /// When (ms).
    pub at: i64,
    pub key: String,
    pub title: String,
    pub project: String,
}

/// Whether the person has had a debrief yet, or one is on its way.
async fn any_debrief(app: &Shared) -> ApiResult<bool> {
    let mut conn = app.db.acquire().await?;
    Ok(!kelve_store::debriefs::latest(&mut conn, 1)
        .await?
        .is_empty())
}

/// What the agent is told as the person opens kelve from where it works,
/// before their first question (`first_run`): kelve chooses the latest work
/// in a language with a verified benchmark, there or wherever else kelve
/// knows it worked, starts its first question, and the agent writes it now.
/// When none of it is, kelve says so, and starts nothing. Empty with no work
/// found, or a debrief had. The folder is kept, to look in again. With it,
/// what was opened for the first question, when one was.
pub async fn offer(app: &Shared, dir: &str) -> ApiResult<(String, Option<i64>)> {
    let dir = dir.trim();
    if dir.is_empty() || any_debrief(app).await? {
        return Ok((String::new(), None));
    }
    let root = git::root_of(Path::new(dir)).unwrap_or_else(|| PathBuf::from(dir));
    let kept = root.display().to_string();
    app.update_settings(|s| {
        s.first_folder.get_or_insert(kept);
        Ok(())
    })
    .await?;
    let now = Utc::now().timestamp_millis();
    let mut all = in_folder_lately(root, now).await;
    {
        let mut conn = app.db.acquire().await?;
        all.extend(found(app, &mut conn).await?);
    }
    latest_first(&mut all);
    let mut chosen = crate::first_run::choose(&all);
    let f = all
        .iter()
        .find(|f| f.kind.is_some_and(kelve_core::first_skill::has_tasks));
    let Some(f) = f else {
        app.update_settings(|s| {
            s.first_run = Some(chosen.clone());
            Ok(())
        })
        .await?;
        app.publish(kelve_core::views::ServerEvent::Debriefs);
        if all.is_empty() {
            return Ok((String::new(), None));
        }
        return Ok((
            format!(
                "This is the person's first time in kelve. None of their recent work is in {}, the languages kelve can score so far, so it has no first question for them yet, and kelve says so in their browser. Tell them, in a sentence, that kelve asks its first question the next time you hand over work in one of those.",
                kelve_core::first_skill::verified_said(true)
            ),
            None,
        ));
    };
    let what = format!(
        "“{title}” ({sub}, {when}), their latest {kind} work, in {project}",
        title = f.title,
        sub = f.sub().to_lowercase(),
        when = when_said(app, f.at),
        kind = f.kind.map_or("", |k| k.label()),
        project = f.project,
    );
    let (opened, debrief) = start(app, f).await?;
    chosen.debrief = Some(debrief);
    let skill = chosen.skill.clone();
    app.update_settings(|s| {
        // The first skill is the work's kind: nothing to pick first.
        if s.first_skill.is_none() {
            s.first_skill = skill;
            s.first_since = now;
        }
        s.first_run = Some(chosen);
        Ok(())
    })
    .await?;
    app.publish(kelve_core::views::ServerEvent::Settings);
    app.publish(kelve_core::views::ServerEvent::Debriefs);
    app.show_in_tab(opened);
    Ok((
        format!(
            "This is the person's first time in kelve, and kelve has started their first question, on {what}. Write it now, before anything else: next_job with for: {opened}, write it as the job says, then hand_in with the same for. Tell them, in a sentence, that kelve is opening on one question about how you did that work."
        ),
        Some(opened),
    ))
}

/// Starts a debrief of earlier work: kept as handed over, and a debrief
/// asked for, which the agent writes as its next job. What was opened, and
/// the debrief.
async fn start(app: &Shared, f: &Found) -> ApiResult<(i64, i64)> {
    let id =
        crate::api::reader::open_at(app, &f.root.display().to_string(), &words(&f.which)).await?;
    let open = crate::reader::opened(app, id).await?;
    let handover = crate::handover::record(app, &open, "", &f.title, "")
        .await?
        .ok_or_else(|| {
            ApiError::not_found(
                "kelve couldn't read that work. Ask your agent to debrief it where it works.",
            )
        })?;
    let handed = crate::agent_loop::debrief::on_handover(app, &open, handover, true).await?;
    let debrief = handed
        .debrief
        .ok_or_else(|| ApiError::internal("a debrief asked for and not made"))?;
    Ok((id, debrief))
}
