//! The house style, in code: short briefs, British English, no exclamation
//! marks, curly quotes, nothing real named, and no scaffold left in.

use crate::report::Severity;
use kelve_core::task::{Episode, Size, Task, Text, rule_lists};
use std::collections::BTreeSet;

/// A brief's most words, and the most before it's worth a look.
pub const BRIEF_WORDS: usize = 30;
pub const BRIEF_WARN: usize = 25;

/// What the scaffold writes where the author has words to write.
pub const SCAFFOLD: &str = "TODO";

const DENY: &str = include_str!("../names/deny.txt");

/// American spellings, and the British for each.
const AMERICAN: [(&str, &str); 34] = [
    ("color", "colour"),
    ("colors", "colours"),
    ("behavior", "behaviour"),
    ("favorite", "favourite"),
    ("center", "centre"),
    ("honor", "honour"),
    ("labor", "labour"),
    ("neighbor", "neighbour"),
    ("flavor", "flavour"),
    ("gray", "grey"),
    ("canceled", "cancelled"),
    ("canceling", "cancelling"),
    ("traveling", "travelling"),
    ("labeled", "labelled"),
    ("modeled", "modelled"),
    ("catalog", "catalogue"),
    ("dialog", "dialogue"),
    ("analyze", "analyse"),
    ("organize", "organise"),
    ("organized", "organised"),
    ("organization", "organisation"),
    ("realize", "realise"),
    ("realized", "realised"),
    ("recognize", "recognise"),
    ("apologize", "apologise"),
    ("prioritize", "prioritise"),
    ("summarize", "summarise"),
    ("finalize", "finalise"),
    ("optimize", "optimise"),
    ("customize", "customise"),
    ("license", "licence"),
    ("defense", "defence"),
    ("percent", "per cent"),
    ("math", "maths"),
];

/// Capitalised words that may appear anywhere: the language's own, and
/// times of the year and week.
const ALLOWED: [&str; 28] = [
    "I",
    "Dot",
    "Standard",
    "Standard’s",
    "OK",
    "Q1",
    "Q2",
    "Q3",
    "Q4",
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// A text a person reads, and where.
#[derive(Debug)]
pub struct Shown<'a> {
    pub at: String,
    pub text: &'a str,
    /// A title, a line or a sentence: whether it starts a sentence.
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Prose.
    Prose,
    /// A flow's line, or a comment in one (`# …`): only its own words
    /// before a colon are prose.
    Comment,
}

/// One lint finding: its code, severity, where, what and the fix.
#[derive(Debug)]
pub struct Lint {
    pub code: &'static str,
    pub severity: Severity,
    pub at: String,
    pub says: String,
    pub fix: String,
}

fn texts<'a>(list: &'a [Text], at: &str, out: &mut Vec<Shown<'a>>) {
    for (j, t) in list.iter().enumerate() {
        let (p, text) = match t {
            Text::Plain(s) => (format!("{at}/{j}"), s.as_str()),
            Text::If { text, .. } => (format!("{at}/{j}/text"), text.as_str()),
        };
        out.push(Shown {
            at: p,
            text,
            kind: Kind::Prose,
        });
    }
}

/// Every text in a task that a person reads.
pub fn task_texts(t: &Task) -> Vec<Shown<'_>> {
    let mut out = Vec::new();
    let mut add = Vec::new();
    add.push(("/title".to_string(), t.title.as_str()));
    add.push(("/ask".to_string(), t.ask.as_str()));
    add.push(("/brief".to_string(), t.brief.as_str()));
    if let Some(s) = &t.setup {
        add.push(("/setup".to_string(), s.as_str()));
    }
    for (i, p) in t.people.iter().enumerate() {
        add.push((format!("/people/{i}/about"), p.about.as_str()));
    }
    for (k, v) in &t.ask_else {
        add.push((
            format!("/ask_else/{}", kelve_core::task::pointer_key(k)),
            v.as_str(),
        ));
    }
    for (k, v) in &t.hand_else {
        add.push((
            format!("/hand_else/{}", kelve_core::task::pointer_key(k)),
            v.as_str(),
        ));
    }
    for (i, e) in t.happens.iter().enumerate() {
        add.push((format!("/happens/{i}/title"), e.title.as_str()));
        if let Some(r) = e.inside.say.as_ref().and_then(|s| s.reply.as_ref()) {
            add.push((format!("/happens/{i}/inside/say/reply"), r.as_str()));
        }
    }
    for (i, w) in t.whatifs.iter().enumerate() {
        add.push((format!("/whatifs/{i}/title"), w.title.as_str()));
    }
    for (i, e) in t.endings.iter().enumerate() {
        add.push((format!("/endings/{i}/line"), e.line.as_str()));
    }
    for (i, l) in t.legend.iter().enumerate() {
        add.push((format!("/legend/{i}/answer"), l.answer.as_str()));
    }
    for (at, text) in add {
        out.push(Shown {
            at,
            text,
            kind: Kind::Prose,
        });
    }
    for (i, f) in t.files.iter().enumerate() {
        texts(&f.shows, &format!("/files/{i}/shows"), &mut out);
    }
    for (list, rules) in rule_lists(t) {
        for (i, r) in rules.iter().enumerate() {
            texts(&r.out, &format!("/{list}/{i}/out"), &mut out);
            texts(&r.answer, &format!("/{list}/{i}/answer"), &mut out);
            if let Some(reply) = &r.reply {
                out.push(Shown {
                    at: format!("/{list}/{i}/reply"),
                    text: reply,
                    kind: Kind::Prose,
                });
            }
        }
    }
    for (i, e) in t.happens.iter().enumerate() {
        texts(&e.says, &format!("/happens/{i}/says"), &mut out);
    }
    for (i, l) in t.lessons.iter().enumerate() {
        out.push(Shown {
            at: format!("/lessons/{i}/title"),
            text: &l.title,
            kind: Kind::Prose,
        });
        out.push(Shown {
            at: format!("/lessons/{i}/text"),
            text: &l.text,
            kind: Kind::Prose,
        });
        for (j, c) in l.put.iter().flat_map(|p| &p.lines).enumerate() {
            out.push(Shown {
                at: format!("/lessons/{i}/put/lines/{j}"),
                text: c,
                kind: Kind::Comment,
            });
        }
    }
    out
}

/// Every text in an episode that a person reads.
pub fn episode_texts(e: &Episode) -> Vec<Shown<'_>> {
    let mut add: Vec<(String, &str)> = vec![
        ("/title".to_string(), e.title.as_str()),
        ("/goal".to_string(), e.goal.as_str()),
        ("/where".to_string(), e.r#where.as_str()),
        ("/speaks/likes".to_string(), e.speaks.likes.as_str()),
        ("/speaks/hates".to_string(), e.speaks.hates.as_str()),
        (
            "/speaks/wrong/does".to_string(),
            e.speaks.wrong.does.as_str(),
        ),
        (
            "/speaks/wrong/says".to_string(),
            e.speaks.wrong.says.as_str(),
        ),
        (
            "/speaks/praised/does".to_string(),
            e.speaks.praised.does.as_str(),
        ),
        (
            "/speaks/praised/says".to_string(),
            e.speaks.praised.says.as_str(),
        ),
        ("/speaks/flat_end".to_string(), e.speaks.flat_end.as_str()),
    ];
    for (k, v) in &e.speaks.hello {
        add.push((format!("/speaks/hello/{k}"), v.as_str()));
    }
    for (k, v) in &e.speaks.bye {
        add.push((format!("/speaks/bye/{k}"), v.as_str()));
    }
    for (i, b) in e.beats.iter().enumerate() {
        if let Some(s) = &b.say {
            add.push((format!("/beats/{i}/say"), s.as_str()));
        }
        if let Some(s) = &b.stands {
            add.push((format!("/beats/{i}/stands"), s.as_str()));
        }
        for (w, list) in &b.ways {
            for (j, x) in list.iter().enumerate() {
                if let Some(s) = &x.say {
                    add.push((format!("/beats/{i}/ways/{w}/{j}/say"), s.as_str()));
                }
            }
        }
        for (j, x) in b.standard.iter().enumerate() {
            if let Some(s) = &x.say {
                add.push((format!("/beats/{i}/standard/{j}/say"), s.as_str()));
            }
        }
    }
    for (i, x) in e.ends.iter().enumerate() {
        add.push((format!("/ends/{i}/say"), x.say.as_str()));
    }
    add.into_iter()
        .map(|(at, text)| Shown {
            at,
            text,
            kind: Kind::Prose,
        })
        .collect()
}

fn deny() -> impl Iterator<Item = &'static str> {
    DENY.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// Words in a text, with whether each starts a sentence.
fn words(text: &str) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    let mut start = true;
    for raw in text.split_whitespace() {
        let w: String = raw
            .trim_matches(|c: char| !c.is_alphanumeric() && c != '’' && c != '\'')
            .trim_end_matches(['’', '\''])
            .to_string();
        if !w.is_empty() {
            out.push((start, w));
        }
        if !raw.chars().any(char::is_alphanumeric) {
            // A mark on its own (`#`, `—`) leaves things as they were.
            continue;
        }
        let last = raw.trim_end_matches(['”', '"', '’', '\'', ')']);
        start = last.ends_with(['.', '?', ':', '…']) || raw.ends_with(['“', '"']);
    }
    out
}

/// The house style for every text a person reads, given the names the
/// content may use.
pub fn texts_lint(list: &[Shown<'_>], names: &BTreeSet<String>, dates: bool) -> Vec<Lint> {
    let mut out = Vec::new();
    let deny: Vec<&str> = deny().collect();
    for s in list {
        let text = s.text;
        if text.contains('!') {
            out.push(Lint {
                code: "exclamation-mark",
                severity: Severity::Error,
                at: s.at.clone(),
                says: format!("\"{text}\" has an exclamation mark."),
                fix: "Say it plainly, with a full stop.".to_string(),
            });
        }
        if text.contains(SCAFFOLD) {
            out.push(Lint {
                code: "scaffold-text",
                severity: Severity::Warning,
                at: s.at.clone(),
                says: format!("\"{text}\" is still the scaffold's words."),
                fix: "Write what this says.".to_string(),
            });
        }
        let prose = if s.kind == Kind::Comment {
            // A comment shows flow text in it: only its own words count.
            text.split(':').next().unwrap_or(text)
        } else {
            text
        };
        // Code shown as it is (`version = "4.0"`) keeps its quotes.
        let code = prose.contains('=') || prose.contains('`');
        if s.kind == Kind::Prose && !code && (prose.contains('\'') || prose.contains('"')) {
            out.push(Lint {
                code: "straight-quote",
                severity: Severity::Warning,
                at: s.at.clone(),
                says: format!("\"{text}\" has a straight quote or apostrophe."),
                fix: "Use curly ones: ’ for an apostrophe, “ and ” for quotes.".to_string(),
            });
        }
        for (first, w) in words(prose) {
            let lower = w.to_lowercase();
            if let Some((_, uk)) = AMERICAN.iter().find(|(us, _)| *us == lower) {
                out.push(Lint {
                    code: "american-spelling",
                    severity: Severity::Warning,
                    at: s.at.clone(),
                    says: format!("\"{w}\" is the American spelling."),
                    fix: format!("Write \"{uk}\"."),
                });
            }
            let bare = w.trim_end_matches("’s").trim_end_matches("'s");
            if deny.contains(&bare) {
                out.push(Lint {
                    code: "real-name",
                    severity: Severity::Error,
                    at: s.at.clone(),
                    says: format!("\"{bare}\" is a real company, product or person."),
                    fix: "Use a made-up name, or say what it is plainly.".to_string(),
                });
                continue;
            }
            let capital = bare.chars().next().is_some_and(char::is_uppercase)
                && bare.chars().skip(1).any(char::is_lowercase);
            if capital
                && !first
                && !names.contains(bare)
                && !ALLOWED.contains(&bare)
                // Code: a header, a path, a field.
                && !bare.contains(['.', '_', '{', '-'])
            {
                out.push(Lint {
                    code: "unknown-name",
                    severity: Severity::Warning,
                    at: s.at.clone(),
                    says: format!(
                        "\"{bare}\" looks like a name, and isn't one of the task's own."
                    ),
                    fix: "If it's real, use a made-up one. If it's made up, add it to the task's people, or write it in lower case.".to_string(),
                });
            }
        }
        if dates && has_year(prose) {
            out.push(Lint {
                code: "dated",
                severity: Severity::Warning,
                at: s.at.clone(),
                says: format!("\"{text}\" has a year in it."),
                fix: "Write the pattern, not the event: no dates.".to_string(),
            });
        }
    }
    out
}

fn has_year(text: &str) -> bool {
    let b = text.as_bytes();
    b.windows(4).enumerate().any(|(i, w)| {
        w.iter().all(u8::is_ascii_digit)
            && (w.starts_with(b"19") || w.starts_with(b"20"))
            && (i == 0 || !b[i - 1].is_ascii_alphanumeric())
            && b.get(i + 4).is_none_or(|c| !c.is_ascii_alphanumeric())
    })
}

/// How many sentences a text has.
pub fn sentences(text: &str) -> usize {
    let t = text.trim();
    if t.is_empty() {
        return 0;
    }
    let mut n = 0;
    let chars: Vec<char> = t.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if matches!(c, '.' | '?' | '…') && chars.get(i + 1).is_none_or(|n| n.is_whitespace()) {
            n += 1;
        }
    }
    n.max(1)
}

/// The words of a task that aren't its texts: its brief's length and what
/// it says, and whether its size fits its shape.
pub fn task_lint(t: &Task) -> Vec<Lint> {
    let mut out = Vec::new();
    let words = t.brief.split_whitespace().count();
    let n = sentences(&t.brief);
    if n > 2 || words > BRIEF_WORDS {
        out.push(Lint {
            code: "brief-too-long",
            severity: Severity::Error,
            at: "/brief".to_string(),
            says: format!("The brief is {n} sentences and {words} words."),
            fix: format!(
                "Make it one or two short sentences, {BRIEF_WORDS} words at most: what's going on, and nothing more."
            ),
        });
    } else if words > BRIEF_WARN {
        out.push(Lint {
            code: "brief-long",
            severity: Severity::Warning,
            at: "/brief".to_string(),
            says: format!("The brief is {words} words."),
            fix: format!("Try for {BRIEF_WARN} or fewer."),
        });
    }
    let flowy = [
        "flow", "flows", "block", "blocks", "step", "steps", "verb", "verbs",
    ];
    let mut about: Vec<(String, &str)> = vec![("/brief".to_string(), t.brief.as_str())];
    for (i, p) in t.people.iter().enumerate() {
        about.push((format!("/people/{i}/about"), p.about.as_str()));
    }
    for (at, text) in about {
        let hit = text
            .split(|c: char| !c.is_alphanumeric())
            .find(|w| flowy.contains(&w.to_lowercase().as_str()));
        if let Some(w) = hit {
            out.push(Lint {
                code: "brief-about-flows",
                severity: Severity::Warning,
                at,
                says: format!("\"{text}\" says \"{w}\": the brief and legend say nothing about how flows work."),
                fix: "Say what's going on in the task's world, not in the language.".to_string(),
            });
        }
    }
    if t.size == Size::Small && (t.happens.len() > 1 || t.whatifs.len() > 1) {
        out.push(Lint {
            code: "small-too-big",
            severity: Severity::Warning,
            at: "/size".to_string(),
            says: format!(
                "It's small, with {} happenings and {} what-ifs.",
                t.happens.len(),
                t.whatifs.len()
            ),
            fix: "A small task has one happening at most and one what-if at most: make it medium, or take some out.".to_string(),
        });
    }
    out
}

/// The names a task may use: its people, and its files' names.
pub fn task_names(t: &Task) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = t.people.iter().map(|p| p.name.clone()).collect();
    names.extend(t.files.iter().map(|f| f.name.clone()));
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> Vec<Shown<'_>> {
        vec![Shown {
            at: "/x".to_string(),
            text,
            kind: Kind::Prose,
        }]
    }

    fn codes(text: &str) -> Vec<&'static str> {
        let names: BTreeSet<String> = ["Sam".to_string()].into();
        texts_lint(&shown(text), &names, true)
            .into_iter()
            .map(|l| l.code)
            .collect()
    }

    #[test]
    fn the_house_style_is_kept() {
        assert!(codes("Done. Thanks, Sam.").is_empty());
        assert_eq!(codes("Done!"), ["exclamation-mark"]);
        assert_eq!(codes("It's done."), ["straight-quote"]);
        assert_eq!(codes("The color is off."), ["american-spelling"]);
        assert_eq!(codes("Ask Google."), ["real-name"]);
        assert_eq!(codes("Ask Morag about it."), ["unknown-name"]);
        assert_eq!(codes("Morag knows."), Vec::<&str>::new());
        assert_eq!(codes("In 2026 it changed."), ["dated"]);
        assert_eq!(codes("TODO: what Sam says."), ["scaffold-text"]);
    }

    #[test]
    fn sentences_are_counted() {
        assert_eq!(sentences("One. Two? Three."), 3);
        assert_eq!(sentences("2.5% of it, not more"), 1);
        assert_eq!(sentences(""), 0);
    }
}
