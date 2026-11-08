//! What the person knows already: the ideas they said they know with "I know
//! this" in a debrief, kept as a plain list in `marks.md`, in kelve's own
//! folder. Nothing asks them to fill it in. Those ideas aren't marked new to
//! them in a debrief, and the list goes to their agent as it explains an
//! idea or looks into a decision.
//!
//! ```text
//! # Ideas you know
//!
//! - Async functions
//! - Pattern matching
//! ```
//!
//! A file an older kelve wrote starts with front matter between `---` lines
//! (`mark`, `areas`, `always`, `never`, `by`, `at`), with the person's own
//! words below it. Of that, only `never`, the ideas they know, is read; the
//! rest is left out, and the file is written as a plain list the next time
//! it changes.

/// The ideas the person knows, by name, from `marks.md`. Lines kelve doesn't
/// know are left out; nothing in it fails.
pub fn parse(text: &str) -> Vec<String> {
    if let Some(front) = front_matter(text) {
        return front
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(key, _)| key.trim() == "never")
            .map(|(_, value)| old_list(value))
            .unwrap_or_default();
    }
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            line.strip_prefix("- ").or_else(|| line.strip_prefix("* "))
        })
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

/// Writes `marks.md` from the ideas the person knows.
pub fn write(known: &[String]) -> String {
    let mut out = String::from("# Ideas you know\n");
    if !known.is_empty() {
        out.push('\n');
    }
    for name in known {
        out.push_str(&format!("- {name}\n"));
    }
    out
}

/// What's between an older file's `---` lines, if it has them.
fn front_matter(text: &str) -> Option<&str> {
    let rest = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))?;
    Some(&rest[..rest.find("\n---")?])
}

/// An older file's list, as written by hand, `a, b`, or as `[a, b]`.
fn old_list(value: &str) -> Vec<String> {
    value
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|s| s.trim().trim_matches('"').trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ideas_known_write_as_a_list_and_read_back_the_same() {
        let known = vec!["Async functions".to_string(), "Pattern matching".into()];
        let text = write(&known);
        assert_eq!(
            text,
            "# Ideas you know\n\n- Async functions\n- Pattern matching\n"
        );
        assert_eq!(parse(&text), known);
        assert_eq!(parse(&write(&[])), Vec::<String>::new());
        // Written by hand: a list, with `*` too, among other lines.
        assert_eq!(
            parse("Some words.\n\n* Backoff\n-  Jitter \n-\n"),
            ["Backoff", "Jitter"]
        );
    }

    #[test]
    fn an_older_file_reads_as_the_ideas_it_said_they_know() {
        const OLD: &str = "---\nmark: Working\nareas:\n  Rust: deep\n  sql: new, plainly\nalways: Idempotency keys\nnever: [Async functions, \"Pattern matching\"]\nby: Claude Code\nat: 2026-10-22\n---\nI came to backend from frontend work.\n- Not an idea\n";
        assert_eq!(parse(OLD), ["Async functions", "Pattern matching"]);
        assert_eq!(
            parse("---\r\nmark: working\r\nnever: Backoff, Jitter\r\n---\r\n"),
            ["Backoff", "Jitter"]
        );
        // Nothing known: nothing read, the rest left out.
        assert!(parse("---\nmark: working\nalways: Idempotency keys\n---\n").is_empty());
    }
}
