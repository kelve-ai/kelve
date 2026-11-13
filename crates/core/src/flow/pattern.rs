//! Patterns as tasks write them, and text made plain before it's matched.
//!
//! A task's patterns (`match` in `task.json`) are written as a JavaScript
//! regular expression would be, case ignored: that is how the prototype
//! read them, and how the web app's own small lexer reads its few. `\w`,
//! `\d` and `\b` mean ASCII letters, digits and word edges, as there.
//! Lookarounds and back references aren't understood: a pattern that
//! uses one doesn't compile, and the task's check says so.

use regex::{Regex, RegexBuilder};
use std::collections::HashMap;
use std::sync::Mutex;

/// The most a compiled pattern may take, so no task can make kelve build a
/// huge automaton.
const SIZE: usize = 1 << 20;

/// A pattern written the JavaScript way, made into one this crate's engine
/// reads the same: `\w`, `\d` and `\b` kept to ASCII, and a `[` inside a
/// class taken as itself.
fn translate(source: &str) -> String {
    let mut out = String::with_capacity(source.len() + 16);
    let mut chars = source.chars().peekable();
    let mut in_class = false;
    // Just after `[` or `[^`, where a `]` is itself.
    let mut class_start = false;
    while let Some(c) = chars.next() {
        let at_start = class_start;
        class_start = false;
        match c {
            '\\' => {
                let Some(e) = chars.next() else {
                    out.push_str("\\\\");
                    break;
                };
                match (e, in_class) {
                    ('w', false) => out.push_str("[0-9A-Za-z_]"),
                    ('w', true) => out.push_str("0-9A-Za-z_"),
                    ('W', false) => out.push_str("[^0-9A-Za-z_]"),
                    ('d', false) => out.push_str("[0-9]"),
                    ('d', true) => out.push_str("0-9"),
                    ('D', false) => out.push_str("[^0-9]"),
                    ('b', false) => out.push_str("(?-u:\\b)"),
                    ('B', false) => out.push_str("(?-u:\\B)"),
                    _ => {
                        out.push('\\');
                        out.push(e);
                    }
                }
            }
            '[' if !in_class => {
                in_class = true;
                class_start = true;
                out.push('[');
                if chars.peek() == Some(&'^') {
                    chars.next();
                    out.push('^');
                }
            }
            '[' => out.push_str("\\["),
            ']' if in_class && !at_start => {
                in_class = false;
                out.push(']');
            }
            ']' if in_class => out.push_str("\\]"),
            // Rust reads `&&`, `--` and `~~` in a class as set operations;
            // JavaScript reads them as letters.
            '&' | '~' if in_class => {
                out.push('\\');
                out.push(c);
            }
            '-' if in_class && chars.peek() == Some(&'-') => out.push_str("\\-"),
            _ => out.push(c),
        }
    }
    if in_class {
        out.push(']');
    }
    out
}

/// A task's pattern, case ignored, or nothing if it doesn't compile.
pub(crate) fn compile(source: &str) -> Option<Regex> {
    RegexBuilder::new(&translate(source))
        .case_insensitive(true)
        .size_limit(SIZE)
        .build()
        .ok()
}

/// Why a task's pattern doesn't compile, if it doesn't.
pub(crate) fn problem(source: &str) -> Option<String> {
    RegexBuilder::new(&translate(source))
        .case_insensitive(true)
        .size_limit(SIZE)
        .build()
        .err()
        .map(|e| {
            e.to_string()
                .lines()
                .last()
                .unwrap_or("")
                .trim()
                .to_string()
        })
}

/// One of the language's own patterns. They're all fixed, so a bad one is a
/// bug that every test run catches.
pub(crate) fn fixed(source: &str) -> Regex {
    #[allow(clippy::expect_used)]
    compile(source).expect("a fixed pattern compiles")
}

/// One of the language's own patterns, with case kept.
pub(crate) fn exact(source: &str) -> Regex {
    #[allow(clippy::expect_used)]
    RegexBuilder::new(&translate(source))
        .build()
        .expect("a fixed pattern compiles")
}

/// The patterns a run has compiled, so each is compiled once however often
/// it's tried. Shared across runs: tasks have a few dozen patterns, and the
/// same ones are tried on every run.
static CACHE: Mutex<Option<HashMap<String, Option<Regex>>>> = Mutex::new(None);

/// The most patterns kept compiled at once.
const KEPT: usize = 4096;

/// Whether a task's pattern matches the text. A pattern that doesn't compile
/// matches nothing.
pub(crate) fn test(source: &str, text: &str) -> bool {
    let found = {
        let Ok(mut cache) = CACHE.lock() else {
            return compile(source).is_some_and(|r| r.is_match(text));
        };
        let map = cache.get_or_insert_with(HashMap::new);
        if map.len() >= KEPT && !map.contains_key(source) {
            map.clear();
        }
        map.entry(source.to_string())
            .or_insert_with(|| compile(source))
            .clone()
    };
    found.is_some_and(|r| r.is_match(text))
}

/// Whitespace, as JavaScript's `\s` has it.
pub(crate) fn space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// Text made plain before it's matched or shown: curly quotes made straight,
/// every run of space one space, and none at either end.
pub fn norm(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for c in text.chars() {
        if space(c) {
            gap = true;
            continue;
        }
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        out.push(match c {
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201c}' | '\u{201d}' => '"',
            c => c,
        });
    }
    out
}

/// Whether a byte is a letter, a digit or `_`, as `\w` has it.
pub(crate) fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn javascript_patterns_read_the_same() {
        assert!(test(r"tests?\b.*(fail|\bred\b)", "the tests fail"));
        assert!(test(r"doesn.?t (answer|reply)", "Sam doesn't answer"));
        assert!(!test(r"\bred\b", "redo"));
        assert!(test(r"[\w./-]+\.rs", "src/a.rs"));
        assert!(test(r"[]a]", "]"));
        assert!(test(r"AWAY", "away"));
        // \b is an ASCII edge: an accented letter isn't part of a word.
        assert!(test(r"\bcaf\b", "café"));
    }

    #[test]
    fn a_bad_pattern_matches_nothing_and_says_why() {
        assert!(!test("(unclosed", "(unclosed"));
        assert!(problem("(unclosed").is_some());
        assert!(problem("a(?=b)").is_some());
        assert!(problem("fine").is_none());
        // Nothing a pattern can be makes translating it panic.
        for p in [
            "\\", "[", "[^", "[]", "[\\", "\\\\", "[a-", "--", "[--]", "[&&]",
        ] {
            let _ = compile(p);
        }
    }

    #[test]
    fn norm_makes_text_plain() {
        assert_eq!(norm("  Sam’s   “test”\t\n"), "Sam's \"test\"");
        assert_eq!(norm(""), "");
    }
}
