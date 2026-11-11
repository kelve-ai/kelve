//! A piece of work, as the agent hands it over: what it changed, as kelve's
//! model reads it, a few lines a file or the whole while there's room; what
//! the person asked for, from their messages; the work kept as a past task,
//! for comparing; and the jobs it asks for, the agent's account and kelve's
//! model's, as they're taken, set aside or answered wrongly. Its decision
//! log is `decisions`.

use std::path::Path;

use kelve_core::debrief::{Changed, Range};
use kelve_store::asks;
use kelve_store::checks::NewTask;
use kelve_store::handovers::{self, HandedFile, Handover};
use kelve_store::{agent_loop as store, debriefs};
use serde::Deserialize;
use serde_json::Value;

use crate::error::{ApiError, ApiResult};
use crate::pipeline::{self, Failed, Then};
use crate::state::Shared;

/// The most of each of the project's files of instructions given, in
/// characters.
const PROJECT_FILE: usize = 8_000;

/// The project's instruction files for agents, read for kelve's model.
pub(crate) const INSTRUCTIONS: [&str; 4] = [
    "AGENTS.md",
    "CLAUDE.md",
    ".github/copilot-instructions.md",
    "GEMINI.md",
];

/// A hunk's line, as a handover keeps it.
#[derive(Debug, Clone, Deserialize)]
struct Line {
    kind: String,
    old: Option<u32>,
    new: Option<u32>,
    text: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Hunk {
    lines: Vec<Line>,
}

fn hunks_of(f: &HandedFile) -> Vec<Hunk> {
    serde_json::from_str(&f.hunks).unwrap_or_default()
}

/// A handover's files, each with the runs of lines it added, on its new
/// side: what a debrief's lines are checked against.
pub fn changed_of(handed: &[HandedFile]) -> Vec<Changed> {
    handed
        .iter()
        .map(|f| {
            let mut ranges: Vec<Range> = Vec::new();
            for l in hunks_of(f).iter().flat_map(|h| &h.lines) {
                let (true, Some(n)) = (l.kind == "added", l.new) else {
                    continue;
                };
                match ranges.last_mut() {
                    Some(r) if r.to + 1 == n => r.to = n,
                    _ => ranges.push(Range::new(n, n)),
                }
            }
            Changed {
                path: f.path.clone(),
                ranges,
            }
        })
        .collect()
}

/// One file of the change, as it's shown: its heading, then its lines,
/// each with whether it's unchanged context, which goes first when there's
/// no room.
struct FileShown {
    head: String,
    lines: Vec<(bool, String)>,
    /// Lines left out, after the ones kept, when there was no room.
    more: usize,
    context_dropped: bool,
}

impl FileShown {
    fn of(f: &HandedFile) -> FileShown {
        let moved = f
            .moved_from
            .as_deref()
            .map(|m| format!(", moved from {m}"))
            .unwrap_or_default();
        let mut head = format!(
            "--- {} ({}{moved}, +{} -{})\n",
            f.path, f.status, f.added, f.removed
        );
        let mut lines = Vec::new();
        if let Some(skip) = &f.skip {
            head.push_str(&format!("(not shown: {skip})\n"));
        } else {
            for h in hunks_of(f) {
                lines.push((false, "@@\n".to_string()));
                for l in &h.lines {
                    lines.push(match l.kind.as_str() {
                        "added" => (false, format!("{:>5} + {}\n", l.new.unwrap_or(0), l.text)),
                        "removed" => (
                            false,
                            format!(
                                "{:>5} - {}\n",
                                l.old.map(|o| format!("({o})")).unwrap_or_default(),
                                l.text
                            ),
                        ),
                        _ => (true, format!("{:>5}   {}\n", l.new.unwrap_or(0), l.text)),
                    });
                }
            }
        }
        FileShown {
            head,
            lines,
            more: 0,
            context_dropped: false,
        }
    }

    fn len(&self) -> usize {
        self.head.len() + self.lines.iter().map(|(_, l)| l.len()).sum::<usize>()
    }

    /// Its path, from its heading.
    fn path(&self) -> &str {
        self.head[4..].split_once(" (").map_or("", |(p, _)| p)
    }

    fn write(&self, out: &mut String) {
        out.push_str(&self.head);
        for (_, l) in &self.lines {
            out.push_str(l);
        }
        if self.more > 0 {
            out.push_str(&format!(
                "… and {} more lines of this file, not shown here: read them in the repository.\n",
                self.more
            ));
        }
    }
}

/// The files, written one after another while there's room, then how many
/// more there were.
fn render(files: &[FileShown], most: usize) -> String {
    let mut out = String::new();
    let mut left = 0;
    for f in files {
        if out.len() >= most {
            left += 1;
            continue;
        }
        f.write(&mut out);
    }
    if left > 0 {
        out.push_str(&format!(
            "… and {left} more files, not shown here: read them in the repository.\n"
        ));
    }
    out
}

/// The fewest lines a file keeps when the change is cut to fit.
const FEWEST_LINES: usize = 12;

/// The change, made to fit in `most` characters: first the unchanged lines
/// around the change go, from the largest files first; then the largest
/// files are cut short, each saying how many lines aren't shown. The text,
/// and what was cut, in a sentence for the agent, when something was.
pub fn fit_change(handed: &[HandedFile], most: usize) -> (String, Option<String>) {
    let mut files: Vec<FileShown> = handed.iter().map(FileShown::of).collect();
    let total = |files: &[FileShown]| files.iter().map(FileShown::len).sum::<usize>();
    if total(&files) <= most {
        return (render(&files, usize::MAX), None);
    }
    let largest_with = |files: &[FileShown], keep: &dyn Fn(&FileShown) -> bool| {
        files
            .iter()
            .enumerate()
            .filter(|(_, f)| keep(f))
            .max_by_key(|(_, f)| f.len())
            .map(|(i, _)| i)
    };
    // Unchanged lines first, from the largest file.
    while total(&files) > most {
        let Some(i) = largest_with(&files, &|f| f.lines.iter().any(|(context, _)| *context)) else {
            break;
        };
        files[i].lines.retain(|(context, _)| !*context);
        files[i].context_dropped = true;
    }
    // Then the largest file is cut short, to the size of the next, until
    // the change fits or every file is down to a few lines.
    while total(&files) > most {
        let Some(i) = largest_with(&files, &|f| f.lines.len() > FEWEST_LINES) else {
            break;
        };
        let next = files
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, f)| f.len())
            .max()
            .unwrap_or(0);
        let over = total(&files) - most;
        // Down to the next largest, or by what's over, whichever cuts less,
        // and at least a quarter, so this ends.
        let target = files[i]
            .len()
            .saturating_sub(over)
            .max(next)
            .min(files[i].len() * 3 / 4);
        let mut kept = files[i].head.len();
        let mut at = 0;
        while at < files[i].lines.len() && kept + files[i].lines[at].1.len() <= target {
            kept += files[i].lines[at].1.len();
            at += 1;
        }
        let at = at.max(FEWEST_LINES).min(files[i].lines.len());
        files[i].more += files[i].lines.len() - at;
        files[i].lines.truncate(at);
    }
    let without_context: Vec<&str> = files
        .iter()
        .filter(|f| f.context_dropped)
        .map(FileShown::path)
        .collect();
    let cut_short: Vec<String> = files
        .iter()
        .filter(|f| f.more > 0)
        .map(|f| format!("{} ({} lines not shown)", f.path(), f.more))
        .collect();
    let mut said = Vec::new();
    if !without_context.is_empty() {
        said.push(format!(
            "the unchanged lines around the change were left out of {}",
            without_context.join(", ")
        ));
    }
    if !cut_short.is_empty() {
        said.push(format!(
            "{} {} cut short",
            cut_short.join(", "),
            if cut_short.len() == 1 { "was" } else { "were" }
        ));
    }
    let note = (!said.is_empty()).then(|| {
        format!(
            "To fit, {}: read the rest in the repository.",
            said.join(", and ")
        )
    });
    (render(&files, most), note)
}

/// The piece of work as a past task, for checks: what was asked, where it
/// started, and what was kept, when it's committed.
pub(crate) async fn keep_task(
    app: &Shared,
    h: &Handover,
    debrief: Option<i64>,
    root: &Path,
) -> ApiResult<()> {
    let which = crate::reader::which(&h.change);
    let start = match which {
        Some(which) => {
            let root = root.to_path_buf();
            tokio::task::spawn_blocking(move || kelve_engine::git::start_of(&root, &which))
                .await
                .ok()
                .flatten()
                .unwrap_or_default()
        }
        None => String::new(),
    };
    if start.is_empty() {
        return Ok(());
    }
    let request = task_request(app, h, root, &start).await?;
    let mut conn = app.db.acquire().await?;
    store::keep_task(
        &mut conn,
        &NewTask {
            request: &request,
            root: &h.root,
            start: &start,
            kept: (!h.uncommitted && !h.head.is_empty()).then_some(h.head.as_str()),
            handover: Some(h.id),
            debrief,
        },
    )
    .await?;
    Ok(())
}

/// What a past task asks for: what the person first asked that produced the
/// work (`core::skills::tasks::clean_request`). For committed work, the
/// first thing they said between its first commit and its last; with
/// nothing said then, as for work from before kelve was installed, its
/// commits' subjects alone. What isn't committed takes the first thing
/// they've said since its session's last debrief.
async fn task_request(app: &Shared, h: &Handover, root: &Path, start: &str) -> ApiResult<String> {
    if h.uncommitted || h.head.is_empty() {
        let said = messages_of(app, &h.session).await?;
        return Ok(kelve_core::skills::tasks::clean_request(&said, &[]));
    }
    let (root, start_id, head_id) = (root.to_path_buf(), start.to_string(), h.head.clone());
    let (span, commits) = tokio::task::spawn_blocking(move || {
        let at = |spec: &str| kelve_engine::git::head(&root, spec).map(|(_, at)| at);
        let span = at(&start_id).zip(at(&head_id));
        (span, commits_between(&root, &start_id, &head_id))
    })
    .await
    .unwrap_or((None, Vec::new()));
    let said: Vec<String> = match span {
        Some((from, to)) if !h.session.is_empty() => {
            let mut conn = app.db.acquire().await?;
            let since = store::last_sent(&mut conn, &h.session).await?.unwrap_or(0);
            handovers::messages(&mut conn, &h.session, since.max(from))
                .await?
                .into_iter()
                .filter(|m| m.at <= to + SAID_AFTER_MS)
                .map(|m| m.text)
                .collect()
        }
        _ => Vec::new(),
    };
    // What was first asked: not the corrections after it, which taught the
    // parts a check is of, nor commit bodies, which spell out the solution.
    Ok(kelve_core::skills::tasks::clean_request(&said, &commits))
}

/// How long after a work's last commit what the person says still counts as
/// asking for it: a commit is often made as they answer.
const SAID_AFTER_MS: i64 = 60_000;

/// What a change's commits say they did, oldest first: each one's subject and
/// body, from `head` back to, not including, `start`.
fn commits_between(root: &Path, start: &str, head: &str) -> Vec<String> {
    let Ok(history) = kelve_engine::git::history(root, "", 200) else {
        return Vec::new();
    };
    let short = |id: &str, full: &str| !id.is_empty() && full.starts_with(id);
    let mut out = Vec::new();
    let mut taking = false;
    for c in history {
        if short(&c.id, head) {
            taking = true;
        }
        if short(&c.id, start) {
            break;
        }
        if taking {
            let body = c.body.trim();
            out.push(if body.is_empty() {
                c.subject.clone()
            } else {
                format!("{}\n\n{body}", c.subject)
            });
        }
    }
    out.reverse();
    out
}

/// What the person asked for in this piece of work: their messages in the
/// session since its last debrief was sent.
pub(crate) async fn request_of(app: &Shared, session: &str) -> ApiResult<String> {
    Ok(messages_of(app, session).await?.join("\n\n"))
}

/// The person's messages in this piece of work: in the session, since its
/// last debrief was sent, the earliest first.
async fn messages_of(app: &Shared, session: &str) -> ApiResult<Vec<String>> {
    if session.is_empty() {
        return Ok(Vec::new());
    }
    let mut conn = app.db.acquire().await?;
    let since = store::last_sent(&mut conn, session).await?.unwrap_or(0);
    let said = handovers::messages(&mut conn, session, since).await?;
    Ok(said.into_iter().map(|m| m.text).collect())
}

/// The hook says which session opened what was handed over: the debrief and
/// the past task are that session's, with what the person asked in it.
pub async fn in_session(app: &Shared, opened: i64, session: &str) -> ApiResult<()> {
    let handovers: Vec<(i64,)> =
        sqlx::query_as("select id from handovers where opened = ? and session = ?")
            .bind(opened)
            .bind(session)
            .fetch_all(&mut *app.db.acquire().await?)
            .await?;
    for (h,) in handovers {
        // What was asked for this work, by the same rule as when its past
        // task was kept: what was said while it was done, or its commits.
        let (row, start): (Option<Handover>, Option<String>) = {
            let mut conn = app.db.acquire().await?;
            let row = handovers::get(&mut conn, h).await?;
            let start = sqlx::query_scalar("select start from past_tasks where handover = ?")
                .bind(h)
                .fetch_optional(&mut *conn)
                .await?;
            (row, start)
        };
        let request = match (row, start) {
            (Some(row), Some(start)) => {
                let root = Path::new(&row.root).to_path_buf();
                task_request(app, &row, &root, &start).await?
            }
            _ => request_of(app, session).await?,
        };
        let mut conn = app.db.acquire().await?;
        if let Some(d) = store::debrief_of_handover(&mut conn, h).await? {
            store::debrief_session(&mut conn, d, session).await?;
            if !request.is_empty() {
                sqlx::query("update past_tasks set request = ? where debrief = ? and request = ''")
                    .bind(kelve_core::text::clip(
                        &kelve_core::redact::redact(&request),
                        kelve_store::checks::REQUEST,
                    ))
                    .bind(d)
                    .execute(&mut *conn)
                    .await?;
            }
        } else if !request.is_empty() {
            sqlx::query("update past_tasks set request = ? where handover = ? and request = ''")
                .bind(kelve_core::text::clip(
                    &kelve_core::redact::redact(&request),
                    kelve_store::checks::REQUEST,
                ))
                .bind(h)
                .execute(&mut *conn)
                .await?;
        }
    }
    Ok(())
}

/// Text of a file in the project, read with its secrets masked, clipped.
pub(crate) fn project_file(root: &Path, rel: &str) -> Option<String> {
    let read = kelve_engine::read::read(root, rel).ok()?;
    let text = read.text.trim().to_string();
    (!text.is_empty()).then(|| kelve_core::text::clip(&text, PROJECT_FILE))
}

/// Finds a piece of work's decision log as far as it can now: its
/// account asked for, then the rest (`decisions::start`). A debrief an
/// older kelve kept is never asked for.
pub async fn ask(app: &Shared, debrief: i64) -> pipeline::Result<Then> {
    let (d, h) = {
        let mut conn = app.db.acquire().await?;
        let Some(d) = debriefs::get(&mut conn, debrief).await? else {
            return Ok(Then::Done);
        };
        let Some(h) = (match d.handover {
            Some(id) => handovers::get(&mut conn, id).await?,
            None => None,
        }) else {
            return Ok(Then::Done);
        };
        (d, h)
    };
    if d.state == "sent" {
        return Ok(Then::Done);
    }
    // Work is only ever found as a decision log: a debrief kept from before
    // is never asked for again.
    if !d.found {
        return Ok(Then::Done);
    }
    crate::decisions::start(app, &d, &h).await
}

/// The pipeline job: asks for the debrief its payload names, or keeps it.
pub async fn job(app: &Shared, payload: &Value) -> pipeline::Result<Then> {
    match payload["debrief"].as_i64() {
        Some(id) => ask(app, id).await,
        None => Ok(Then::Done),
    }
}

/// A pipeline job's failure, from an API error.
pub(crate) fn fail(e: ApiError) -> Failed {
    Failed::Other(e.message)
}

/// The agent took its account: the log shows it's being written.
pub async fn taken(app: &Shared, row: &asks::Ask) {
    if row.kind != kelve_core::instructions::ACCOUNT {
        return;
    }
    let payload: Value = serde_json::from_str(&row.resume_payload).unwrap_or_default();
    if let (Some(id), Ok(mut conn)) = (payload["debrief"].as_i64(), app.db.acquire().await)
        && let Err(e) = debriefs::writing(&mut conn, id).await
    {
        tracing::warn!(error = %e, "couldn't keep that the agent took its account");
    }
    app.publish(kelve_core::views::ServerEvent::Debriefs);
}

/// The agent set its account aside: it isn't being written.
pub async fn set_aside(app: &Shared, row: &asks::Ask) {
    if row.kind != kelve_core::instructions::ACCOUNT {
        return;
    }
    let payload: Value = serde_json::from_str(&row.resume_payload).unwrap_or_default();
    if let (Some(id), Ok(mut conn)) = (payload["debrief"].as_i64(), app.db.acquire().await)
        && let Err(e) = debriefs::not_writing(&mut conn, id).await
    {
        tracing::warn!(error = %e, "couldn't keep that the agent set its account aside");
    }
    app.publish(kelve_core::views::ServerEvent::Debriefs);
}

/// An answer wasn't in its shape, and, with `put_aside`, won't come: the
/// account, and the log is found without it; the decisions, and the log
/// stopped; or one of a comparison's jobs, and its run doesn't count.
pub async fn wrong(app: &Shared, row: &asks::Ask, why: &str, put_aside: bool) {
    if !put_aside {
        return;
    }
    let payload: Value = serde_json::from_str(&row.resume_payload).unwrap_or_default();
    if row.resume_kind == crate::v2jobs::COMPARE {
        crate::compare::failed(app, &payload).await;
        return;
    }
    match row.kind.as_str() {
        kelve_core::instructions::ACCOUNT => {
            crate::decisions::without_account(app, &payload).await;
        }
        kelve_core::instructions::DECISIONS => {
            crate::decisions::failed(app, &payload, why).await;
        }
        _ => {}
    }
    app.publish(kelve_core::views::ServerEvent::Debriefs);
    app.publish(kelve_core::views::ServerEvent::Asks);
}

/// How long a folder's repository is remembered: a moment's worth of tool
/// calls asks for it again and again, and repositories don't move.
const REPO_REMEMBERED: std::time::Duration = std::time::Duration::from_secs(10);

/// The repositories folders were lately found in, by folder.
static REPOS: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, (String, std::time::Instant)>>,
> = std::sync::LazyLock::new(Default::default);

/// The repository a folder is in, as kelve names roots, or the folder:
/// looked up once in a while, and remembered between.
pub(crate) async fn repo_of(dir: &str) -> String {
    if let Ok(repos) = REPOS.lock()
        && let Some((root, at)) = repos.get(dir)
        && at.elapsed() < REPO_REMEMBERED
    {
        return root.clone();
    }
    let at = std::path::PathBuf::from(dir);
    let root = tokio::task::spawn_blocking(move || kelve_engine::git::root_of(&at))
        .await
        .ok()
        .flatten()
        .map_or_else(|| dir.to_string(), |r| r.display().to_string());
    if let Ok(mut repos) = REPOS.lock() {
        if repos.len() >= 256 {
            repos.clear();
        }
        repos.insert(dir.to_string(), (root.clone(), std::time::Instant::now()));
    }
    root
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use serde_json::json;

    fn handed(path: &str, status: &str, hunks: Value) -> HandedFile {
        HandedFile {
            path: path.into(),
            status: status.into(),
            moved_from: None,
            skip: None,
            added: 2,
            removed: 1,
            hunks: hunks.to_string(),
            text: None,
        }
    }

    #[test]
    fn a_handovers_lines_are_read_as_kelves_model_is_given_them() {
        let hunks = json!([{ "lines": [
            { "kind": "context", "old": 1, "new": 1, "text": "fn a() {" },
            { "kind": "removed", "old": 2, "new": null, "text": "  old()" },
            { "kind": "added", "old": null, "new": 2, "text": "  new()" },
            { "kind": "added", "old": null, "new": 3, "text": "  more()" },
            { "kind": "context", "old": 3, "new": 4, "text": "}" },
        ]}]);
        let files = [handed("src/a.rs", "modified", hunks)];
        let changed = changed_of(&files);
        assert_eq!(changed[0].ranges, vec![Range::new(2, 3)]);
        let text = fit_change(&files, 60_000).0;
        assert!(text.contains("--- src/a.rs (modified, +2 -1)"), "{text}");
        assert!(text.contains("    2 +   new()"), "{text}");
        assert!(text.contains("  (2) -   old()"), "{text}");
    }

    #[test]
    fn a_change_too_big_for_the_material_loses_context_first_then_its_largest_files_are_cut_short()
    {
        let big = |path: &str, lines: usize| {
            let mut all = Vec::new();
            for n in 0..lines {
                all.push(json!({ "kind": "context", "old": n * 2 + 1, "new": n * 2 + 1, "text": format!("let unchanged_{n} = {n};") }));
                all.push(json!({ "kind": "added", "old": null, "new": n * 2 + 2, "text": format!("let added_{n} = {n};") }));
            }
            handed(path, "modified", json!([{ "lines": all }]))
        };
        let files = [
            big("src/big.rs", 600),
            big("src/mid.rs", 200),
            big("src/small.rs", 10),
        ];
        let whole = fit_change(&files, usize::MAX).0;
        assert!(whole.len() > 40_000, "{}", whole.len());
        // Room enough: nothing cut, nothing said.
        let (text, note) = fit_change(&files, whole.len());
        assert_eq!((text.as_str(), note), (whole.as_str(), None));
        // Less: the unchanged lines go, from the largest file, and it says so.
        let (text, note) = fit_change(&files, 30_000);
        assert!(text.len() <= 30_000, "{}", text.len());
        assert!(
            !text.contains("unchanged_599"),
            "context went from the largest"
        );
        assert!(text.contains("added_599"), "its added lines stayed");
        assert!(
            text.contains("unchanged_9 "),
            "the small file kept its context"
        );
        let note = note.unwrap();
        assert!(
            note.starts_with(
                "To fit, the unchanged lines around the change were left out of src/big.rs"
            ),
            "{note}"
        );
        assert!(note.ends_with("read the rest in the repository."), "{note}");
        // Less still: the largest files are cut short, saying how many lines aren't shown.
        let (text, note) = fit_change(&files, 8_000);
        assert!(text.len() <= 8_000, "{}", text.len());
        assert!(text.contains("more lines of this file"), "{text}");
        assert!(
            text.contains("--- src/small.rs"),
            "every file is still named"
        );
        assert!(
            note.unwrap().contains("src/big.rs (") && text.contains("added_0 "),
            "{text}"
        );
    }
}
