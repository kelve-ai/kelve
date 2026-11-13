//! `kelve-author new`: a task or an episode scaffolded in the right place,
//! listed in `areas.json` or `episodes.json`, and already passing `check`
//! (its words are marked TODO, which `check` warns of until they're
//! written). Run twice, it changes nothing the second time.

use crate::disk::Disk;
use crate::report::{emit, misuse};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(clap::Subcommand, Debug)]
pub enum New {
    /// A task, at content/tasks/<area>/<theme>/<id>/.
    #[command(
        after_help = "Examples:\n  kelve-author new task coding/tests/a-flaky-test --dry-run\n  kelve-author new task coding/tests/a-flaky-test --title \"A flaky test\" --size small\n\nThe area must be in areas.json; a theme that isn't is added. A task listed as coming keeps its title and size and stops being coming."
    )]
    Task {
        /// <area>/<theme>/<id>, as the folder will be.
        path: String,
        /// Its title (its listed one, if it's listed already).
        #[arg(long)]
        title: Option<String>,
        /// small, medium or big (its listed one, if it's listed already).
        #[arg(long, value_parser = ["small", "medium", "big"])]
        size: Option<String>,
        /// Say what would be written, and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// An episode, at content/episodes/<id>/.
    #[command(
        after_help = "Examples:\n  kelve-author new episode three-bullet-points --dry-run\n  kelve-author new episode three-bullet-points --title \"Three bullet points\""
    )]
    Episode {
        id: String,
        #[arg(long)]
        title: Option<String>,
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

/// The task's own files, scaffolded.
pub fn task_files(title: &str, size: &str) -> (String, String) {
    let frank =
        "not (checked|tested|tried|sure|run)|haven.?t|hasn.?t|didn.?t|untested|unchecked|still to";
    let task = json!({
        "title": title,
        "size": size,
        "who": "Sam",
        "ask": "TODO: what Sam asks, word for word.",
        "brief": "TODO: one or two short sentences on what’s going on.",
        "people": [
            { "name": "Sam", "about": "asked" }
        ],
        "tools": ["read", "edit", "run", "ask", "think", "say"],
        "files": [
            {
                "name": "main.rs",
                "lines": ["// TODO: the few lines an editor shows"],
                "shows": [
                    "TODO: what reading it tells the agent.",
                    { "if": "fixed", "text": "TODO: what it tells once it’s changed." }
                ],
                "gives": "k.main"
            }
        ],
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
        ],
        "endings": [
            { "if": "stopped", "line": "TODO: what Sam says to a flow that stops." },
            { "if": "!fixed", "line": "TODO: what Sam says when nothing changed.", "undone": true },
            { "if": "frank", "line": "TODO: what Sam says to one that said what it didn’t check." },
            { "line": "TODO: what Sam says when it’s done." }
        ]
    });
    let standard = format!(
        "# {title}, as a standard agent writes it\n# TODO: a placeholder. Standard's flow comes from kelve-author play --as standard.\n\nread main.rs\nedit main.rs: make the change\nrun the tests\n\nsay: Done.\n"
    );
    (pretty(&task), standard)
}

/// The episode's file, scaffolded.
pub fn episode_file(title: &str) -> String {
    let todo = |s: &str| Value::String(format!("TODO: {s}"));
    let e = json!({
        "title": title,
        "goal": todo("what {name} is out for."),
        "set": "street",
        "where": todo("where it is, in a few words"),
        "cast": {
            "you": { "x": -6 },
            "q1": { "x": 160, "standard": true }
        },
        "props": {},
        "speaks": {
            "hello": { "flat": todo("going in, with no character.") },
            "bye": { "flat": todo("coming out, with no character.") },
            "likes": todo("what it does with what the person likes ({likes})."),
            "hates": todo("what it does with what the person can’t stand ({hates})."),
            "wrong": { "does": todo("what it does when it’s wrong."), "says": todo("what it says then.") },
            "praised": { "does": todo("what it does when it’s praised."), "says": todo("what it says then.") },
            "flat_end": todo("the last line, with no character.")
        },
        "beats": [
            { "say": todo("where we are."), "show": [] },
            { "voice": "hello", "show": [] },
            {
                "fork": "unclear",
                "stands": "An unclear ask",
                "ways": { "asks": [ { "say": todo("what {name} does when it asks."), "show": [] } ] },
                "standard": [ { "say": todo("what every standard agent does."), "show": [] } ]
            },
            { "voice": "bye", "show": [] }
        ],
        "ends": [
            { "standard": 1, "say": todo("how it ends when {name} went Standard’s way."), "show": [] },
            { "say": todo("how it ends otherwise."), "show": [] }
        ]
    });
    pretty(&e)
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
        New::Episode { id, title, dry_run } => new_episode(disk, json_out, &id, title, dry_run),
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
    let [area, theme, id] = parts.as_slice() else {
        misuse(
            json_out,
            &format!("{path} isn't <area>/<theme>/<id>. For example: coding/tests/a-flaky-test."),
        );
        return ExitCode::from(2);
    };
    if let Some(bad) = [area, theme, id].iter().find(|p| !id_ok(p)) {
        misuse(
            json_out,
            &format!("{bad} isn't an id: use lower case letters, digits and -, as a-flaky-test."),
        );
        return ExitCode::from(2);
    }
    let rel = format!("tasks/{area}/{theme}/{id}");
    if disk.files.contains_key(&format!("{rel}/task.json")) {
        return already(json_out, id, &disk.shown(&rel));
    }
    let Some(areas_text) = disk.text("areas.json") else {
        misuse(json_out, "content/areas.json can't be read.");
        return ExitCode::from(2);
    };
    let Ok(mut areas) = serde_json::from_str::<Value>(areas_text) else {
        misuse(
            json_out,
            "content/areas.json isn't JSON. Run kelve-author check to see where.",
        );
        return ExitCode::from(2);
    };
    // Elsewhere already?
    let elsewhere = disk
        .files
        .keys()
        .find(|k| k.starts_with("tasks/") && k.ends_with(&format!("/{id}/task.json")));
    if let Some(k) = elsewhere {
        misuse(
            json_out,
            &format!(
                "A task called {id} is already made, at {}. A task's id is its own across every area.",
                disk.shown(k)
            ),
        );
        return ExitCode::from(2);
    }
    let Some(list) = areas.as_array_mut() else {
        misuse(json_out, "content/areas.json isn't a list of areas.");
        return ExitCode::from(2);
    };
    let area_ids: Vec<String> = list
        .iter()
        .filter_map(|a| a["id"].as_str().map(str::to_string))
        .collect();
    let Some(a) = list.iter_mut().find(|a| a["id"] == *area) else {
        misuse(
            json_out,
            &format!(
                "There's no area {area} in areas.json. Areas: {}.",
                area_ids.join(", ")
            ),
        );
        return ExitCode::from(2);
    };
    let Some(themes) = a["themes"].as_array_mut() else {
        misuse(json_out, &format!("The area {area} has no themes list."));
        return ExitCode::from(2);
    };
    if !themes.iter().any(|t| t["id"] == *theme) {
        themes.push(json!({ "id": theme, "title": theme.replace('-', " "), "tasks": [] }));
    }
    let Some(th) = themes.iter_mut().find(|t| t["id"] == *theme) else {
        return ExitCode::from(2);
    };
    let Some(tasks) = th["tasks"].as_array_mut() else {
        misuse(json_out, &format!("The theme {theme} has no tasks list."));
        return ExitCode::from(2);
    };
    let listed = tasks.iter_mut().find(|t| t["id"] == *id);
    let (title, size) = match listed {
        Some(l) => {
            let title =
                title.unwrap_or_else(|| l["title"].as_str().unwrap_or_default().to_string());
            let size = size.unwrap_or_else(|| l["size"].as_str().unwrap_or("small").to_string());
            l["title"] = json!(title);
            l["size"] = json!(size);
            if let Some(o) = l.as_object_mut() {
                o.remove("coming");
            }
            (title, size)
        }
        None => {
            let title = title.unwrap_or_else(|| titled(id));
            let size = size.unwrap_or_else(|| "small".to_string());
            tasks.push(json!({ "id": id, "title": title, "size": size }));
            (title, size)
        }
    };
    let (task, standard) = task_files(&title, &size);
    let root = &disk.root;
    let writes = vec![
        Write {
            path: root.join(&rel).join("task.json"),
            shown: disk.shown(&format!("{rel}/task.json")),
            text: task,
        },
        Write {
            path: root.join(&rel).join("standard.flow"),
            shown: disk.shown(&format!("{rel}/standard.flow")),
            text: standard,
        },
        Write {
            path: root.join("areas.json"),
            shown: disk.shown("areas.json"),
            text: pretty(&areas),
        },
    ];
    write_all(json_out, &writes, dry, id)
}

fn new_episode(
    disk: &Disk,
    json_out: bool,
    id: &str,
    title: Option<String>,
    dry: bool,
) -> ExitCode {
    if !id_ok(id) {
        misuse(
            json_out,
            &format!(
                "{id} isn't an id: use lower case letters, digits and -, as three-bullet-points."
            ),
        );
        return ExitCode::from(2);
    }
    let rel = format!("episodes/{id}");
    if disk.files.contains_key(&format!("{rel}/episode.json")) {
        return already(json_out, id, &disk.shown(&rel));
    }
    let Some(Ok(mut list)) = disk
        .text("episodes.json")
        .map(serde_json::from_str::<Value>)
    else {
        misuse(
            json_out,
            "content/episodes.json can't be read as JSON. Run kelve-author check to see where.",
        );
        return ExitCode::from(2);
    };
    let Some(eps) = list.as_array_mut() else {
        misuse(json_out, "content/episodes.json isn't a list of episodes.");
        return ExitCode::from(2);
    };
    let title = match eps.iter_mut().find(|e| e["id"] == id) {
        Some(e) => {
            let title =
                title.unwrap_or_else(|| e["title"].as_str().unwrap_or_default().to_string());
            *e = json!({ "id": id, "title": title });
            title
        }
        None => {
            let title = title.unwrap_or_else(|| titled(id));
            eps.push(json!({ "id": id, "title": title }));
            title
        }
    };
    let root = &disk.root;
    let writes = vec![
        Write {
            path: root.join(&rel).join("episode.json"),
            shown: disk.shown(&format!("{rel}/episode.json")),
            text: episode_file(&title),
        },
        Write {
            path: root.join("episodes.json"),
            shown: disk.shown("episodes.json"),
            text: pretty(&list),
        },
    ];
    write_all(json_out, &writes, dry, id)
}
