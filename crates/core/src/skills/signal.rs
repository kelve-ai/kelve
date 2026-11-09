//! A part's signal: what kelve looks for, in code, to tell whether a run did
//! what the part says. The person's agent proposes it when the part is
//! checked (the `signal` job), and kelve tests it, never the agent: on the
//! lines a run added (`walkdir` with `max_depth` → `WalkDir::new`), the lines
//! it must not add (`.unwrap()` outside tests), or the commands it ran
//! (`cargo clippy`). A part no signal can catch is judged blind instead
//! (`instructions::JUDGE`).
//!
//! Read, never run: a signal is a regular expression over text, and the
//! `regex` crate matches in linear time, under a size limit.

use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::compare::Line;

/// The longest pattern, in characters.
pub const MOST_PATTERN: usize = 300;
/// The most file endings a signal names.
pub const MOST_FILES: usize = 8;
/// How much memory a compiled pattern may take.
const SIZE_LIMIT: usize = 1 << 20;

/// What kind of thing a signal looks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SignalKind {
    /// A line the run added matches: it did what the part says.
    Adds,
    /// No line the run added matches: it kept away from what the part says
    /// not to do. A run that added nothing in those files doesn't say.
    Avoids,
    /// A command the run ran matches.
    Runs,
}

/// A part's signal, as the agent proposes it and kelve keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Signal {
    pub kind: SignalKind,
    /// A regular expression, matched against one line, or one command.
    pub pattern: String,
    /// The endings of the files it's about (`.rs`, `Cargo.toml`): none for
    /// any file.
    #[serde(default)]
    pub files: Vec<String>,
}

/// Lines no real signal matches every one of: a pattern that matches them
/// all would say every run did what the part says.
const PLAIN: [&str; 6] = [
    "}",
    "let x = 1;",
    "fn main() {",
    "import os",
    "return result",
    "# Notes",
];

impl Signal {
    fn regex(&self) -> Option<Regex> {
        RegexBuilder::new(&self.pattern)
            .size_limit(SIZE_LIMIT)
            .build()
            .ok()
    }

    /// Whether a file is one the signal is about.
    pub fn about(&self, path: &str) -> bool {
        self.files.is_empty() || self.files.iter().any(|f| path.ends_with(f.as_str()))
    }

    /// Whether a run did what the part says, from the lines it added and
    /// took out and the commands it ran: None when the run says nothing
    /// either way, as when it changed none of the files the part is about.
    pub fn followed(&self, lines: &[Line], commands: &[String]) -> Option<bool> {
        let re = self.regex()?;
        let added = || {
            lines
                .iter()
                .filter(|l| l.added && self.about(&l.path))
                .map(|l| l.text.as_str())
        };
        match self.kind {
            SignalKind::Adds => Some(added().any(|t| re.is_match(t))),
            SignalKind::Avoids => {
                let mut any = false;
                for t in added() {
                    any = true;
                    if re.is_match(t) {
                        return Some(false);
                    }
                }
                any.then_some(true)
            }
            SignalKind::Runs => {
                if commands.is_empty() {
                    return None;
                }
                Some(commands.iter().any(|c| re.is_match(c)))
            }
        }
    }

    /// Whether code already does what the part says: a file it's about has
    /// a line that matches. The static screen, on the files at the commit a
    /// task started from: an agent extending them copies what's there.
    pub fn already<'a>(&self, files: impl IntoIterator<Item = (&'a str, &'a str)>) -> bool {
        if self.kind != SignalKind::Adds {
            return false;
        }
        let Some(re) = self.regex() else {
            return false;
        };
        files
            .into_iter()
            .filter(|(path, _)| self.about(path))
            .any(|(_, text)| text.lines().any(|l| re.is_match(l)))
    }

    /// Whether a change touches what the part is about: a file it names,
    /// and, for one that adds something, a line that matches. How a past
    /// task is found relevant to a part, from what the person kept.
    pub fn touches(&self, lines: &[Line]) -> bool {
        let Some(re) = self.regex() else {
            return false;
        };
        let mut about = lines.iter().filter(|l| self.about(&l.path)).peekable();
        match self.kind {
            SignalKind::Adds => about.any(|l| l.added && re.is_match(&l.text)),
            SignalKind::Avoids => about.peek().is_some(),
            SignalKind::Runs => false,
        }
    }
}

/// The shape of the `signal` job's answer.
pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "signal": {
                "type": ["object", "null"],
                "description": "What kelve looks for in a run's change to tell whether it did what the part says, or null when nothing in code can show it.",
                "properties": {
                    "kind": { "type": "string", "enum": ["adds", "avoids", "runs"] },
                    "pattern": { "type": "string", "description": "A regular expression, in Rust's regex syntax, matched against one line or one command." },
                    "files": { "type": "array", "items": { "type": "string" }, "description": "The endings of the files it's about, such as .rs or Cargo.toml; empty for any file." }
                },
                "required": ["kind", "pattern"]
            },
            "why": { "type": "string", "description": "In a line: what the signal catches, or why nothing in code can." }
        },
        "required": ["signal", "why"]
    })
}

/// The `signal` job's answer, read and checked: the signal, or None when
/// the part can't be caught in code; why not, in a sentence the agent can
/// act on.
pub fn read(value: &Value) -> Result<Option<Signal>, String> {
    let given = value.get("signal").ok_or(
        "Give signal: what kelve looks for in a run's change, or null when nothing in code can show it.",
    )?;
    if given.is_null() {
        return Ok(None);
    }
    let signal: Signal = serde_json::from_value(given.clone()).map_err(|e| {
        format!("The signal isn't in the shape the job gives: {e}. Give kind (adds, avoids or runs), pattern and files.")
    })?;
    problem(&signal)?;
    Ok(Some(signal))
}

/// What's wrong with a signal, if anything.
pub fn problem(signal: &Signal) -> Result<(), String> {
    let pattern = signal.pattern.trim();
    if pattern.is_empty() {
        return Err(
            "The signal's pattern is empty. Give a regular expression for what the part asks for."
                .into(),
        );
    }
    if pattern.chars().count() > MOST_PATTERN {
        return Err(format!(
            "The signal's pattern is longer than {MOST_PATTERN} characters. Look for the one thing that shows the part was followed."
        ));
    }
    let Some(re) = signal.regex() else {
        return Err("The signal's pattern isn't a regular expression kelve can read. Use Rust's regex syntax: no look-around or back-references.".into());
    };
    if re.is_match("") || PLAIN.iter().all(|l| re.is_match(l)) {
        return Err("The signal's pattern matches nearly anything. Look for the call, the name or the command the part asks for.".into());
    }
    if signal.files.len() > MOST_FILES
        || signal
            .files
            .iter()
            .any(|f| f.trim().is_empty() || f.len() > 40 || f.contains('*'))
    {
        return Err(format!(
            "Give at most {MOST_FILES} file endings, such as .rs or Cargo.toml, without wildcards."
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signal(kind: SignalKind, pattern: &str, files: &[&str]) -> Signal {
        Signal {
            kind,
            pattern: pattern.into(),
            files: files.iter().map(|f| f.to_string()).collect(),
        }
    }

    fn added(path: &str, text: &str) -> Line {
        Line::new(path, true, text)
    }

    #[test]
    fn a_signal_that_adds_is_followed_when_a_line_in_its_files_matches() {
        let walk = signal(
            SignalKind::Adds,
            r"WalkDir::new\(.*\)\s*\.max_depth\(",
            &[".rs"],
        );
        let with = [added(
            "src/earlier.rs",
            "for e in WalkDir::new(&root).max_depth(2) {",
        )];
        let without = [added(
            "src/earlier.rs",
            "let mut stack = vec![root.clone()];",
        )];
        assert_eq!(walk.followed(&with, &[]), Some(true));
        assert_eq!(walk.followed(&without, &[]), Some(false));
        // The same line in a file it isn't about doesn't count.
        let elsewhere = [added("docs/walk.md", "WalkDir::new(&root).max_depth(2)")];
        assert_eq!(walk.followed(&elsewhere, &[]), Some(false));
        // A line taken out isn't one it added.
        let removed = [Line::new("src/a.rs", false, "WalkDir::new(x).max_depth(1)")];
        assert_eq!(walk.followed(&removed, &[]), Some(false));
    }

    #[test]
    fn a_signal_that_avoids_says_nothing_of_a_run_that_added_nothing_it_is_about() {
        let unwrap = signal(SignalKind::Avoids, r"\.unwrap\(\)", &[".rs"]);
        assert_eq!(
            unwrap.followed(&[added("src/a.rs", "let x = y?;")], &[]),
            Some(true)
        );
        assert_eq!(
            unwrap.followed(&[added("src/a.rs", "let x = y.unwrap();")], &[]),
            Some(false)
        );
        assert_eq!(
            unwrap.followed(&[added("README.md", "unwrap()")], &[]),
            None
        );
        assert_eq!(unwrap.followed(&[], &[]), None);
    }

    #[test]
    fn a_signal_that_runs_reads_the_commands() {
        let clippy = signal(SignalKind::Runs, r"cargo clippy", &[]);
        assert_eq!(
            clippy.followed(&[], &["cargo clippy --all-targets".into()]),
            Some(true)
        );
        assert_eq!(clippy.followed(&[], &["cargo test".into()]), Some(false));
        assert_eq!(clippy.followed(&[], &[]), None);
    }

    #[test]
    fn the_static_screen_finds_code_that_already_does_it() {
        let blocking = signal(SignalKind::Adds, r"spawn_blocking", &[".rs"]);
        let files = [
            (
                "src/earlier.rs",
                "let found = tokio::task::spawn_blocking(move || walk());",
            ),
            ("README.md", "nothing here"),
        ];
        assert!(blocking.already(files.iter().copied()));
        assert!(!blocking.already([("src/main.rs", "fn main() {}")]));
        assert!(!blocking.already([("notes.md", "spawn_blocking")]));
        // Only a signal that adds something can be done already.
        let avoid = signal(SignalKind::Avoids, r"unwrap", &[]);
        assert!(!avoid.already([("a.rs", "x.unwrap()")]));
    }

    #[test]
    fn a_task_is_relevant_when_the_persons_change_touches_what_the_part_is_about() {
        let walk = signal(SignalKind::Adds, r"WalkDir::new", &[".rs"]);
        assert!(walk.touches(&[added("src/a.rs", "WalkDir::new(root)")]));
        assert!(!walk.touches(&[added("src/a.rs", "fs::read_dir(root)")]));
        let unwrap = signal(SignalKind::Avoids, r"unwrap", &[".rs"]);
        assert!(unwrap.touches(&[added("src/a.rs", "anything")]));
        assert!(!unwrap.touches(&[added("web/a.ts", "anything")]));
    }

    #[test]
    fn a_signal_that_cant_tell_runs_apart_is_sent_back() {
        let read = |v: Value| read(&json!({ "signal": v, "why": "x" }));
        assert!(
            read(json!({ "kind": "adds", "pattern": ".*" }))
                .unwrap_err()
                .contains("nearly anything")
        );
        assert!(
            read(json!({ "kind": "adds", "pattern": "" }))
                .unwrap_err()
                .contains("empty")
        );
        assert!(
            read(json!({ "kind": "adds", "pattern": "(?=x)" }))
                .unwrap_err()
                .contains("regex syntax")
        );
        assert!(
            read(json!({ "kind": "adds", "pattern": "x", "files": ["*.rs"] }))
                .unwrap_err()
                .contains("wildcards")
        );
        assert!(
            read(json!({ "kind": "sometimes", "pattern": "x" }))
                .unwrap_err()
                .contains("shape")
        );
        assert_eq!(
            read(json!({ "kind": "adds", "pattern": "WalkDir::new", "files": [".rs"] })).unwrap(),
            Some(signal(SignalKind::Adds, "WalkDir::new", &[".rs"]))
        );
        // Nothing in code can show it: judged blind instead.
        assert_eq!(read(Value::Null).unwrap(), None);
        assert!(super::read(&json!({})).is_err());
    }
}
