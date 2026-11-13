//! What every command prints: JSON an agent can act on when stdout isn't a
//! terminal (or with `--json`), and a plain reading of the same otherwise.

use crate::disk::Disk;
use kelve_core::task::Problem;
use serde::Serialize;
use std::io::Write;

/// How bad a finding is: an error fails the check; a warning is for the
/// author to look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// A problem, located: the file as the repository has it, the JSON pointer
/// and the line, what's wrong and how to fix it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    #[serde(skip)]
    pub severity: Severity,
    pub code: &'static str,
    pub file: String,
    pub at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    pub says: String,
    pub fix: String,
}

impl Finding {
    /// A problem from kelve's own checks, in the file it names.
    pub fn of(disk: &Disk, severity: Severity, p: Problem) -> Finding {
        Finding {
            severity,
            code: p.code,
            line: disk.line(&p.file, &p.at),
            file: disk.shown(&p.file),
            at: p.at,
            says: p.says,
            fix: p.fix,
        }
    }

    /// A problem at a line of a file that isn't JSON (a flow).
    pub fn at_line(mut self, line: u32) -> Finding {
        self.line = Some(line);
        self
    }
}

/// A list of findings, split as JSON gives them.
#[derive(Debug, Serialize)]
pub struct Findings {
    pub errors: Vec<Finding>,
    pub warnings: Vec<Finding>,
}

impl Findings {
    pub fn split(mut all: Vec<Finding>) -> Findings {
        all.sort_by(|a, b| (&a.file, a.line, &a.at, a.code).cmp(&(&b.file, b.line, &b.at, b.code)));
        all.dedup();
        let (errors, warnings) = all.into_iter().partition(|f| f.severity == Severity::Error);
        Findings { errors, warnings }
    }
}

/// Whether to print JSON.
pub fn json_wanted(flag: bool) -> bool {
    use std::io::IsTerminal;
    flag || !std::io::stdout().is_terminal()
}

/// Prints a command's result: its JSON, or its plain reading.
pub fn emit<T: Serialize>(json: bool, value: &T, text: impl FnOnce() -> String) {
    if cfg!(test) {
        // Tests read what the commands return, not what they print.
        return;
    }
    let out = if json {
        match serde_json::to_string_pretty(value) {
            Ok(s) => s,
            Err(e) => format!("{{\"error\": \"{e}\"}}"),
        }
    } else {
        text()
    };
    let mut stdout = std::io::stdout().lock();
    // A closed pipe is the reader's choice; nothing to do about it.
    let _ = writeln!(stdout, "{}", out.trim_end());
}

/// Prints a mistake in how the command was used, and says what to do.
pub fn misuse(json: bool, says: &str) {
    if cfg!(test) {
        return;
    }
    if json {
        emit(
            true,
            &serde_json::json!({ "ok": false, "error": says }),
            String::new,
        );
    } else {
        let mut stderr = std::io::stderr().lock();
        let _ = writeln!(stderr, "{says}");
    }
}

/// A finding as a person reads it.
pub fn text_of(f: &Finding) -> String {
    let at = match (f.line, f.at.is_empty()) {
        (Some(n), true) => format!("{}:{n}", f.file),
        (Some(n), false) => format!("{}:{n} {}", f.file, f.at),
        (None, true) => f.file.clone(),
        (None, false) => format!("{} {}", f.file, f.at),
    };
    let kind = match f.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    };
    format!("{kind} [{}] {at}\n  {}\n  fix: {}", f.code, f.says, f.fix)
}
