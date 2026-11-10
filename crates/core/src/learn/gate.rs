//! What a part the learn job hands in must be, past its shape: its heading
//! the rule, its body the why. The instructions ask for both; this holds
//! the answer to them, so a weaker model's answer never puts the person's
//! raw message under a `###`, their words again as the why, or a path from
//! the work it came from into a skill that goes to every project. Every
//! problem is a sentence the agent can act on, and the answer goes back
//! once with it, as every shape problem does.

use std::sync::LazyLock;

use regex::Regex;

use crate::skills::{MOST_HEADING, normalise};
use crate::text::re;

/// What a text starts with when it's said to the agent, or an answer to it,
/// rather than a rule: "No, use walkdir", "Nope", "Yes, and say so", "I
/// said exit 1", "Actually, a loop". "No secrets in logs" and "Wait for the
/// lock" are rules, so a "no" or a "wait" counts only as a reply's opening.
static SAID: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        ^(?:
            (?:no|actually|wait|hmm|ok|okay)\s*(?:[,.!:;—–]|$)
          | no\s+(?:i|you|we|that|this|not|just|please)\b
          | (?:nope|yes|yeah|yep)\b
          | (?:they|you|i|the\s+person|as\s+i|like\s+i)\s+said\b
        )
        ")
});

/// A rule that says what not to do: "Don't unwrap in library code", "Never
/// log a token". What follows is the rule's own words.
static NOT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:don['’]?t|do\s+not|never)\b"));

/// Words that point back at what was just done, which a rule never needs:
/// "Don't do that", "Do not do this", "Never do it again".
const BACK: [&str; 8] = [
    "that", "this", "it", "them", "those", "these", "again", "so",
];

/// The most words after "Don't" in a reply that points back at what was
/// just done; a rule that says what not to do names it, in more.
const MOST_BACK_WORDS: usize = 4;

/// How a text opens when it's said to the agent, or an answer to it, not a
/// rule: "No,", "I said", or a "Don't" that names nothing but what was just
/// done ("Don't do that"). None when it reads as a rule, "Don't" or not.
pub fn said(text: &str) -> Option<String> {
    let text = text.trim();
    if let Some(m) = SAID.find(text) {
        let opening = m
            .as_str()
            .trim_end_matches([',', '.', '!', ':', ';', '—', '–', ' ']);
        return Some(opening.to_string());
    }
    let m = NOT.find(text)?;
    let rest: Vec<String> = text[m.end()..]
        .split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let points_back =
        rest.len() <= MOST_BACK_WORDS && rest.iter().any(|w| BACK.contains(&w.as_str()));
    (rest.is_empty() || points_back).then(|| {
        let opening = text.split([',', ';', ':']).next().unwrap_or(text);
        opening.trim_end_matches(['.', '!', ' ']).to_string()
    })
}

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
    if let Some(said) = said(heading) {
        return Some(format!(
            "{what}'s heading starts with “{said}”: a heading is the rule itself, in a few words, never what the person said or an answer to them. It may say what not to do, as in “Don't unwrap in library code”."
        ));
    }
    if heading.chars().count() > MOST_HEADING {
        return Some(format!(
            "{what}'s heading is longer than {MOST_HEADING} characters: say the rule in a few words, and why in its body."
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
    if let Some(said) = said(body) {
        return Some(format!(
            "{what} (“{}”) starts its body with “{said}”: that's evidence, which has its own field. The body says why the rule holds.",
            heading.trim()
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
        assert_eq!(heading_problem("Addition 1", "Don't do that"), Some("Addition 1's heading starts with “Don't do that”: a heading is the rule itself, in a few words, never what the person said or an answer to them. It may say what not to do, as in “Don't unwrap in library code”.".into()));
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
    fn a_rule_may_say_what_not_to_do_and_a_reply_is_never_a_rule() {
        for rule in [
            "Don't unwrap in library code",
            "Don’t unwrap in library code",
            "Do not commit generated files",
            "Never log a token, even masked",
            "Don't retry a 4xx; retry timeouts and 5xx",
            "Don't hold a std Mutex guard across .await",
            "Never take a String for a path; take a PathBuf",
            "Don't add a dependency for a few lines",
            "Do not run migrations by hand in tests",
            "Don't panic",
            "No unwrap in library code",
            "No secrets in logs",
            "Nothing blocking on the async runtime",
            "Noisy tests fail the build",
            "Yesterday's runs are kept a week",
            "Wait for the lock before calling the bank",
            "OK to unwrap in tests",
            "Bad arguments exit 2, the tool's own failures exit 1",
            "Walk folders with walkdir",
        ] {
            assert_eq!(said(rule), None, "{rule}");
            assert_eq!(heading_problem("Addition 1", rule), None, "{rule}");
        }
        for (reply, opening) in [
            ("No, use walkdir", "No"),
            (
                "no, open the breaker after five failures in a row, not three",
                "no",
            ),
            ("No", "No"),
            ("No that's wrong", "No that"),
            ("Nope", "Nope"),
            ("nope, exit 1", "nope"),
            ("Yes, and say so in the error", "Yes"),
            ("Yeah that's fine", "Yeah"),
            ("They said to stop after three", "They said"),
            ("I said exit 1", "I said"),
            ("You said you'd use walkdir", "You said"),
            ("The person said to use walkdir", "The person said"),
            ("As I said, walkdir", "As I said"),
            ("Actually, use a loop", "Actually"),
            ("Wait, not like that", "Wait"),
            ("Don't do that", "Don't do that"),
            ("Do not do this", "Do not do this"),
            ("Don't do that again", "Don't do that again"),
            ("Never do that", "Never do that"),
            ("Don't touch it", "Don't touch it"),
            ("Don't do that, use walkdir", "Don't do that"),
            ("Don't!", "Don't"),
            ("Don’t do this.", "Don’t do this"),
        ] {
            assert_eq!(said(reply).as_deref(), Some(opening), "{reply}");
            let p = heading_problem("Addition 1", reply).unwrap_or_default();
            assert!(p.contains("never what the person said"), "{reply}: {p}");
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
