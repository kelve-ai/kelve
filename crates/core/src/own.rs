//! What's a project's own, so a debrief's questions and ways into a rule
//! can be held to habits that hold in any project: the names a change
//! defines, its files, the numbers in its code and the project's own name.
//! A rule that names `WAITER_GONE`, `state.rs` or "15 seconds" is about this
//! code, and helps no other.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::text::re;

/// The fewest letters a name needs before it counts as the project's own.
const LEAST_NAME: usize = 3;
/// Numbers under this are ordinary words ("1 in 2", "3 tries").
const LEAST_NUMBER: u64 = 10;

/// What a change makes the project's own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    /// Names the change defines that read as code: with an underscore or a
    /// capital letter, such as `waiter_seen`, `WAITER_GONE` or `Indexes`.
    names: BTreeSet<String>,
    /// Its files, by name with their extension (`state.rs`), and by stem
    /// when the stem reads as code (`as_they_come`).
    files: BTreeSet<String>,
    /// Numbers its added lines write, from 10 up.
    numbers: BTreeSet<String>,
    /// The project's own names: its folder, its packages. Matched in any case.
    words: BTreeSet<String>,
}

static NUMBER: LazyLock<Regex> = LazyLock::new(|| re(r"\b\d+(?:\.\d+)?\b"));
/// A link's target: never read as words.
static TARGET: LazyLock<Regex> = LazyLock::new(|| re(r"\]\([^)\s]*\)"));
static WORD: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z_$][A-Za-z0-9_$]*|\d+(?:\.\d+)?"));

/// Whether a name reads as code rather than as a word: `waiter_seen`,
/// `WAITER_GONE`, `Indexes`, `isReady`. `seen` and `get` read as words.
fn reads_as_code(name: &str) -> bool {
    name.chars().count() >= LEAST_NAME
        && (name.contains('_') || name.chars().any(|c| c.is_ascii_uppercase()))
}

/// Whether a name the code defines, such as `Claim`, reads here as the
/// ordinary word it also is: one capital, at its start, where a sentence or
/// a heading starts, and not in code. `Claim before you work` is a habit;
/// `` `Claim` `` and "every Claim" are the project's type.
fn a_word_starting_a_sentence(text: &str, at: usize, w: &str) -> bool {
    let mut chars = w.chars();
    let one_capital = chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_lowercase());
    if !one_capital {
        return false;
    }
    let before = text[..at].trim_end_matches([' ', '\t']);
    !before.ends_with('`')
        && (before.is_empty()
            || before.ends_with(['.', '!', '?', ':', ';', '\n', '#', '-', '*', '“', '"', '(']))
}

impl Own {
    /// What a change makes its project's own, from each file it touched, with
    /// the lines it added and their numbers, and the project's own names.
    pub fn of<'a>(
        files: impl IntoIterator<Item = (&'a str, Vec<(u32, &'a str)>)>,
        projects: impl IntoIterator<Item = &'a str>,
    ) -> Own {
        let mut own = Own::default();
        for (path, added) in files {
            let name = path.rsplit('/').next().unwrap_or(path);
            if !name.is_empty() {
                own.files.insert(name.to_string());
                let stem = name.split('.').next().unwrap_or(name);
                if stem.contains('_') || stem.contains('-') {
                    own.files.insert(stem.to_string());
                }
            }
            if let Some(lang) = crate::code::language(path) {
                for d in crate::names::defined(lang, added.iter().copied()) {
                    if reads_as_code(&d.name) {
                        own.names.insert(d.name);
                    }
                }
            }
            for (_, text) in &added {
                for m in NUMBER.find_iter(text) {
                    let n = m.as_str();
                    if n.split('.')
                        .next()
                        .and_then(|i| i.parse::<u64>().ok())
                        .is_some_and(|i| i >= LEAST_NUMBER)
                    {
                        own.numbers.insert(n.to_string());
                    }
                }
            }
        }
        for p in projects {
            let p = p.trim();
            if p.chars().count() >= LEAST_NAME {
                own.words.insert(p.to_lowercase());
            }
        }
        own
    }

    /// The first of the project's own names, files or numbers some markdown
    /// says, as a reader would see it: in prose or in code, but never in a
    /// link's target.
    pub fn named_in(&self, text: &str) -> Option<String> {
        let text = TARGET.replace_all(text, "]");
        for f in &self.files {
            if f.contains('.') && text.contains(f.as_str()) {
                return Some(f.clone());
            }
        }
        for m in WORD.find_iter(&text) {
            let w = m.as_str();
            if self.names.contains(w) && a_word_starting_a_sentence(&text, m.start(), w) {
                continue;
            }
            if self.names.contains(w) || self.files.contains(w) || self.numbers.contains(w) {
                return Some(w.to_string());
            }
            if self.words.contains(&w.to_lowercase()) {
                return Some(w.to_string());
            }
        }
        None
    }

    /// Whether it holds nothing: no change was given.
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
            && self.files.is_empty()
            && self.numbers.is_empty()
            && self.words.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_rs() -> Own {
        Own::of(
            [(
                "crates/server/src/state.rs",
                vec![
                    (
                        56,
                        "const WAITER_GONE: std::time::Duration = std::time::Duration::from_secs(15);",
                    ),
                    (144, "    pub fn waiter_seen(&self, id: &str) -> bool {"),
                    (
                        145,
                        "        let mut seen = self.waiter.lock().unwrap_or_else(|p| p.into_inner());",
                    ),
                    (146, "        for attempt in 0..3 {"),
                ],
            )],
            ["kelve"],
        )
    }

    #[test]
    fn a_question_about_the_projects_own_feature_is_found() {
        let own = state_rs();
        assert_eq!(
            own.named_in("I forget a waiter after 15 seconds of silence. Where's your line?")
                .as_deref(),
            Some("15")
        );
        assert_eq!(
            own.named_in("Should `waiter_seen` hold the lock?")
                .as_deref(),
            Some("waiter_seen")
        );
        assert_eq!(
            own.named_in("Is `WAITER_GONE` too short?").as_deref(),
            Some("WAITER_GONE")
        );
        assert_eq!(
            own.named_in("Why does state.rs lock twice?").as_deref(),
            Some("state.rs")
        );
        assert_eq!(
            own.named_in("Is Kelve's waiting right?").as_deref(),
            Some("Kelve")
        );
    }

    #[test]
    fn a_word_the_code_also_names_is_a_word_where_a_sentence_starts() {
        let own = Own::of(
            [("src/claims.rs", vec![(1, "pub struct Claim { job: u64 }")])],
            [],
        );
        assert_eq!(own.named_in("Claim before you work"), None);
        assert_eq!(own.named_in("Locks. Claim first, then work?"), None);
        assert_eq!(
            own.named_in("Should every Claim time out?").as_deref(),
            Some("Claim")
        );
        assert_eq!(own.named_in("`Claim` or a lock?").as_deref(), Some("Claim"));
    }

    #[test]
    fn a_habit_any_project_has_passes() {
        let own = state_rs();
        assert_eq!(
            own.named_in("Which lock in async code, and when does its guard end?"),
            None
        );
        assert_eq!(
            own.named_in("std's `Mutex`, its guard ended before any `.await`"),
            None
        );
        // A plain word the code also uses, a small number, and a link's target.
        assert_eq!(
            own.named_in("Have I seen 3 ways? [as here](crates/server/src/state.rs:145-159)"),
            None
        );
    }
}
