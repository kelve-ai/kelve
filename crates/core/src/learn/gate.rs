//! What a part the learn job hands in must be, past its shape: its heading
//! the rule, its body the why. The instructions ask for both; this holds
//! the answer to them, so a weaker model's answer never puts the person's
//! raw message under a `###`, their words again as the why, or a path from
//! the work it came from into a skill that goes to every project. Every
//! problem is a sentence the agent can act on, and the answer goes back
//! once with it, as every shape problem does.

use std::sync::LazyLock;

use regex::Regex;

use crate::skills::normalise;
use crate::text::re;

/// The longest heading that's a rule in a few words, in characters.
pub const MOST_RULE: usize = 90;

/// What a heading starts with when it's the person's message, or an answer
/// to it, rather than the rule.
static SAID: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(?:no|nope|yes|yeah|don'?t|do\s+not|they\s+said|you\s+said|i\s+said|the\s+person\s+said)\b",
    )
});

/// A path: folders joined by `/` to a file with an extension, a path from
/// `/`, `~/`, `./` or `../`, or a file with a line after a colon.
static PATH: LazyLock<Regex> = LazyLock::new(|| {
    re(r#"(?x)
        (?:^|[\s(`'"“‘]) (?:~|\.{1,2})? /? [\w.@-]+ (?:/[\w.@-]+)+ \. [A-Za-z0-9]{1,6} \b
      | (?:^|[\s(`'"“‘]) (?:/|~/|\./|\.\./) [\w.@-]+ (?:/[\w.@-]+)*
      | \b [\w-]+ \. [A-Za-z]{1,5} : \d+ \b
    "#)
});

/// Line numbers, as "line 12" or "lines 40-72".
static LINES: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\blines?\s+\d+"));

/// A link out.
static LINK: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)https?://"));

/// Where a text is tied to the work it came from, said in a few words: a
/// path, line numbers or a link. None when it's general.
fn tied(text: &str) -> Option<&'static str> {
    if LINK.is_match(text) {
        Some("has a link")
    } else if PATH.is_match(text) {
        Some("names a file or folder")
    } else if LINES.is_match(text) {
        Some("gives line numbers")
    } else {
        None
    }
}

/// What's wrong with a heading as the rule, as a sentence, or none.
pub fn heading_problem(what: &str, heading: &str) -> Option<String> {
    let heading = heading.trim();
    if heading.is_empty() {
        return None;
    }
    if let Some(m) = SAID.find(heading) {
        return Some(format!(
            "{what}'s heading starts with “{}”: a heading is the rule itself, in a few words, never what the person said or an answer to them.",
            m.as_str()
        ));
    }
    if heading.chars().count() > MOST_RULE {
        return Some(format!(
            "{what}'s heading is longer than {MOST_RULE} characters: say the rule in a few words, and why in its body."
        ));
    }
    if let Some(how) = tied(heading) {
        return Some(format!(
            "{what}'s heading {how}: a rule holds in any project, so say it without that."
        ));
    }
    None
}

/// What's wrong with a body as the why, against its heading and its
/// evidence, as a sentence, or none.
pub fn body_problem(what: &str, heading: &str, body: &str, evidence: &str) -> Option<String> {
    let body = body.trim();
    if body.is_empty() {
        return None;
    }
    let (h, b, e) = (normalise(heading), normalise(body), normalise(evidence));
    if !h.is_empty() && b == h {
        return Some(format!(
            "{what} (“{}”) has its heading again as its body: the heading is the rule, and the body says why it holds, in a sentence or two.",
            heading.trim()
        ));
    }
    if !h.is_empty() && b.starts_with(&h) {
        return Some(format!(
            "{what} (“{}”) starts its body with its heading: the body says why the rule holds, in a sentence or two, without the rule again.",
            heading.trim()
        ));
    }
    if SAID.is_match(body) {
        return Some(format!(
            "{what} (“{}”) starts its body with “{}”: that's evidence, which has its own field. The body says why the rule holds.",
            heading.trim(),
            SAID.find(body).map_or("", |m| m.as_str())
        ));
    }
    if !e.is_empty() && b == e {
        return Some(format!(
            "{what} (“{}”) has its evidence again as its body: the body says why the rule holds, and evidence what showed it.",
            heading.trim()
        ));
    }
    if let Some(how) = tied(body) {
        return Some(format!(
            "{what} (“{}”) {how} in its body: a part holds in any project, so say it without that, with an example from the code only as an example.",
            heading.trim()
        ));
    }
    None
}

/// What's wrong with a part as a rule and its why: the first problem, as a
/// sentence, or none.
pub fn part_problem(what: &str, heading: &str, body: &str, evidence: &str) -> Option<String> {
    heading_problem(what, heading).or_else(|| body_problem(what, heading, body, evidence))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULE: &str = "Bad arguments exit 1, the tool's own failures exit 2";
    const WHY: &str = "So scripts can tell a wrong call from a broken tool.";
    const SAW: &str = "They said: that should exit 1";

    #[test]
    fn a_heading_is_the_rule_not_what_the_person_said() {
        assert_eq!(heading_problem("Addition 1", RULE), None);
        assert_eq!(
            heading_problem(
                "Addition 1",
                "Keep the code that talks to a bank in one place"
            ),
            None
        );
        for said in [
            "No, open the breaker after five failures in a row, not three",
            "Don't retry a 404",
            "Yes, and say so in the error",
            "They said to stop after three",
            "nope",
        ] {
            let p = heading_problem("Addition 1", said).unwrap_or_default();
            assert!(p.contains("never what the person said"), "{said}: {p}");
        }
        let long = "A ".repeat(50);
        assert!(
            heading_problem("Addition 1", &long)
                .unwrap_or_default()
                .contains("longer than 90"),
        );
        for tied in [
            "Retry in src/retry.rs with a budget",
            "Keep the breaker in crates/bank/src/breaker.rs",
            "Fix retry.rs:12 to stop after three",
            "Read https://example.com/retries before retrying",
            "Keep line 40 as it is",
        ] {
            let p = heading_problem("Addition 1", tied).unwrap_or_default();
            assert!(p.contains("holds in any project"), "{tied}: {p}");
        }
        // Words with a dot or a slash aren't paths.
        for fine in [
            "Use thiserror, not Box<dyn Error>",
            "Either/or questions get one answer",
            "Keep Cargo.toml's features few",
            "Tests run in about 1.5 seconds",
        ] {
            assert_eq!(heading_problem("Addition 1", fine), None, "{fine}");
        }
    }

    #[test]
    fn a_body_adds_a_why_and_isnt_the_evidence() {
        assert_eq!(body_problem("Addition 1", RULE, WHY, SAW), None);
        let p = |body: &str| body_problem("Addition 1", RULE, body, SAW).unwrap_or_default();
        assert!(p(RULE).contains("heading again"), "{}", p(RULE));
        assert!(
            p("**Bad arguments exit 1, the tool's own failures exit 2.**")
                .contains("heading again")
        );
        assert!(
            p("Bad arguments exit 1, the tool's own failures exit 2. Scripts need it.")
                .contains("starts its body with its heading")
        );
        assert!(
            p("They said so while the agent worked, after it had done it another way.")
                .contains("evidence, which has its own field")
        );
        assert!(p(SAW).contains("evidence, which has its own field"));
        assert!(
            body_problem(
                "Addition 1",
                RULE,
                "That should exit 1",
                "that should exit 1."
            )
            .unwrap_or_default()
            .contains("evidence again")
        );
        assert!(p("See src/main.rs for how.").contains("names a file or folder"));
        assert!(p("As https://example.com says.").contains("has a link"));
        assert!(p("See lines 40-72.").contains("gives line numbers"));
        assert_eq!(
            body_problem(
                "Addition 1",
                RULE,
                "An example:\n\n```rust\nstd::process::exit(1);\n```",
                SAW
            ),
            None,
            "code is an example, not a path"
        );
        assert_eq!(
            part_problem("Addition 1", "No, exit 1", WHY, SAW),
            heading_problem("Addition 1", "No, exit 1"),
            "the heading first"
        );
    }
}
