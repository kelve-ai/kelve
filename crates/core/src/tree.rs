//! The sandbox as the person arranges it: folders and tasks, as a tree.
//! kelve's own tasks start in the folders they're built in ("Start here",
//! "Bigger changes"); the person's own come in beside them, and anything
//! can be renamed, moved and put in order, folders in folders as deep as
//! they like. Only what's theirs can be deleted. Nothing here counts
//! what's done.
//!
//! The store keeps the tree as rows ([`Node`]); this works out what to add
//! when kelve has a task the tree hasn't, what a move does, what deleting
//! takes, a task file's place when a folder is exported, and where each
//! file of a folder that's imported goes. No IO, and nothing panics on bad
//! input: names and paths that come in are made safe here.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::task::{Content, FileProblem, TaskFile};

/// A folder or a task in the tree, as the store keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub id: i64,
    /// The folder it's in: none at the top.
    pub parent: Option<i64>,
    /// Its place among what's in that folder, smallest first.
    pub place: i64,
    pub name: String,
    /// A task's id: kelve's own, or `own-<n>`. None for a folder.
    pub task: Option<String>,
    /// For a folder kelve made: the folder it is in `content/tasks/`,
    /// where its new tasks go.
    pub builtin: Option<String>,
}

impl Node {
    pub fn folder(&self) -> bool {
        self.task.is_none()
    }
}

/// Whether a task is one of the person's own.
pub fn own(task: &str) -> bool {
    task.starts_with(OWN)
}

/// How a task of the person's own is named: `own-` and a number.
pub const OWN: &str = "own-";

/// Something to add to the tree for a task of kelve's it hasn't got: a
/// folder (by its path in `content/tasks/`, the folder it's in, and its
/// name), then a task, in that folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Add {
    Folder {
        path: String,
        parent: Option<String>,
        name: String,
    },
    Task {
        task: String,
        folder: String,
        name: String,
    },
}

/// What to add so the tree has every task of kelve's: each one it hasn't
/// got, in the folder kelve made for it, with that folder (and those it's
/// in) where they're gone. In order: a folder before what goes in it. A
/// task the person moved stays where they put it.
pub fn to_add(nodes: &[Node], content: &Content) -> Vec<Add> {
    let have: BTreeSet<&str> = nodes.iter().filter_map(|n| n.task.as_deref()).collect();
    let mut folders: BTreeSet<String> = nodes.iter().filter_map(|n| n.builtin.clone()).collect();
    let mut out = Vec::new();
    for t in &content.tasks {
        if have.contains(t.id.as_str()) || t.folder.is_empty() {
            continue;
        }
        for n in 1..=t.folder.len() {
            let path = t.folder[..n].join("/");
            if folders.insert(path.clone()) {
                out.push(Add::Folder {
                    path,
                    parent: (n > 1).then(|| t.folder[..n - 1].join("/")),
                    name: t.folder[n - 1].clone(),
                });
            }
        }
        out.push(Add::Task {
            task: t.id.clone(),
            folder: t.folder.join("/"),
            name: t.id.clone(),
        });
    }
    out
}

/// Tasks in the tree that are no more: kelve's own it no longer has, or
/// the person's own whose file has gone. Their places go.
pub fn gone(nodes: &[Node], content: &Content, own_tasks: &BTreeSet<String>) -> Vec<i64> {
    nodes
        .iter()
        .filter(|n| {
            n.task.as_deref().is_some_and(|t| {
                if own(t) {
                    !own_tasks.contains(t)
                } else {
                    content.task(t).is_none()
                }
            })
        })
        .map(|n| n.id)
        .collect()
}

/// A folder or a task, as the sandbox lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "SandboxNode")]
pub struct Shown {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    /// A task's id, for `/api/tasks/{id}`; none for a folder.
    pub task: Option<String>,
    /// A task's title, as its file has it.
    pub title: Option<String>,
    /// kelve's own: it can be moved and renamed, never deleted.
    pub builtin: bool,
    /// What's in a folder, in order.
    pub kids: Vec<Shown>,
}

/// The tree, as the sandbox lists it: the top's folders and tasks, each
/// folder with what's in it, in order. A task kelve can't name (its title)
/// isn't listed.
pub fn shown(nodes: &[Node], title: &dyn Fn(&str) -> Option<String>) -> Vec<Shown> {
    let by_parent = children(nodes);
    fn walk(
        parent: Option<i64>,
        by_parent: &BTreeMap<Option<i64>, Vec<&Node>>,
        title: &dyn Fn(&str) -> Option<String>,
        depth: usize,
    ) -> Vec<Shown> {
        let Some(kids) = by_parent.get(&parent) else {
            return Vec::new();
        };
        kids.iter()
            .filter_map(|n| {
                let t = match &n.task {
                    Some(id) => Some(title(id)?),
                    None => None,
                };
                Some(Shown {
                    id: n.id,
                    name: n.name.clone(),
                    task: n.task.clone(),
                    builtin: n.builtin.is_some() || n.task.as_deref().is_some_and(|t| !own(t)),
                    kids: if n.folder() && depth < DEEPEST {
                        walk(Some(n.id), by_parent, title, depth + 1)
                    } else {
                        Vec::new()
                    },
                    title: t,
                })
            })
            .collect()
    }
    walk(None, &by_parent, title, 0)
}

/// The deepest folders go: deeper is never shown, moved into or made.
pub const DEEPEST: usize = 24;

/// What's in each folder (none: the top), in order.
fn children(nodes: &[Node]) -> BTreeMap<Option<i64>, Vec<&Node>> {
    let ids: BTreeSet<i64> = nodes.iter().map(|n| n.id).collect();
    let mut by: BTreeMap<Option<i64>, Vec<&Node>> = BTreeMap::new();
    for n in nodes {
        // A node whose folder isn't there is at the top.
        let parent = n.parent.filter(|p| ids.contains(p));
        by.entry(parent).or_default().push(n);
    }
    for list in by.values_mut() {
        list.sort_by_key(|n| (n.place, n.id));
    }
    by
}

/// The folders a node is in, outermost first, by name.
pub fn path(nodes: &[Node], id: i64) -> Vec<String> {
    let by: BTreeMap<i64, &Node> = nodes.iter().map(|n| (n.id, n)).collect();
    let mut out = Vec::new();
    let mut at = by.get(&id).and_then(|n| n.parent);
    while let Some(p) = at {
        // A tree is never deeper than it has nodes: a loop in it ends.
        let Some(n) = by.get(&p).filter(|_| out.len() <= nodes.len()) else {
            break;
        };
        out.push(n.name.clone());
        at = n.parent;
    }
    out.reverse();
    out
}

/// The node a task is at.
pub fn of_task<'a>(nodes: &'a [Node], task: &str) -> Option<&'a Node> {
    nodes.iter().find(|n| n.task.as_deref() == Some(task))
}

/// Where something is moved: into a folder (last in it), or before or
/// after another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, rename = "MoveWhere")]
pub enum Where {
    Into,
    Before,
    After,
}

/// What a move does: each node whose folder or place changes, with its new
/// folder and place. `to` none is the top (only `into` it). A folder can't
/// go into itself or anything in it.
pub fn moved(
    nodes: &[Node],
    id: i64,
    to: Option<i64>,
    at: Where,
) -> Result<Vec<(i64, Option<i64>, i64)>, String> {
    let find = |x: i64| nodes.iter().find(|n| n.id == x);
    let Some(node) = find(id) else {
        return Err("There's nothing there to move. Reload the sandbox and try again.".into());
    };
    let (parent, anchor) = match (to, at) {
        (None, Where::Into) => (None, None),
        (None, _) => {
            return Err("Move it into a folder, or before or after something.".into());
        }
        (Some(t), Where::Into) => {
            let Some(target) = find(t) else {
                return Err("That folder isn't there. Reload the sandbox and try again.".into());
            };
            if !target.folder() {
                return Err("A task can only go into a folder.".into());
            }
            (Some(t), None)
        }
        (Some(t), _) => {
            let Some(target) = find(t) else {
                return Err("That isn't there. Reload the sandbox and try again.".into());
            };
            if t == id {
                return Ok(Vec::new());
            }
            (target.parent, Some(t))
        }
    };
    // Not into itself, nor anything in it.
    let mut up = parent;
    let mut steps = 0;
    while let Some(p) = up {
        if p == id {
            return Err("A folder can't go inside itself.".into());
        }
        steps += 1;
        if steps > nodes.len() {
            break;
        }
        up = find(p).and_then(|n| n.parent);
    }
    if node.folder() && parent.is_some_and(|p| path(nodes, p).len() + 1 >= DEEPEST) {
        return Err("That's as deep as folders go.".into());
    }
    let by = children(nodes);
    let mut order: Vec<i64> = by
        .get(&parent)
        .map(|l| l.iter().map(|n| n.id).filter(|x| *x != id).collect())
        .unwrap_or_default();
    let i = match (anchor, at) {
        (Some(a), Where::Before) => order.iter().position(|x| *x == a).unwrap_or(order.len()),
        (Some(a), Where::After) => order
            .iter()
            .position(|x| *x == a)
            .map_or(order.len(), |p| p + 1),
        _ => order.len(),
    };
    order.insert(i, id);
    Ok(order
        .into_iter()
        .enumerate()
        .filter_map(|(place, x)| {
            let place = i64::try_from(place).unwrap_or(i64::MAX);
            let n = find(x)?;
            (n.parent != parent || n.place != place || x == id).then_some((x, parent, place))
        })
        .collect())
}

/// The next place at the end of a folder (none: the top).
pub fn next_place(nodes: &[Node], parent: Option<i64>) -> i64 {
    nodes
        .iter()
        .filter(|n| n.parent == parent)
        .map(|n| n.place + 1)
        .max()
        .unwrap_or(0)
}

/// The longest name a folder or task has.
pub const LONGEST_NAME: usize = 80;

/// A name as it's kept: on one line, without what a file's name can't
/// hold (`/`, `\`, `:` and the like), and not too long. None when nothing
/// is left of it.
pub fn name(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut out = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let out_trimmed = out.trim_matches('.').trim().to_string();
    out = out_trimmed;
    if out.chars().count() > LONGEST_NAME {
        out = out
            .chars()
            .take(LONGEST_NAME)
            .collect::<String>()
            .trim()
            .to_string();
    }
    (!out.is_empty()).then_some(out)
}

/// What deleting a node takes: it and everything in it, and the person's
/// own tasks among them. kelve's own can't be deleted: a folder holding
/// any is refused, with what to do.
pub fn removal(nodes: &[Node], id: i64) -> Result<(Vec<i64>, Vec<String>), String> {
    let Some(node) = nodes.iter().find(|n| n.id == id) else {
        return Err("There's nothing there to delete. Reload the sandbox and try again.".into());
    };
    let mut all = vec![node];
    let mut i = 0;
    while i < all.len() && all.len() <= nodes.len() {
        let here = all[i].id;
        all.extend(nodes.iter().filter(|n| n.parent == Some(here)));
        i += 1;
    }
    if node.builtin.is_some() {
        return Err(
            "This folder is kelve's own, so it stays. Rename it, or move it, as you like.".into(),
        );
    }
    if let Some(t) = &node.task
        && !own(t)
    {
        return Err("This task is kelve's own, so it stays. Move it where you like.".into());
    }
    if all
        .iter()
        .any(|n| n.builtin.is_some() || n.task.as_deref().is_some_and(|t| !own(t)))
    {
        return Err(
            "This folder holds some of kelve's own tasks, which stay. Move them out, then delete it."
                .into(),
        );
    }
    let ids = all.iter().map(|n| n.id).collect();
    let tasks = all.iter().filter_map(|n| n.task.clone()).collect();
    Ok((ids, tasks))
}

/// A folder's task files as an export has them: each one's path, from the
/// folder itself (`Start here/your-first-flow.json`), and its text. `from`
/// none is the whole sandbox, without a folder of its own. The same path
/// twice is told apart with a number.
pub fn export(
    nodes: &[Node],
    from: Option<i64>,
    text: &dyn Fn(&str) -> Option<String>,
) -> Vec<(String, String)> {
    let by = children(nodes);
    let named = |n: &Node| name(&n.name).unwrap_or_else(|| "untitled".into());
    fn walk(
        at: Option<i64>,
        prefix: &str,
        by: &BTreeMap<Option<i64>, Vec<&Node>>,
        named: &dyn Fn(&Node) -> String,
        out: &mut Vec<(String, String)>,
        depth: usize,
    ) {
        if depth > DEEPEST {
            return;
        }
        for n in by.get(&at).map(Vec::as_slice).unwrap_or_default() {
            match &n.task {
                Some(t) => out.push((format!("{prefix}{}.json", named(n)), t.clone())),
                None => walk(
                    Some(n.id),
                    &format!("{prefix}{}/", named(n)),
                    by,
                    named,
                    out,
                    depth + 1,
                ),
            }
        }
    }
    // Each task's path, and its id.
    let mut found: Vec<(String, String)> = Vec::new();
    match from.map(|f| nodes.iter().find(|n| n.id == f)) {
        None => walk(None, "", &by, &named, &mut found, 0),
        Some(None) => {}
        Some(Some(n)) => match &n.task {
            // A task alone: its file.
            Some(t) => found.push((format!("{}.json", named(n)), t.clone())),
            None => walk(
                Some(n.id),
                &format!("{}/", named(n)),
                &by,
                &named,
                &mut found,
                0,
            ),
        },
    }
    // The same path twice is told apart with a number.
    let mut taken = BTreeSet::new();
    let mut out = Vec::new();
    for (path, task) in found {
        let Some(body) = text(&task) else { continue };
        let stem = path.strip_suffix(".json").unwrap_or(&path).to_string();
        let mut p = path;
        let mut n = 2;
        while !taken.insert(p.to_lowercase()) {
            p = format!("{stem} {n}.json");
            n += 1;
        }
        out.push((p, body));
    }
    out
}

/// A file that came in with an import: its path within what was chosen
/// (`migrations/a-schema-change.json`), and its text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, TS)]
#[ts(export, rename = "ImportedFile")]
pub struct Incoming {
    pub path: String,
    pub text: String,
}

/// A task file to put in, where: the folders it goes in, below the one
/// imported into, its name, and the task, its secrets taken out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    pub folder: Vec<String>,
    pub name: String,
    pub file: TaskFile,
}

/// What an import does: the tasks it puts in, and each file it can't, with
/// what isn't right.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub tasks: Vec<Planned>,
    pub problems: Vec<(String, FileProblem)>,
}

/// The most files one import takes.
pub const MOST_FILES: usize = 500;

/// Where each file of an import goes, and whether it's a task kelve can
/// take (`task::check_file`). Only `.json` files are tasks: others, and
/// hidden ones, are passed over. A path's folders are kept, each named
/// safely; `..` and the like go. Each task is kept as kelve writes it,
/// with any secrets in it taken out (`core::redact`).
pub fn plan(files: &[Incoming]) -> Plan {
    let mut out = Plan::default();
    let mut sorted: Vec<&Incoming> = files.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    for f in sorted.into_iter().take(MOST_FILES) {
        let parts: Vec<&str> = f
            .path
            .split(['/', '\\'])
            .map(str::trim)
            .filter(|p| !p.is_empty() && *p != "." && *p != "..")
            .collect();
        let Some((file, folders)) = parts.split_last() else {
            continue;
        };
        if file.starts_with('.')
            || folders.iter().any(|p| p.starts_with('.'))
            || !file.to_lowercase().ends_with(".json")
        {
            continue;
        }
        let shown = parts.join("/");
        let checked = crate::task::check_file(&f.text);
        let Some(task) = checked.file.filter(|_| checked.problems.is_empty()) else {
            for p in checked.problems {
                out.problems.push((shown.clone(), p));
            }
            continue;
        };
        let stem = &file[..file.len() - ".json".len()];
        let Some(named) = name(stem) else { continue };
        let folder: Vec<String> = folders
            .iter()
            .take(DEEPEST - 1)
            .filter_map(|p| name(p))
            .collect();
        // Secrets out, as the file is read; kept as kelve writes it.
        let value = serde_json::to_value(&task).unwrap_or_default();
        let Ok(task) = serde_json::from_value(crate::redact::redact_value(&value)) else {
            out.problems.push((
                shown,
                FileProblem {
                    code: "unread-without-secrets".into(),
                    line: 1,
                    at: String::new(),
                    says: "It can't be read once the secrets in it are taken out.".into(),
                    fix: "Take the keys and passwords out of it yourself, and import it again."
                        .into(),
                },
            ));
            continue;
        };
        out.tasks.push(Planned {
            folder,
            name: named,
            file: task,
        });
    }
    out
}

// ---------------------------------------------------------------- the API's shapes

/// The sandbox, as it lists: the top's folders and tasks, each folder
/// with what's in it, in order.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SandboxView {
    pub tree: Vec<Shown>,
}

/// What "See the format" shows: kelve's first task, as its file has it
/// without its world (only kelve's own tasks have one), and every moment
/// a task can bring up, with what it means.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct TaskFormat {
    pub example: String,
    pub moments: Vec<MomentMeaning>,
}

/// A moment of kelve's vocabulary, by its name in a task file, and when
/// it is, in words.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct MomentMeaning {
    pub name: String,
    pub means: String,
}

impl TaskFormat {
    /// The format, from kelve's first task's file.
    pub fn of(first: Option<&crate::task::TaskFile>) -> TaskFormat {
        let example = first
            .map(|f| {
                let mut f = f.clone();
                f.world = None;
                f.text()
            })
            .unwrap_or_default();
        TaskFormat {
            example,
            moments: crate::moments::Moment::all()
                .into_iter()
                .map(|m| MomentMeaning {
                    name: m.name(),
                    means: m.shown(),
                })
                .collect(),
        }
    }
}

/// A folder to make: its name, and the folder it goes in (none: the top).
#[derive(Debug, Deserialize, TS)]
#[ts(export, rename = "NewFolder")]
pub struct NewFolder {
    pub name: String,
    #[serde(default, rename = "in")]
    #[ts(rename = "in", type = "number | null")]
    pub inside: Option<i64>,
}

/// A new name.
#[derive(Debug, Deserialize, TS)]
#[ts(export, rename = "Rename")]
pub struct Renamed {
    pub name: String,
}

/// Where to move something: into a folder (none: the top), or before or
/// after something else.
#[derive(Debug, Deserialize, TS)]
#[ts(export, rename = "Move")]
pub struct Moved {
    #[ts(type = "number | null")]
    pub to: Option<i64>,
    #[serde(rename = "where")]
    #[ts(rename = "where")]
    pub at: Where,
}

/// Task files to import, into a folder (none: the top): each one's path
/// within what was chosen, and its text.
#[derive(Debug, Deserialize, TS)]
#[ts(export, rename = "Import")]
pub struct Import {
    #[serde(default)]
    #[ts(type = "number | null")]
    pub into: Option<i64>,
    pub files: Vec<Incoming>,
}

/// A file that couldn't be imported, and what isn't right with it.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct NotImported {
    pub file: String,
    pub problem: FileProblem,
}

/// What an import did: the tasks it put in (their ids), what it couldn't,
/// and the sandbox as it is now.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Imported {
    pub added: Vec<String>,
    pub problems: Vec<NotImported>,
    pub sandbox: SandboxView,
}

#[cfg(test)]
mod tests;
