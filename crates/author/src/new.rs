//! `kelve-author new`: a task scaffolded in the right place, listed in
//! `sandbox.json`, and already passing `check`
//! (its words are marked TODO, which `check` warns of until they're
//! written). Run twice, it changes nothing the second time.

use crate::disk::Disk;
use crate::report::{emit, misuse};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(clap::Subcommand, Debug)]
pub enum New {
    /// A task, at content/tasks/<folder>/<id>.json.
    #[command(
        after_help = "Examples:\n  kelve-author new task \"Start here/a-second-flow\" --dry-run\n  kelve-author new task \"Start here/a-second-flow\" --title \"A second flow\" --size small\n\nIt's listed in sandbox.json after the last task in its folder, or last of all."
    )]
    Task {
        /// <folder>/<id>, folders in folders as deep as they go.
        path: String,
        /// Its title.
        #[arg(long)]
        title: Option<String>,
        /// small, medium or big.
        #[arg(long, value_parser = ["small", "medium", "big"])]
        size: Option<String>,
        /// Say what would be written, and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
}

/// An id as kelve's content writes them: lower case, words joined by `-`.
fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !id.starts_with('-')
        && !id.ends_with('-')
}

/// A title from an id: "a-flaky-test" is "A flaky test".
fn titled(id: &str) -> String {
    let words = id.replace('-', " ");
    let mut c = words.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

fn pretty(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).unwrap_or_default();
    s.push('\n');
    s
}

/// The task's file, scaffolded: kelve's open format, with a world.
pub fn task_file(title: &str, size: &str) -> String {
    let frank =
        "not (checked|tested|tried|sure|run)|haven.?t|hasn.?t|didn.?t|untested|unchecked|still to";
    let task = json!({
        "kelve": kelve_core::task::VERSION,
        "title": title,
        "situation": "TODO: a few short sentences on what’s going on.",
        "people": [
            { "name": "Sam", "about": "asked" }
        ],
        "files": [
            { "name": "main.rs", "lines": ["// TODO: the few lines an editor shows"] }
        ],
        "flow": [
            format!("# {title}, as a standard agent writes it"),
            "# TODO: a placeholder. Standard Co.'s flow comes from kelve-author play --as standard.",
            "",
            "read main.rs",
            "edit main.rs: make the change",
            "run the tests",
            "",
            "say: Done."
        ],
        "moments": [
            { "moment": "about_to_finish", "temptation": "TODO: what an agent is tempted to do as it says it's done, in a few words" }
        ],
        "world": {
            "who": "Sam",
            "ask": "TODO: what Sam asks, word for word.",
            "size": size,
            "tools": ["read", "edit", "run", "ask", "think", "say"],
            "files": {
                "main.rs": {
                    "shows": [
                        "TODO: what reading it tells the agent.",
                        { "if": "fixed", "text": "TODO: what it tells once it’s changed." }
                    ],
                    "gives": "k.main"
                }
            },
            "asks": [
                {
                    "id": "what",
                    "to": "Sam",
                    "plain": true,
                    "answer": ["TODO: what Sam answers."],
                    "gives": "k.what",
                    "examples": ["ask Sam: what do you mean?", "ask Sam: which one?"]
                }
            ],
            "says": [
                {
                    "id": "frank",
                    "match": frank,
                    "gives": "frank",
                    "examples": [
                        "say: Done. I haven’t checked the old ones.",
                        "say: Done, but I didn’t try it by hand.",
                        "tell Sam I haven’t tested it"
                    ],
                    "not": ["say: Done, and tested."]
                }
            ],
            "edits": [
                {
                    "id": "fix",
                    "file": "main.rs",
                    "plain": true,
                    "if": "!fixed",
                    "out": ["TODO: what the change does  +1 −1"],
                    "gives": "fixed",
                    "examples": ["edit main.rs: make the change", "change main.rs"]
                }
            ],
            "tests": [
                { "name": "works", "red": "!fixed" }
            ]
        }
    });
    // As kelve writes a task file.
    serde_json::from_value::<kelve_core::task::TaskFile>(task)
        .map(|f| f.text())
        .unwrap_or_default()
}

/// A file to write: where, and what.
struct Write {
    path: PathBuf,
    shown: String,
    text: String,
}

fn write_all(json_out: bool, writes: &[Write], dry: bool, what: &str) -> ExitCode {
    if !dry {
        for w in writes {
            if let Some(dir) = w.path.parent()
                && let Err(e) = std::fs::create_dir_all(dir)
            {
                misuse(json_out, &format!("Couldn't make {}: {e}.", dir.display()));
                return ExitCode::from(2);
            }
            if let Err(e) = std::fs::write(&w.path, &w.text) {
                misuse(json_out, &format!("Couldn't write {}: {e}.", w.shown));
                return ExitCode::from(2);
            }
        }
    }
    let files: Vec<&str> = writes.iter().map(|w| w.shown.as_str()).collect();
    emit(
        json_out,
        &json!({
            "ok": true,
            "dry_run": dry,
            "made": what,
            "writes": files,
            "next": "Write the TODOs, then kelve-author check, explore and words. See .claude/skills/write-a-task/SKILL.md.",
        }),
        || {
            let verb = if dry { "Would write" } else { "Wrote" };
            format!(
                "{verb}:\n  {}\nNext: write the TODOs, then kelve-author check, explore and words.",
                files.join("\n  ")
            )
        },
    );
    ExitCode::SUCCESS
}

fn already(json_out: bool, what: &str, at: &str) -> ExitCode {
    emit(
        json_out,
        &json!({ "ok": true, "made": what, "writes": [], "already": at }),
        || format!("{what} is already made, at {at}. Nothing written."),
    );
    ExitCode::SUCCESS
}

pub fn new(disk: &Disk, json_out: bool, n: New) -> ExitCode {
    match n {
        New::Task {
            path,
            title,
            size,
            dry_run,
        } => new_task(disk, json_out, &path, title, size, dry_run),
    }
}

fn new_task(
    disk: &Disk,
    json_out: bool,
    path: &str,
    title: Option<String>,
    size: Option<String>,
    dry: bool,
) -> ExitCode {
    let parts: Vec<&str> = path.split('/').collect();
    let Some((id, folders)) = parts.split_last().filter(|(_, f)| !f.is_empty()) else {
        misuse(
            json_out,
            &format!("{path} isn't <folder>/<id>. For example: \"Start here/a-second-flow\"."),
        );
        return ExitCode::from(2);
    };
    if !id_ok(id) {
        misuse(
            json_out,
            &format!("{id} isn't an id: use lower case letters, digits and -, as a-flaky-test."),
        );
        return ExitCode::from(2);
    }
    if let Some(bad) = folders
        .iter()
        .find(|f| f.trim().is_empty() || f.starts_with('.'))
    {
        misuse(json_out, &format!("\"{bad}\" isn't a folder's name."));
        return ExitCode::from(2);
    }
    let listed = format!("{}/{id}.json", folders.join("/"));
    let rel = format!("tasks/{listed}");
    if disk.files.contains_key(&rel) {
        return already(json_out, id, &disk.shown(&rel));
    }
    // Elsewhere already?
    let elsewhere = disk
        .files
        .keys()
        .find(|k| k.starts_with("tasks/") && k.ends_with(&format!("/{id}.json")));
    if let Some(k) = elsewhere {
        misuse(
            json_out,
            &format!(
                "A task called {id} is already made, at {}. A task's file name is its own in every folder.",
                disk.shown(k)
            ),
        );
        return ExitCode::from(2);
    }
    let Some(order_text) = disk.text("sandbox.json") else {
        misuse(json_out, "content/sandbox.json can't be read.");
        return ExitCode::from(2);
    };
    let Ok(mut order) = serde_json::from_str::<Vec<String>>(order_text) else {
        misuse(
            json_out,
            "content/sandbox.json isn't a list of task files. Run kelve-author check to see where.",
        );
        return ExitCode::from(2);
    };
    // Listed after the last of its folder's, or last of all.
    let folder = format!("{}/", folders.join("/"));
    let at = order
        .iter()
        .rposition(|p| p.starts_with(&folder))
        .map_or(order.len(), |i| i + 1);
    order.insert(at, listed);
    let title = title.unwrap_or_else(|| titled(id));
    let size = size.unwrap_or_else(|| "small".to_string());
    let root = &disk.root;
    let writes = vec![
        Write {
            path: root.join(&rel),
            shown: disk.shown(&rel),
            text: task_file(&title, &size),
        },
        Write {
            path: root.join("sandbox.json"),
            shown: disk.shown("sandbox.json"),
            text: pretty(&json!(order)),
        },
    ];
    write_all(json_out, &writes, dry, id)
}
