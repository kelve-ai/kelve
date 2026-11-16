//! `kelve task`: for the person's coding agent, asked to write a kelve task
//! of its own: `guide` prints how (`core::task::guide`), and `check` says
//! what isn't right with a task file, each problem on its line with what
//! to do, as a compiler would. Neither needs kelve running, nor reads
//! anything kelve keeps: the person imports the task in kelve's sandbox.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use kelve_core::task::{LARGEST, check_file, guide as written};

/// How to write a task.
pub fn guide() -> ExitCode {
    say(written().trim_end());
    ExitCode::SUCCESS
}

/// Checks task files, or every one in a folder, as kelve would take them
/// in an import. 0 when every one is a task kelve can take, 1 when one
/// isn't, 2 when there's nothing to check.
pub fn check(paths: &[PathBuf]) -> ExitCode {
    let mut files = Vec::new();
    for p in paths {
        if p.is_dir() {
            folder(p, &mut files, 0);
        } else {
            files.push(p.clone());
        }
    }
    if files.is_empty() {
        crate::style::problem(
            "There's no task file there. Give a .json file, or a folder of them.",
        );
        return ExitCode::from(2);
    }
    let mut all_ok = true;
    for f in &files {
        let shown = f.display();
        let size = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
        if size > LARGEST as u64 {
            say(&format!(
                "{shown}:1: It's too large for a task: {} KB, where {} KB is the most. Keep only the few lines that matter.",
                size / 1024,
                LARGEST / 1024
            ));
            all_ok = false;
            continue;
        }
        let text = match std::fs::read(f) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(t) => t,
                Err(_) => {
                    say(&format!(
                        "{shown}:1: It isn't text kelve can read. Save it as UTF-8."
                    ));
                    all_ok = false;
                    continue;
                }
            },
            Err(e) => {
                say(&format!(
                    "{shown}: It can't be read ({e}). Check the path, and try again."
                ));
                all_ok = false;
                continue;
            }
        };
        let checked = check_file(&text);
        match &checked.file {
            Some(t) if checked.problems.is_empty() => {
                say(&format!(
                    "{shown}: a task kelve can take: \u{201c}{}\u{201d}.",
                    t.title.trim()
                ));
            }
            _ => {
                all_ok = false;
                for p in &checked.problems {
                    say(&format!("{shown}:{}: {} {}", p.line, p.says, p.fix));
                }
            }
        }
    }
    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// A line of the answer, on standard output: what the agent reads.
fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    // Nothing more can be said when standard output has gone.
    let _ = writeln!(out, "{line}");
}

/// Every task file in a folder, as an import takes them: `.json`, and not
/// hidden.
fn folder(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > kelve_core::tree::DEEPEST {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for p in paths {
        let hidden = p
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }
        if p.is_dir() {
            folder(&p, out, depth + 1);
        } else if p
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        {
            out.push(p);
        }
    }
}
