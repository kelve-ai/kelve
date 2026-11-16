//! `kelve task`, as the person's coding agent runs it: the guide, and a
//! check of a task file, a folder of them, and one with problems, each on
//! its line with what to do. Nothing of kelve's is needed.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use std::process::Command;

fn kelve(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_kelve"))
        .args(args)
        .env("KELVE_DATA", "/nonexistent/kelve-task-test")
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelve-task-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("more")).unwrap();
    dir
}

#[test]
fn the_guide_shows_a_task_and_every_moment() {
    let (code, out) = kelve(&["task", "guide"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("How to write a kelve task"));
    assert!(out.contains("\"kelve\": \"task/1\""));
    assert!(out.contains("report_back"));
    assert!(out.contains("kelve task check"));
}

#[test]
fn a_task_file_is_checked_and_what_isnt_right_is_on_its_line() {
    let dir = scratch("check");
    let good = dir.join("good.json");
    std::fs::write(&good, kelve_core::task::EXAMPLE).unwrap();
    let (code, out) = kelve(&["task", "check", good.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("a task kelve can take: \u{201c}A schema change\u{201d}."));
    let bad = dir.join("more/bad.json");
    std::fs::write(
        &bad,
        "{\n  \"kelve\": \"task/1\",\n  \"title\": \"x\",\n  \"situation\": \"y\",\n  \"flow\": [\"say: Done.\"],\n  \"people\": [{ \"name\": \"Mary Jane\" }]\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("notes.md"), "not a task").unwrap();
    // A folder: each task file in it, folders in folders too.
    let (code, out) = kelve(&["task", "check", dir.to_str().unwrap()]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("bad.json:6: \"Mary Jane\" isn't one word"),
        "{out}"
    );
    assert!(out.contains("good.json: a task kelve can take"));
    assert!(!out.contains("notes.md"));
    // Nothing there to check.
    let (code, _) = kelve(&["task", "check", dir.join("nothing.json").to_str().unwrap()]);
    assert_eq!(code, 1);
    std::fs::remove_dir_all(&dir).ok();
}
