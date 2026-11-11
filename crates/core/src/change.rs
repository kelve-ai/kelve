//! A change as kelve reads it, for checking what's said of it: each file it
//! touched, with the runs of lines it added or changed, and whether lines
//! named by a decision are in it. And where a decision came from.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where a decision came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Origin {
    /// The agent's own call: nothing told it how.
    Own,
    /// What the person said while it worked.
    Said,
    /// The person's edit after it handed over.
    Edit,
}

impl Origin {
    pub const ALL: [Origin; 3] = [Origin::Own, Origin::Said, Origin::Edit];

    /// How the debrief writes it, after `from:`.
    pub fn words(self) -> &'static str {
        match self {
            Origin::Own => "its own call",
            Origin::Said => "what you said",
            Origin::Edit => "your edit",
        }
    }

    /// The origin `from:` names, written as `words` gives it, in any case.
    pub fn of(words: &str) -> Option<Origin> {
        let words = words.trim().trim_end_matches('.').trim().to_lowercase();
        Origin::ALL.into_iter().find(|o| o.words() == words)
    }
}

/// A run of lines, both ends included, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "LineRange")]
pub struct Range {
    pub from: u32,
    pub to: u32,
}

impl Range {
    pub fn new(from: u32, to: u32) -> Range {
        Range { from, to }
    }

    fn overlaps(self, other: Range) -> bool {
        self.from <= other.to && other.from <= self.to
    }
}

/// Lines in one file: where a decision is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lines {
    pub path: String,
    /// Its runs of lines; none means the file as a whole.
    pub ranges: Vec<Range>,
}

/// A file the change touched, with the lines it added or changed, on the
/// file's new side: what a decision's lines are checked against. A file
/// with none, such as one deleted, takes any lines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changed {
    pub path: String,
    pub ranges: Vec<Range>,
}

/// What's wrong with a decision's lines, against the change.
pub fn in_change(lines: &Lines, name: &str, change: &[Changed]) -> Vec<String> {
    let Some(file) = change
        .iter()
        .find(|c| c.path.trim_start_matches("./") == lines.path)
    else {
        return vec![format!(
            "{name} has lines in {}, which this change didn't touch. Give lines in the files it changed.",
            lines.path
        )];
    };
    let mut problems = Vec::new();
    for r in &lines.ranges {
        if r.from == 0 || r.from > r.to {
            problems.push(format!(
                "{name} gives lines {}-{} in {}. Give the first line, then the last, counting from 1.",
                r.from, r.to, lines.path
            ));
            continue;
        }
        if !file.ranges.is_empty() && !file.ranges.iter().any(|c| r.overlaps(*c)) {
            let changed: Vec<String> = file.ranges.iter().take(5).map(|c| show(*c)).collect();
            problems.push(format!(
                "{name} gives lines {} in {}, which this change didn't add or change. Its changed lines there are {}.",
                show(*r),
                lines.path,
                changed.join(", ")
            ));
        }
    }
    problems
}

/// A run of lines as a debrief writes it.
fn show(r: Range) -> String {
    if r.from == r.to {
        r.from.to_string()
    } else {
        format!("{}-{}", r.from, r.to)
    }
}
