//! The debrief of a piece of work (docs/skills.md, "When there's a debrief").
//! As the agent hands its work over, kelve reads which of its commits and
//! patches no debrief has covered yet (`core::covered`), and decides from
//! that alone whether it's worth one (`core::due`), as the person chose in
//! settings. When it is, kelve asks for it at once, and the open tool's
//! reply tells the agent to write it now, while it remembers why. Work on
//! one branch of a repository, from any session or worktree, within a
//! working day, has one debrief till the person sends it: more brings it up
//! to date when there's something new to teach, and is only covered by it
//! when there isn't. More is the branch handed over again, as a worktree
//! is, or one commit, or what isn't committed, that changes a file the work
//! changed: one that changes only other files is a piece of work of its
//! own, with its own debrief, or none. After it's sent, what's new goes
//! after it, as "Since you read it", only when it has something to teach.
//! The agent's debrief is checked against what's new in the change as it
//! was handed over (`core::debrief::read`): one that fails goes back to it
//! once, with what to fix, then home says it failed, with Ask it again.

use std::path::Path;

use kelve_core::covered::{self, Covered, FileNew, Patches};
use kelve_core::debrief::{self, Changed, Range};
use kelve_core::due::{self, DebriefsWhen};
use kelve_core::fence::{fence, fence_with};
use kelve_core::skills::WorkKind;
use kelve_core::skills::work::kind_of;
use kelve_engine::git::Which;
use kelve_store::checks::NewTask;
use kelve_store::handovers::{self, HandedFile, Handover, NewPart};
use kelve_store::{agent_loop as store, asks, debriefs};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{fail, files};
use crate::agent::{self, Ask, Priority, Resume};
use crate::error::{ApiError, ApiResult};
use crate::pipeline::{self, Then};
use crate::reader::Open;
use crate::state::Shared;
use crate::v2jobs;

/// The most of a debrief's material, in characters, as the agent reads it:
/// under what `kelve mcp` says a job may be, with room left for the job's
/// instructions and the shape of its answer, which are never cut.
pub const MATERIAL: usize = 80_000;
/// The most of the change given in a debrief's material, in characters:
/// the agent has the rest in front of it.
const CHANGE: usize = 60_000;
/// The least of the change kept, and of the debrief so far, whatever else
/// there is: the change goes first, then the debrief.
const LEAST_CHANGE: usize = 20_000;
const LEAST_DEBRIEF: usize = 4_000;
/// The most of each skill and instruction file given, in characters.
const SKILL: usize = 8_000;
/// The most of all skills given, in characters.
const SKILLS: usize = 24_000;
/// The project's instruction files for agents, read for the debrief.
pub(crate) const INSTRUCTIONS: [&str; 4] = [
    "AGENTS.md",
    "CLAUDE.md",
    ".github/copilot-instructions.md",
    "GEMINI.md",
];
/// More files than this, or lines, and the change is large: the debrief
/// groups its decisions by part.
const LARGE_FILES: usize = 20;
const LARGE_LINES: i64 = 1_000;
/// A working day, in ms: work on the same branch joins the debrief begun
/// within it, and what's new after one was sent within it goes after it.
pub const WORKING_DAY: i64 = 12 * 60 * 60 * 1000;

/// What the agent is told of a debrief as it hands work over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Handed {
    /// The debrief's id, when one is asked for.
    pub debrief: Option<i64>,
    /// Whether one is asked for now.
    pub due: bool,
    /// Why, or why not, in a sentence for the person.
    pub reason: String,
    /// Whether this brings a debrief not yet sent up to date.
    pub again: bool,
}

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

/// A handover's files, as `due` reads them.
pub fn due_files(handed: &[HandedFile]) -> Vec<due::File> {
    handed
        .iter()
        .map(|f| {
            let status = match (f.status.as_str(), &f.moved_from) {
                (_, Some(_)) => due::Status::Renamed,
                ("added", _) => due::Status::Added,
                ("deleted", _) => due::Status::Deleted,
                _ => due::Status::Modified,
            };
            let mut file = due::File::new(
                &f.path,
                status,
                u32::try_from(f.added).unwrap_or(u32::MAX),
                u32::try_from(f.removed).unwrap_or(u32::MAX),
            );
            let hunks = hunks_of(f);
            let squeeze = |kind: &str| -> String {
                hunks
                    .iter()
                    .flat_map(|h| &h.lines)
                    .filter(|l| l.kind == kind)
                    .flat_map(|l| l.text.chars().filter(|c| !c.is_whitespace()))
                    .collect()
            };
            file.whitespace_only = (f.added + f.removed) > 0
                && !hunks.is_empty()
                && squeeze("added") == squeeze("removed");
            // Every file's lines: what's new in manifests, and what the
            // person's messages already said.
            for l in hunks.iter().flat_map(|h| &h.lines) {
                match l.kind.as_str() {
                    "added" => file.added_lines.push(l.text.clone()),
                    "removed" => file.removed_lines.push(l.text.clone()),
                    _ => {}
                }
            }
            file
        })
        .collect()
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

/// What a debrief's lines are checked against: the files of every handover
/// rolled into it, with the runs of lines each added, together for a path.
async fn changed_in(app: &Shared, debrief: i64, handed: &[HandedFile]) -> ApiResult<Vec<Changed>> {
    let all = {
        let mut conn = app.db.acquire().await?;
        handovers::debriefs_files(&mut conn, debrief).await?
    };
    let mut out: Vec<Changed> = Vec::new();
    for files in all.iter().map(Vec::as_slice).chain(std::iter::once(handed)) {
        for c in changed_of(files) {
            match out.iter_mut().find(|o| o.path == c.path) {
                Some(o) => {
                    for r in c.ranges {
                        if !o.ranges.contains(&r) {
                            o.ranges.push(r);
                        }
                    }
                }
                None => out.push(c),
            }
        }
    }
    Ok(out)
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

/// The change as the agent reads it: each file with what happened to it,
/// and its hunks with their line numbers as the file is now. Secrets were
/// masked as it was read. Past `most` characters, whole files are left out.
pub fn change_text(handed: &[HandedFile], most: usize) -> String {
    let files: Vec<FileShown> = handed.iter().map(FileShown::of).collect();
    render(&files, most)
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

/// The answer's shape: one markdown file.
fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "debrief": { "type": "string", "description": "The debrief: one markdown file, starting with its front matter (kelve: debrief/1, title)." },
        },
        "required": ["debrief"],
    })
}

/// Whether the agent's debrief is sound: read against the change as it was
/// handed over, kept with the job, and what else it was given with it.
/// `tries` is how many answers to this job came back already.
pub fn shape(material: &Value, value: &Value, tries: i64) -> Result<(), String> {
    let text = value["debrief"].as_str().unwrap_or_default();
    if text.trim().is_empty() {
        return Err(
            "Hand in the debrief as debrief: one markdown file, starting with its front matter."
                .into(),
        );
    }
    if kelve_core::redact::redact(text) != text {
        return Err(
            "The debrief seems to hold a secret. Take it out, and hand it in again.".into(),
        );
    }
    let changed: Vec<Changed> =
        serde_json::from_value(material["changed"].clone()).unwrap_or_default();
    let skills: Option<Vec<String>> =
        serde_json::from_value(material["given"]["skills"].clone()).ok();
    let own: Option<kelve_core::own::Own> =
        serde_json::from_value(material["given"]["own"].clone()).ok();
    let given = debrief::Given {
        skills: skills.as_deref(),
        asked_how: material["askedHow"].as_bool().unwrap_or(false),
        lines: u32::try_from(material["given"]["lines"].as_i64().unwrap_or(0)).unwrap_or(u32::MAX),
        sent_back: tries > 0,
        own: own.as_ref(),
    };
    debrief::read_given(text, &changed, &given)
        .map(|_| ())
        .map_err(|problems| {
            format!(
                "Fix the debrief, then hand it in again: {}",
                problems.join(" ")
            )
        })
}

/// How often the person wants a debrief.
fn when(app: &Shared) -> DebriefsWhen {
    app.settings().debriefs
}

/// A file's hunks with what's covered already left out: how much of it is
/// new, and the file as a debrief reads it, when anything is.
fn new_of(f: &HandedFile, new: FileNew) -> (NewPart, Option<HandedFile>) {
    match new {
        FileNew::Whole => (NewPart::Whole, Some(f.clone())),
        FileNew::Seen => (NewPart::Seen, None),
        FileNew::Partly(seen) => {
            let hunks: Vec<Value> = serde_json::from_str(&f.hunks).unwrap_or_default();
            let kept: Vec<Value> = hunks
                .into_iter()
                .filter(|h| {
                    let lines = h["lines"].as_array().map(Vec::as_slice).unwrap_or_default();
                    !covered::hunk_seen(
                        lines.iter().map(|l| {
                            (
                                l["kind"].as_str().unwrap_or_default(),
                                l["text"].as_str().unwrap_or_default(),
                            )
                        }),
                        &seen,
                    )
                })
                .collect();
            // A file whose change wasn't read, as an image, is seen when its
            // patch was: there's no hunk to tell.
            if kept.is_empty() {
                return (NewPart::Seen, None);
            }
            let count = |kind: &str| -> i64 {
                kept.iter()
                    .flat_map(|h| h["lines"].as_array().cloned().unwrap_or_default())
                    .filter(|l| l["kind"] == kind)
                    .count() as i64
            };
            let hunks = Value::Array(kept.clone()).to_string();
            let (added, removed) = (count("added"), count("removed"));
            let part = NewPart::Hunks {
                hunks: hunks.clone(),
                added,
                removed,
            };
            let mut file = f.clone();
            file.hunks = hunks;
            file.added = added;
            file.removed = removed;
            (part, Some(file))
        }
    }
}

/// What of a handover's files no debrief covered, as `new_in` read it: each
/// file's part, to keep, and the files as a debrief reads them.
pub fn new_part(
    handed: &[HandedFile],
    new: &covered::New,
) -> (Vec<(String, NewPart)>, Vec<HandedFile>) {
    let mut parts = Vec::new();
    let mut files = Vec::new();
    for f in handed {
        let (part, file) = new_of(f, new.file(&f.path));
        if part != NewPart::Whole {
            parts.push((f.path.clone(), part));
        }
        files.extend(file);
    }
    (parts, files)
}

/// A handover's patches, read from git without running anything: none when
/// they can't be read, and everything in it then counts as new.
async fn patches_of(root: &Path, change: &str) -> Option<Patches> {
    let which = crate::reader::which(change)?;
    let root = root.to_path_buf();
    tokio::task::spawn_blocking(move || {
        kelve_engine::git::patches(&root, &which, &crate::reader::is_kelves)
    })
    .await
    .ok()?
    .map_err(|e| tracing::debug!(error = %e, "couldn't read a handover's patches"))
    .ok()
}

/// The agent handed its work over, as `open` kept it: what's new in it,
/// whether that's worth a debrief, and, when it is, the debrief of that
/// piece of work brought up to date, or a new one, asked for at once.
/// `asked` is the person asking for one, as they do with "debrief this".
pub async fn on_handover(
    app: &Shared,
    open: &Open,
    handover: i64,
    asked: bool,
) -> ApiResult<Handed> {
    let (h, handed) = {
        let mut conn = app.db.acquire().await?;
        let h = handovers::get(&mut conn, handover)
            .await?
            .ok_or_else(|| ApiError::internal("a handover not kept"))?;
        let files = handovers::files(&mut conn, handover).await?;
        (h, files)
    };
    // The branch, from git, when the change's words didn't say.
    let branch = if h.branch.is_empty() {
        let root = open.root.clone();
        let found = tokio::task::spawn_blocking(move || kelve_engine::git::branch(&root))
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        if !found.is_empty() {
            let mut conn = app.db.acquire().await?;
            store::set_branch(&mut conn, handover, &found).await?;
        }
        found
    } else {
        h.branch.clone()
    };
    // Which of it no debrief has covered, in this repository, from any of
    // its worktrees.
    let patches = patches_of(&open.root, &h.change).await;
    let repo = match &patches {
        Some(p) => p.repo.clone(),
        None => {
            let root = open.root.clone();
            tokio::task::spawn_blocking(move || kelve_engine::git::repository(&root))
                .await
                .ok()
                .flatten()
                .unwrap_or_default()
        }
    };
    // A branch handed over whole is its branch's work going on. One commit,
    // or only what isn't committed, is more of that work only when it
    // changes a file the work changed: else it's a piece of work of its own.
    let shares = match crate::reader::which(&h.change) {
        Some(Which::Commit(_) | Which::Uncommitted) => Some(handover),
        Some(Which::Since(_) | Which::Against(_)) | None => None,
    };
    let work = store::Work {
        root: &h.root,
        repo: &repo,
        branch: &branch,
        session: &h.session,
        since: kelve_store::now() - WORKING_DAY,
        shares,
    };
    let (open_one, sent_one, all, others, said_before) = {
        let mut conn = app.db.acquire().await?;
        handovers::set_repo(&mut conn, handover, &repo).await?;
        let open_one = store::open_debrief(&mut conn, &work).await?;
        let sent_one = store::sent_debrief(&mut conn, &work).await?;
        let ours: Vec<i64> = open_one.into_iter().chain(sent_one).collect();
        let said_before = store::said_before(&mut conn, &ours, handover).await?;
        let (all, others) = if repo.is_empty() {
            (Covered::default(), Covered::default())
        } else {
            let all = kelve_store::covered::of_repo(&mut conn, &repo, None).await?;
            let others = match open_one {
                Some(o) => kelve_store::covered::of_repo(&mut conn, &repo, Some(o)).await?,
                None => all.clone(),
            };
            (all, others)
        };
        (open_one, sent_one, all, others, said_before)
    };
    let empty = Patches::default();
    let p = patches.as_ref().unwrap_or(&empty);
    let new_all = covered::new_in(p, &all);
    // What's new since anything was debriefed: what's due is decided on that.
    let (_, fresh) = new_part(&handed, &new_all);
    // A choice it named before, in this work, isn't a new one.
    let said = if said_before.iter().any(|s| s.trim() == h.said.trim()) {
        String::new()
    } else {
        format!("{} {}", h.title, h.said)
    };
    let decided = due::due(
        &due_files(&fresh),
        &due::Handover {
            said,
            messages: said_in(app, &h).await?,
            commits: new_all.subjects.clone(),
            uncommitted: new_all.uncommitted,
            covered: !new_all.all(),
        },
        if asked {
            DebriefsWhen::Every
        } else {
            when(app)
        },
    );
    let nothing_new = fresh.is_empty() && !handed.is_empty();
    let decided = if asked && (decided.due || nothing_new) {
        due::Due {
            due: !nothing_new,
            reason: if nothing_new {
                "It's all in a debrief already.".into()
            } else {
                "You asked for one.".into()
            },
        }
    } else {
        decided
    };
    let mut conn = app.db.acquire().await?;
    store::set_due(&mut conn, handover, decided.due, &decided.reason).await?;
    let covers = patches.as_ref().map(Covered::of).unwrap_or_default();
    // Nothing to teach in what's new: the open debrief, or the one the
    // person read, covers it, without being written again, and nothing new
    // shows. With neither, home shows it as one quiet line, with Debrief it.
    if !decided.due {
        let part_of = open_one.or(sent_one).filter(|_| !handed.is_empty());
        if let Some(d) = part_of {
            store::part_of(&mut conn, handover, d).await?;
            kelve_store::covered::keep(&mut conn, d, &repo, &covers).await?;
        }
        drop(conn);
        keep_task(app, &h, part_of, &open.root).await?;
        app.publish(kelve_core::views::ServerEvent::Debriefs);
        return Ok(Handed {
            debrief: part_of,
            due: false,
            reason: decided.reason,
            again: false,
        });
    }
    // What the debrief is of: everything no other debrief covered, so one
    // brought up to date keeps all of its own work.
    let (parts, _) = new_part(&handed, &covered::new_in(p, &others));
    handovers::new_part(&mut conn, handover, &parts).await?;
    let follows = if open_one.is_none() { sent_one } else { None };
    let (id, new) = store::debrief_for_work(&mut conn, handover, &work, follows).await?;
    kelve_store::covered::keep(&mut conn, id, &repo, &covers).await?;
    // New work is found as a decision log when kelve's own model is ready:
    // the agent writes its account, and kelve's model the rest
    // (`crate::decisions`). Else, and for work brought up to date that
    // began as a debrief, the agent writes the debrief, as before.
    if new {
        drop(conn);
        crate::decisions::choose(app, id).await?;
        conn = app.db.acquire().await?;
    }
    // What it learned from the person since, in this repository, shows in it.
    for c in store::unshown_in(&mut conn, &h.root).await? {
        store::show_in(&mut conn, c, id).await?;
    }
    drop(conn);
    keep_task(app, &h, Some(id), &open.root).await?;
    ask(app, id).await.map_err(ApiError::from)?;
    app.publish(kelve_core::views::ServerEvent::Debriefs);
    Ok(Handed {
        debrief: Some(id),
        due: true,
        reason: if new && follows.is_some() {
            format!("It's new since they read its debrief. {}", decided.reason)
        } else {
            decided.reason
        },
        again: !new,
    })
}

/// The person asked for a debrief of a handover anyway (Debrief it, on
/// home): asked for now, whatever their setting. Its id.
pub async fn anyway(app: &Shared, handover: i64) -> ApiResult<i64> {
    let opened = {
        let mut conn = app.db.acquire().await?;
        handovers::get(&mut conn, handover)
            .await?
            .ok_or_else(|| ApiError::not_found("That work isn't kept any more."))?
            .opened
            .ok_or_else(|| ApiError::not_found("That work isn't open in kelve any more."))?
    };
    let open = crate::reader::opened(app, opened).await?;
    on_handover(app, &open, handover, true)
        .await?
        .debrief
        .ok_or_else(|| {
            ApiError::conflict(
                "That work changed nothing new, so there's nothing to debrief: it's all in a debrief already, or changed nothing.",
            )
        })
}

/// Ask it again, for a debrief that failed its checks: waiting for the
/// agent, with its tries forgotten.
pub async fn again(app: &Shared, debrief: i64) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    if !store::debrief_again(&mut conn, debrief).await? {
        return Err(ApiError::conflict(
            "That debrief was sent, so there's nothing to ask again.",
        ));
    }
    // The job put aside after its second try is asked afresh, as asking
    // again under its key does.
    drop(conn);
    ask(app, debrief).await.map_err(ApiError::from)?;
    Ok(())
}

/// The piece of work as a past task, for checks: what was asked, where it
/// started, and what was kept, when it's committed.
async fn keep_task(app: &Shared, h: &Handover, debrief: Option<i64>, root: &Path) -> ApiResult<()> {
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

/// What the person said to their agent in the work handed over: its
/// session's messages, or, as the hook only says which session it was
/// afterwards, those of the session the person last wrote in there.
async fn said_in(app: &Shared, h: &Handover) -> ApiResult<Vec<String>> {
    let session = if h.session.is_empty() {
        let mut conn = app.db.acquire().await?;
        handovers::last_session(&mut conn, &h.root)
            .await?
            .unwrap_or_default()
    } else {
        h.session.clone()
    };
    messages_of(app, &session).await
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
    (!text.is_empty()).then(|| kelve_core::text::clip(&text, SKILL))
}

/// The person's skills that applied to the work: Everywhere, the skill for
/// each kind of work its files are, and the project's, whole; and the
/// names a choice's `skill:` is checked against: those, the kinds of work
/// and Everywhere, and the first skill the first question goes into, which
/// kelve makes as their first part goes in.
pub fn skills_for(app: &Shared, root: &str, paths: &[&str]) -> (String, Vec<String>) {
    let kinds: Vec<&str> = paths
        .iter()
        .filter_map(|p| kind_of(p))
        .map(|k| k.name())
        .collect();
    let mut out = String::new();
    let mut names = Vec::new();
    for s in files::all(app, Some(root)) {
        let applies =
            !s.root.is_empty() || s.name == "everywhere" || kinds.contains(&s.name.as_str());
        if !applies || out.len() >= SKILLS {
            continue;
        }
        out.push_str(&fence_with(
            "skill",
            &[("name", &s.name)],
            &kelve_core::text::clip(&kelve_core::redact::redact(&s.text), SKILL),
        ));
        out.push('\n');
        names.push(s.name.clone());
    }
    // A kind of work the change is in, and everywhere, can be named before
    // it has a skill: kelve makes it as the first part goes in ("It goes
    // into Rust, your agent's first skill").
    let first = app.settings().first_skill.clone();
    for kind in kinds
        .iter()
        .copied()
        .chain([WorkKind::Everywhere.name()])
        .chain(first.as_deref())
    {
        if !names.iter().any(|n| n == kind) {
            names.push(kind.to_string());
        }
    }
    (out, names)
}

/// The job's material: the change as it was handed over, what was said,
/// the skills that applied, the project's instructions, and the debrief so
/// far when it's brought up to date.
async fn material(app: &Shared, d: &debriefs::Debrief, h: &Handover) -> ApiResult<Value> {
    // Only what no other debrief covered: the rest is debriefed already.
    let handed = {
        let mut conn = app.db.acquire().await?;
        handovers::new_files(&mut conn, h.id).await?
    };
    let left_out = usize::try_from(h.files)
        .unwrap_or_default()
        .saturating_sub(handed.len());
    let root = Path::new(&h.root).to_path_buf();
    let paths: Vec<&str> = handed.iter().map(|f| f.path.as_str()).collect();
    let instructions: Vec<String> = INSTRUCTIONS
        .iter()
        .filter_map(|rel| {
            project_file(&root, rel).map(|t| fence_with("project-file", &[("file", rel)], &t))
        })
        .collect();
    let said = request_of(app, &h.session).await?;
    let (added, removed): (i64, i64) = handed
        .iter()
        .fold((0, 0), |(a, r), f| (a + f.added, r + f.removed));
    let (skills, skill_names) = skills_for(app, &h.root, &paths);
    let project_files = instructions.join("\n");
    // What's given whole, then the change and the debrief so far in the
    // room that leaves: the change first, cut to fit, then the debrief.
    let fixed = h.said.len() + said.len() + skills.len() + project_files.len() + 1_000;
    let so_far = d
        .markdown
        .clone()
        .filter(|_| d.state != "sent")
        .unwrap_or_default();
    let for_change = MATERIAL
        .saturating_sub(fixed + so_far.len())
        .clamp(LEAST_CHANGE, CHANGE);
    let (change, change_cut) = fit_change(&handed, for_change);
    let for_debrief = MATERIAL
        .saturating_sub(fixed + change.len())
        .max(LEAST_DEBRIEF);
    let debrief_cut = (so_far.len() > for_debrief).then(|| {
        "The debrief so far is cut short, so the material fits: keep each choice's title as it was, and write the rest afresh.".to_string()
    });
    let so_far = kelve_core::text::clip(&so_far, for_debrief);
    let covered_note = (left_out > 0).then(|| {
        format!(
            "Only what no earlier debrief covered is shown: {left_out} of the {} files handed over were debriefed already, and are left out, as are the parts of files that were.",
            h.files
        )
    });
    let cut: Vec<String> = [covered_note, change_cut, debrief_cut]
        .into_iter()
        .flatten()
        .collect();
    Ok(json!({
        "work": {
            "title": h.title,
            "files": handed.len(),
            "added": added,
            "removed": removed,
            "cut": h.cut,
        },
        "youSaid": (!h.said.is_empty()).then(|| fence("said", &h.said)),
        "change": fence_with("change", &[("shown", &h.change)], &change),
        "said": (!said.is_empty()).then(|| fence("said", &said)),
        "skills": Some(skills).filter(|s| !s.is_empty()),
        "projectFiles": Some(project_files).filter(|p| !p.is_empty()),
        "debrief": Some(so_far).filter(|m| !m.is_empty()).map(|m| fence("debrief", &m)),
        "cut": (!cut.is_empty()).then(|| cut.join(" ")),
        "firstSkill": app.settings().first_skill.as_deref().and_then(kelve_core::skills::work::WorkKind::of).map(|w| w.label()),
        "askedHow": d.asked_how,
        // kelve's own, to check the answer: never given to the agent. Every
        // handover rolled into the debrief, so what it says of earlier work
        // can stay.
        "changed": changed_in(app, d.id, &handed).await?,
        "given": { "skills": skill_names, "lines": added + removed, "own": own_of(&handed, &h.root) },
    }))
}

/// What the change makes its project's own, which a choice's question, ways
/// and heading may not name: the names its added lines define, its files,
/// the numbers it writes and the project's folder.
fn own_of(handed: &[HandedFile], root: &str) -> kelve_core::own::Own {
    let hunks: Vec<(String, Vec<(u32, String)>)> = handed
        .iter()
        .map(|f| {
            let added = hunks_of(f)
                .iter()
                .flat_map(|h| &h.lines)
                .filter(|l| l.kind == "added")
                .map(|l| (l.new.unwrap_or(0), l.text.clone()))
                .collect();
            (f.path.clone(), added)
        })
        .collect();
    let project = Path::new(root)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    kelve_core::own::Own::of(
        hunks.iter().map(|(p, lines)| {
            (
                p.as_str(),
                lines.iter().map(|(n, t)| (*n, t.as_str())).collect(),
            )
        }),
        [project],
    )
}

/// The ask's key: the debrief and the handover it's of, so more on the same
/// work asks afresh.
fn key(debrief: i64, handover: i64, asked_how: bool) -> String {
    let more = if asked_how { ":how" } else { "" };
    format!("debrief:{debrief}:{handover}{more}")
}

/// Asks the agent for a debrief, or, once it's handed in, keeps it.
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
    if d.found {
        return crate::decisions::start(app, &d, &h).await;
    }
    let key = key(d.id, h.id, d.asked_how);
    // Asks for this debrief of earlier handovers of the work are let go.
    {
        let mut conn = app.db.acquire().await?;
        let older: Vec<(i64,)> = sqlx::query_as(
            "select id from asks where key like ? and key != ? and state in ('waiting', 'taken')",
        )
        .bind(format!("debrief:{}:%", d.id))
        .bind(&key)
        .fetch_all(&mut *conn)
        .await?;
        for (id,) in older {
            asks::drop(&mut conn, id).await?;
        }
    }
    let material = material(app, &d, &h).await.map_err(fail)?;
    let title = if h.title.is_empty() {
        "the work"
    } else {
        &h.title
    };
    let answer = agent::ask(
        app,
        &key,
        Ask {
            kind: kelve_core::instructions::DEBRIEF,
            about: format!("Debriefing {title}"),
            opened: h.opened,
            material,
            schema: schema(),
            priority: Priority::Now,
            follows: None,
        },
        Resume::job(
            v2jobs::DEBRIEF,
            // Keyed by the handover, as `v2jobs::queue` keys it.
            format!("{}:{}", v2jobs::DEBRIEF, h.id),
            json!({ "handover": h.id, "debrief": d.id, "opened": h.opened }),
        ),
    )
    .await?;
    let Some(answer) = answer else {
        // Written now, while the agent remembers why: ahead of anything
        // else waiting, as Do next puts a job.
        let mut conn = app.db.acquire().await?;
        if let Some(row) = asks::by_key(&mut conn, &key)
            .await?
            .filter(|r| r.state == "waiting")
        {
            asks::first(&mut conn, &[row.id]).await?;
        }
        return Ok(Then::Done);
    };
    keep(app, &d, &h, &answer.value, &answer.material).await?;
    Ok(Then::Done)
}

/// Keeps the agent's debrief: its text, its size, and its decisions, each
/// keeping the person's call when it's the same decision as before.
async fn keep(
    app: &Shared,
    d: &debriefs::Debrief,
    h: &Handover,
    value: &Value,
    material: &Value,
) -> pipeline::Result<()> {
    let text = value["debrief"].as_str().unwrap_or_default();
    let changed: Vec<Changed> =
        serde_json::from_value(material["changed"].clone()).unwrap_or_default();
    let read = match debrief::read(text, &changed) {
        Ok(read) => read,
        Err(problems) => {
            // Checked as it was handed in: only a change to the checks gets here.
            let mut conn = app.db.acquire().await?;
            store::debrief_failed(&mut conn, d.id, &problems.join(" ")).await?;
            return Ok(());
        }
    };
    // How big what it's of is: what's new in the handover, as the material had it.
    let files = material["work"]["files"].as_u64().unwrap_or(h.files as u64) as usize;
    let lines = material["work"]["added"].as_i64().unwrap_or(h.added)
        + material["work"]["removed"].as_i64().unwrap_or(h.removed);
    let large = files > LARGE_FILES
        || lines > LARGE_LINES
        || read.decisions.iter().any(|x| x.part.is_some());
    let decisions: Vec<(String, String, String, String, String, &str, u32)> = read
        .items()
        .map(|x| {
            let origin = match x.from {
                debrief::Origin::Own => "own",
                debrief::Origin::Said => "said",
                debrief::Origin::Edit => "edit",
            };
            let lines: Vec<Value> = x
                .lines
                .iter()
                .flat_map(|l| {
                    if l.ranges.is_empty() {
                        vec![json!({ "path": l.path })]
                    } else {
                        l.ranges
                            .iter()
                            .map(|r| json!({ "path": l.path, "from": r.from, "to": r.to }))
                            .collect()
                    }
                })
                .collect();
            (
                x.title.clone(),
                origin.to_string(),
                Value::Array(lines).to_string(),
                x.part.clone().unwrap_or_default(),
                x.ask.clone().unwrap_or_default(),
                x.kind(),
                x.size(),
            )
        })
        .collect();
    // Kept in one go: a debrief reads as ready only with its decisions, so
    // the hand-in, waiting for its question (`api::agent::question_of`),
    // never finds it ready with none yet.
    let mut tx = app.db.begin().await?;
    debriefs::written(
        &mut tx,
        d.id,
        &read.title,
        if large { "large" } else { "small" },
        text,
    )
    .await?;
    let new: Vec<debriefs::NewDecision<'_>> = decisions
        .iter()
        .enumerate()
        .map(
            |(n, (title, origin, lines, part, question, kind, size))| debriefs::NewDecision {
                number: n as i64 + 1,
                title,
                origin,
                lines,
                part,
                question,
                kind,
                size: i64::from(*size),
            },
        )
        .collect();
    debriefs::keep_decisions(&mut tx, d.id, &new).await?;
    debriefs::adopt_caught(&mut tx, d.id, &d.root).await?;
    tx.commit().await?;
    app.publish(kelve_core::views::ServerEvent::Debriefs);
    app.publish(kelve_core::views::ServerEvent::Asks);
    Ok(())
}

/// The pipeline job: asks for the debrief its payload names, or keeps it.
pub async fn job(app: &Shared, payload: &Value) -> pipeline::Result<Then> {
    match payload["debrief"].as_i64() {
        Some(id) => ask(app, id).await,
        None => Ok(Then::Done),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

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
    fn a_handovers_lines_are_read_as_the_debrief_is_checked() {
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
        let text = change_text(&files, CHANGE);
        assert!(text.contains("--- src/a.rs (modified, +2 -1)"), "{text}");
        assert!(text.contains("    2 +   new()"), "{text}");
        assert!(text.contains("  (2) -   old()"), "{text}");
        let due = due_files(&files);
        assert_eq!(due[0].status, due::Status::Modified);
        assert!(!due[0].whitespace_only);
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
        let whole = change_text(&files, usize::MAX);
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

    #[test]
    fn a_debrief_whose_lines_arent_in_the_change_goes_back() {
        let material =
            json!({ "changed": [{ "path": "src/a.rs", "ranges": [{ "from": 2, "to": 3 }] }] });
        let text = |lines: &str| json!({ "debrief": format!("---\nkelve: debrief/1\ntitle: New calls\n---\n\n## What it did\n\nIt [calls new](src/a.rs:2-3).\n\n## How it works\n\n`a()` calls `new()`.\n\n## Decisions\n\n### Call new, not old\n- from: its own call\n- lines: {lines}\n- could have: kept old\n- rests on: Refactoring\n\n[Old](src/a.rs:2-3) is going.\n\n## What it rests on\n\n- **Refactoring:** changing code without changing what it does.\n") });
        assert_eq!(shape(&material, &text("src/a.rs 2-3"), 0), Ok(()));
        let wrong = shape(&material, &text("src/a.rs 40-41"), 0).unwrap_err();
        assert!(wrong.starts_with("Fix the debrief"), "{wrong}");
    }

    #[test]
    fn a_debrief_is_checked_against_what_came_with_the_job() {
        let material = json!({
            "changed": [{ "path": "src/a.rs", "ranges": [{ "from": 1, "to": 40 }] }],
            "given": { "skills": ["rust"], "lines": 40 },
            "askedHow": false,
        });
        let summary = "---\nkelve: debrief/1\ntitle: New calls\n---\n\n## What it did\n\nEvery call now [goes through new](src/a.rs:2-3), so the old path is never taken again.\n";
        // A real change with no choice goes back once, then passes as it is.
        let first = shape(&material, &json!({ "debrief": summary }), 0).unwrap_err();
        assert!(first.contains("there's no choice"), "{first}");
        assert_eq!(shape(&material, &json!({ "debrief": summary }), 1), Ok(()));
        let choice = format!(
            "{summary}\n## How it went about it\n\n### Call new, not old\n- lines: src/a.rs 2-3\n- could have: kept old\n- skill: python\n- ask: When is a rewrite worth it, rather than a patch?\n- draft: A rewrite when the old path is going; a patch until then.\n- way: a rewrite when the old path is going [as here](src/a.rs:2-3)\n- way: a patch, until it hurts\n- heading: Rewrites or patches\n- section: How you like it\n\n[Old](src/a.rs:2-3) is going, and every caller that stayed on it would have to move later, one at a time.\n"
        );
        let wrong = shape(&material, &json!({ "debrief": choice }), 0).unwrap_err();
        assert!(
            wrong.contains("isn't one of the skills given: rust"),
            "{wrong}"
        );
        assert_eq!(
            shape(
                &material,
                &json!({ "debrief": choice.replace("skill: python", "skill: rust") }),
                0
            ),
            Ok(())
        );
        // A question about the project's own code goes back, as the job's
        // material says what's its own.
        let own = json!({
            "changed": material["changed"],
            "given": { "skills": ["rust"], "lines": 40, "own": kelve_core::own::Own::of(
                [("src/a.rs", vec![(2, "fn call_new_path() {}")])], ["fetcher"]) },
            "askedHow": false,
        });
        let theirs = choice.replace("skill: python", "skill: rust").replace(
            "When is a rewrite worth it, rather than a patch?",
            "Should `call_new_path` replace the old one?",
        );
        let found = shape(&own, &json!({ "debrief": theirs }), 0).unwrap_err();
        assert!(
            found.contains("names call_new_path, which is this project's own"),
            "{found}"
        );
    }
}
