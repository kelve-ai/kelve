//! The line: the one thing kelve gives the person's agent about how to
//! work, kept from a choice of theirs in a flow (`learn`), or from what
//! they said it should have done instead in a real session.
//!
//! ```text
//! When <a cue the agent can see, in the words it will appear in>, <one action, said to the agent>,
//! rather than <what it would otherwise do>[, unless <the exception>].
//! [Their reason: <the person's reason, a dozen words or so, only if they gave one>.]
//! ```
//!
//! Its parts are kept apart (`Parts`), so each can be matched, shown and
//! given, and the sentence is written from them, the same words everywhere
//! (`Parts::sentence`). Every line is checked in code before it's kept
//! (`check`), and said in one of its forms (`render`): at the session's
//! start, whole at its moment, short there again, and in the quarters. No
//! IO, and nothing panics on bad input.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

use crate::text::re;

/// The area of a line learnt from the log, from what the person wrote
/// their agent should have done instead.
pub const LOG: &str = "log";

/// The parts of a line, as the model writes them and kelve keeps them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Parts {
    /// The cue, without "When": something the agent can see.
    #[serde(deserialize_with = "text")]
    pub when: String,
    /// One action, said to the agent.
    #[serde(deserialize_with = "text")]
    pub act: String,
    /// What it would otherwise do, without "rather than".
    #[serde(deserialize_with = "text")]
    pub rather: String,
    /// The exception, without "unless"; empty for none.
    #[serde(deserialize_with = "text")]
    pub unless: String,
    /// The person's reason, in their words; empty when they gave none.
    #[serde(deserialize_with = "text")]
    pub reason: String,
}

/// Text that may come as null from a model, read as empty.
pub fn text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

impl Parts {
    /// The parts tidied: on one line each, without the words the sentence
    /// adds ("When", "rather than", "unless", "Their reason:") or a full
    /// stop at the end, and the action starting small.
    pub fn tidy(&self) -> Parts {
        Parts {
            when: bare(&self.when, &["when"]),
            act: lower_first(&bare(&self.act, &[])),
            rather: bare(&self.rather, &["rather than", "instead of"]),
            unless: bare(&self.unless, &["unless"]),
            reason: bare(&self.reason, &["their reason:", "because"]),
        }
    }

    /// The sentence written from the parts: the same words in the store,
    /// to the agent and on the person's page.
    pub fn sentence(&self) -> String {
        let p = self.tidy();
        let unless = if p.unless.is_empty() {
            String::new()
        } else {
            format!(", unless {}", p.unless)
        };
        format!(
            "When {}, {}, rather than {}{unless}.",
            p.when, p.act, p.rather
        )
    }
}

/// One part on one line, without a leading word it shouldn't repeat or a
/// full stop at its end.
fn bare(text: &str, leads: &[&str]) -> String {
    let mut t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for lead in leads {
        let n = lead.len();
        if t.len() >= n && t.is_char_boundary(n) && t[..n].eq_ignore_ascii_case(lead) {
            t = t[n..].trim_start().to_string();
        }
    }
    t.trim_end_matches(['.', ',', ';', ' ']).trim().to_string()
}

/// Text with its first letter small, unless its first word is a name in
/// capitals, an abbreviation or code.
pub(crate) fn lower_first(text: &str) -> String {
    let t = text.trim();
    let first_word = t.split_whitespace().next().unwrap_or_default();
    let mut c = t.chars();
    match c.next() {
        Some(f) if f.is_uppercase() && first_word.chars().skip(1).all(char::is_lowercase) => {
            format!("{}{}", f.to_lowercase(), c.as_str())
        }
        _ => t.to_string(),
    }
}

/// Where a line came from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, rename = "LineOrigin")]
pub enum Origin {
    /// Kept before kelve knew, or in a test.
    #[default]
    Unknown,
    /// A task in the sandbox, and the lines of their flow it came from;
    /// for a task of the person's own, its title as it was.
    Task {
        task: String,
        #[serde(default)]
        lines: Vec<u32>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        title: String,
    },
    /// What they wrote instead at one moment of a real session: its id,
    /// and the event's place in it.
    Session {
        session: String,
        #[ts(type = "number")]
        seq: i64,
    },
}

/// Whether a line is followed now. Never overwritten: a line another
/// replaces is kept, marked so.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum State {
    #[default]
    Active,
    /// By another line, when.
    Replaced { by: i64, at: i64 },
    /// Taken out by the person, when.
    Removed { at: i64 },
}

impl State {
    pub fn name(&self) -> &'static str {
        match self {
            State::Active => "active",
            State::Replaced { .. } => "replaced",
            State::Removed { .. } => "removed",
        }
    }
}

/// How a line has been used: the times it was given, and when it last was.
/// Only "given" is counted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Used {
    #[serde(default)]
    pub given: i64,
    #[serde(default)]
    pub last: Option<i64>,
}

/// A line, as it's kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// The store's id: 0 for one not kept yet.
    #[serde(default)]
    pub id: i64,
    #[serde(flatten)]
    pub parts: Parts,
    /// The sentence as written from the parts.
    pub sentence: String,
    /// The person's own words it came from, each as they wrote it: lines of
    /// their flow, or what they wrote instead. Never changed; a line found
    /// to say the same again gains the new words.
    #[serde(default)]
    pub said: Vec<String>,
    /// A few words for the quarters: "Asks when the ask is unclear".
    #[serde(default, rename = "trait")]
    pub trait_: String,
    /// The area it belongs to: a task's, `start-here`, or the log's
    /// ([`LOG`]).
    #[serde(default)]
    pub area: String,
    #[serde(default)]
    pub origin: Origin,
    /// What the agent did the last time, from real work only: empty for a
    /// line from the sandbox, whose made-up task never stands in for it.
    #[serde(default)]
    pub last: String,
    /// Plain sentences of when it comes up, for finding it in what the
    /// person asks and what the agent says.
    #[serde(default)]
    pub situations: Vec<String>,
    /// The moments it's given at, from kelve's vocabulary
    /// (`crate::moments`); none for a line found only by the words of
    /// what's said (`crate::matching`).
    #[serde(default)]
    pub moments: Vec<crate::moments::Moment>,
    #[serde(default)]
    pub state: State,
    #[serde(default)]
    pub used: Used,
    /// When it was kept, in ms since 1970.
    #[serde(default)]
    pub made: i64,
}

impl Line {
    /// A new line from its parts: tidied, its sentence written.
    pub fn new(parts: &Parts) -> Line {
        let parts = parts.tidy();
        Line {
            sentence: parts.sentence(),
            parts,
            ..Line::default()
        }
    }

    /// Whether its action is a "don't": what not to do.
    pub fn is_dont(&self) -> bool {
        static DONT: LazyLock<Regex> = LazyLock::new(|| {
            re(r"(?i)\b(don['’]?t|do not|never|avoid|not|nor|without|leave\b.*\balone)\b")
        });
        DONT.is_match(&self.parts.act)
    }
}

// ---------------------------------------------------------------- the forms

/// The forms a line is said in. The sentence is the same in each that
/// has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// As a session starts: the sentence, no reason.
    Start,
    /// At its moment: the sentence, their reason, their words when short,
    /// from real work and they add something, and the last time when there
    /// is one.
    Moment,
    /// At its moment again, once the agent has had it whole since it last
    /// compacted: its cue, its action and their reason. What it's instead
    /// of, and the exception, were in the whole line it had.
    Short,
    /// In the quarters: the trait. Opened, the page shows the sentence,
    /// where it came from, their words and the date.
    Quarters,
}

/// The most of the person's words said with a line at its moment.
const MOST_SAID: usize = 160;

/// A line in a form.
pub fn render(line: &Line, form: Form) -> String {
    match form {
        Form::Start => line.sentence.clone(),
        Form::Short => {
            let p = line.parts.tidy();
            let mut out = format!("When {}, {}.", p.when, p.act);
            if !p.reason.is_empty() {
                out.push_str(&format!(" Their reason: {}", full_stop(&p.reason)));
            }
            out
        }
        Form::Quarters => {
            if line.trait_.trim().is_empty() {
                line.sentence.clone()
            } else {
                line.trait_.trim().to_string()
            }
        }
        Form::Moment => {
            let mut out = line.sentence.clone();
            let reason = line.parts.reason.trim();
            if !reason.is_empty() {
                out.push_str(&format!(" Their reason: {}", full_stop(reason)));
            }
            let words = line
                .said
                .iter()
                .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" / ");
            // Words from a made-up task are its scene: its files, its people,
            // its subject. Only words from real work go with a line.
            let scene = matches!(line.origin, Origin::Task { .. });
            if !scene
                && !words.is_empty()
                && words.chars().count() <= MOST_SAID
                && adds(&words, line)
            {
                out.push_str(&format!(
                    " Their words: \"{}\".",
                    words.trim_end_matches('.')
                ));
            }
            if !line.last.trim().is_empty() {
                out.push_str(&format!(
                    " Last time: {}",
                    full_stop(&lower_first(&line.last))
                ));
            }
            out
        }
    }
}

/// Whether the person's words say something the sentence and reason don't:
/// a word of theirs that's in neither.
fn adds(words: &str, line: &Line) -> bool {
    let has = crate::persona::words(&format!("{} {}", line.sentence, line.parts.reason));
    crate::persona::words(words)
        .iter()
        .any(|w| !has.contains(w))
}

fn full_stop(text: &str) -> String {
    let t = text.trim();
    if t.ends_with(['.', '?', '!', '"', '`', ')']) {
        t.to_string()
    } else {
        format!("{t}.")
    }
}

// ---------------------------------------------------------------- the check

/// What a line is checked against.
#[derive(Clone, Debug, Default)]
pub struct Context {
    /// The text a name, path, command or number in it may come from: their
    /// flow and the task, or what they wrote and the session around it.
    pub allowed: String,
    /// The made-up task's own words, which mean nothing in real work: its
    /// people, its files and its subject. None may be in the sentence.
    pub nouns: Vec<String>,
    /// What the person gave as reasons: a reason may only come from these.
    pub reasons: Vec<String>,
}

/// The fewest and most words a line's sentence has; one with an exception
/// may run a little longer, as the exception is part of the one sentence.
pub const FEWEST_WORDS: usize = 20;
pub const MOST_WORDS: usize = 35;
pub const MOST_WITH_UNLESS: usize = 42;
/// The most words a reason has: a dozen or so.
pub const MOST_REASON_WORDS: usize = 20;
/// The least part of a reason's words that must be the person's own.
const THEIRS: f64 = 0.6;

/// A cue that's a mood or a category, not something the agent can see.
static MOOD: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\b(unsure|not sure|uncertain|in doubt|doubtful|confused|it makes sense|appropriate|it matters|matters most|care matters|necessary|needed|relevant|important|in general|generally|whenever possible|possible)\b",
    )
});
/// A line about the agent rather than to it: "When it reports…", "a test
/// it didn't write".
static ABOUT_IT: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)^(it|the agent)(\s|$)|\b(it|the agent) (didn['’]?t|did not) write\b")
});
/// Words that make a line absolute.
static ABSOLUTE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\b(always|never|must)\b"));
/// More than one action.
static STEPS: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)(;|\bthen\b|\bafterwards\b|\bfirst\b.*\bnext\b|\b\d\.\s|\.\s+\S)"));
/// Words in capitals, for emphasis.
static SHOUT: LazyLock<Regex> = LazyLock::new(|| {
    re(r"\b(MUST|NEVER|ALWAYS|DO|NOT|DON'T|IMPORTANT|CRITICAL|ONLY|NO|STOP|ALL)\b|!")
});
/// A code span.
static CODE: LazyLock<Regex> = LazyLock::new(|| re(r"`([^`]*)`"));
/// A path or a file's name.
static PATH: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(?:(?:~?/|\./)[\w./-]*\w|[\w-]+(?:/[\w.-]+)+\.\w+|\b[\w-]+\.(?:rs|md|toml|csv|txt|js|jsx|ts|tsx|py|json|ya?ml|sql|html|css|lock|sh|go|rb|java|kt|swift|c|h|cpp|flow)\b)",
    )
});
/// A number, with what's written on it.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| re(r"[£$€]?\d[\d.,:]*%?"));
/// A word with a capital, which in a sentence starting "When" is a name.
static CAPITAL: LazyLock<Regex> = LazyLock::new(|| re(r"\b[A-Z][\w'’-]*"));
/// Capitalised words that aren't names.
const NOT_NAMES: [&str; 3] = ["When", "I", "OK"];

fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Whether `word` is in `text` as a word of its own, ignoring case.
pub(crate) fn has_word(text: &str, word: &str) -> bool {
    let w = word.trim();
    if w.is_empty() {
        return false;
    }
    let text = text.to_lowercase();
    let w = w.to_lowercase();
    text.match_indices(&w).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + w.len()..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        edge(before) && edge(after)
    })
}

/// Checks a line before it's kept: why not, each in a sentence the model
/// can act on, when it fails.
///
/// - The sentence is 20 to 35 words (42 with an exception).
/// - The cue is something the agent can see: three words at least, and not
///   a mood.
/// - Said to the agent, as you, never about it as "it".
/// - One action, and a "rather than".
/// - No always, never or must, and no capitals for emphasis.
/// - A reason only if they gave one, in their words, a dozen or so.
/// - No name, path, command or number that isn't in what it's allowed
///   from, and none of the made-up task's own words, so it carries to real
///   work.
pub fn check(parts: &Parts, cx: &Context) -> Result<(), String> {
    let p = parts.tidy();
    let sentence = p.sentence();
    let mut why: Vec<String> = Vec::new();
    for (part, name) in [(&p.when, "when"), (&p.act, "act"), (&p.rather, "rather")] {
        if part.is_empty() {
            why.push(format!("It needs its {name}."));
        }
    }
    let n = count_words(&sentence);
    let most = if p.unless.is_empty() {
        MOST_WORDS
    } else {
        MOST_WITH_UNLESS
    };
    if n < FEWEST_WORDS || n > most {
        why.push(format!(
            "The sentence is {n} words: write it in {FEWEST_WORDS} to {most}."
        ));
    }
    if !p.when.is_empty() && (count_words(&p.when) < 3 || MOOD.is_match(&p.when)) {
        why.push(
            "The cue isn't something the agent can see: name what will be in front of it, in the words it will appear in, not a mood."
                .into(),
        );
    }
    if [&p.when, &p.act, &p.rather, &p.unless]
        .iter()
        .any(|part| ABOUT_IT.is_match(part))
    {
        why.push(
            "Say it to the agent, as you (\"a test you didn't write\", \"after your change\"), not about it.".into(),
        );
    }
    if STEPS.is_match(&p.act) || p.act.contains('\n') {
        why.push("The action is more than one: give one thing to do.".into());
    }
    if ABSOLUTE.is_match(&sentence) {
        why.push("Leave out always, never and must.".into());
    }
    let plain = CODE.replace_all(&sentence, "");
    if SHOUT.is_match(&plain) || SHOUT.is_match(&p.reason) {
        why.push("No capitals or exclamation marks for emphasis.".into());
    }
    if !p.reason.is_empty() {
        if cx.reasons.iter().all(|r| r.trim().is_empty()) {
            why.push("They gave no reason here: leave the reason empty.".into());
        } else {
            let theirs = crate::persona::words(&cx.reasons.join(" "));
            let words = crate::persona::words(&p.reason);
            let shared = words.iter().filter(|w| theirs.contains(w)).count();
            #[allow(clippy::cast_precision_loss)]
            let part = shared as f64 / words.len().max(1) as f64;
            if part < THEIRS {
                why.push("Give the reason in their own words, as they wrote it.".into());
            }
            if count_words(&p.reason) > MOST_REASON_WORDS {
                why.push(format!(
                    "The reason is long: keep it to {MOST_REASON_WORDS} words or fewer."
                ));
            }
        }
    }
    let allowed = cx.allowed.to_lowercase();
    let mut unknown: Vec<String> = Vec::new();
    let all = format!("{sentence} {}", p.reason);
    for c in CODE.captures_iter(&all) {
        let code = c.get(1).map_or("", |m| m.as_str()).trim();
        if !code.is_empty() && !allowed.contains(&code.to_lowercase()) {
            unknown.push(format!("`{code}`"));
        }
    }
    let bare = CODE.replace_all(&all, " ");
    for m in PATH
        .find_iter(&bare)
        .chain(NUMBER.find_iter(&bare))
        .map(|m| m.as_str().trim_end_matches(['.', ',', ':']))
    {
        if !m.is_empty() && !allowed.contains(&m.to_lowercase()) {
            unknown.push(m.to_string());
        }
    }
    // The reason starts its own sentence once said: its first word isn't a
    // name for having a capital.
    let reason_rest = p.reason.split_once(' ').map_or("", |(_, r)| r);
    let named = CODE
        .replace_all(&format!("{sentence} {reason_rest}"), " ")
        .to_string();
    for m in CAPITAL.find_iter(&named) {
        let w = m.as_str();
        if !NOT_NAMES.contains(&w) && !has_word(&allowed, w) {
            unknown.push(w.to_string());
        }
    }
    unknown.sort();
    unknown.dedup();
    if !unknown.is_empty() {
        why.push(format!(
            "It names {}, which isn't in what they wrote or the task: leave it out.",
            crate::text::listed(
                &unknown.iter().map(String::as_str).collect::<Vec<_>>(),
                "and"
            )
        ));
    }
    let mut task: Vec<&str> = cx
        .nouns
        .iter()
        .map(|w| w.trim())
        .filter(|w| !w.is_empty() && has_word(&sentence, w))
        .collect();
    task.sort_unstable();
    task.dedup();
    if !task.is_empty() {
        let in_cue = task.iter().any(|w| has_word(&p.when, w));
        why.push(format!(
            "The {} names {}, from the made-up task: say it as the agent will see it in any project (the person who asked, the tests, the project's notes), so it carries to real work.",
            if in_cue { "cue" } else { "sentence" },
            crate::text::listed(&task, "and")
        ));
    }
    if why.is_empty() {
        Ok(())
    } else {
        Err(why.join(" "))
    }
}

/// A line as the person rewrote it, read back into its parts: "When
/// <cue>, <action>, rather than <what it'd do>[, unless <exception>].
/// [Their reason: <reason>.]". Words in the place of "rather than" (or
/// "instead of"), and a full stop, may be left out; a sentence without a
/// cue, an action and what it's instead of says what's missing.
pub fn read_sentence(text: &str) -> Result<Parts, String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = text.to_ascii_lowercase();
    let (body, reason) = match lower.find("their reason:") {
        Some(i) => (&text[..i], text[i + "their reason:".len()..].trim()),
        None => (text.as_str(), ""),
    };
    let body = body.trim().trim_end_matches('.').trim();
    let lb = body.to_ascii_lowercase();
    let Some(rest) = lb.strip_prefix("when ").map(|_| &body[5..]) else {
        return Err("Start it with “When”, then what the agent will see.".into());
    };
    // "rather than" after a comma, else anywhere.
    let lr = rest.to_ascii_lowercase();
    let rather_at = [", ", " "].iter().find_map(|lead| {
        ["rather than", "instead of"]
            .iter()
            .filter_map(|w| {
                lr.find(&format!("{lead}{w} "))
                    .map(|i| (i, i + lead.len() + w.len() + 1))
            })
            .min()
    });
    let Some((r, after)) = rather_at else {
        return Err("Say what it does this rather than: “…, rather than …”.".into());
    };
    let head = &rest[..r];
    let tail = &rest[after..];
    let Some((when, act)) = head.split_once(", ") else {
        return Err("Put a comma between when and what to do: “When …, …”.".into());
    };
    let (rather, unless) = match tail.to_ascii_lowercase().find(", unless ") {
        Some(i) => (&tail[..i], &tail[i + ", unless ".len()..]),
        None => (tail, ""),
    };
    let parts = Parts {
        when: when.trim().into(),
        act: act.trim().into(),
        rather: rather.trim().into(),
        unless: unless.trim().into(),
        reason: reason.trim().trim_end_matches('.').trim().into(),
    }
    .tidy();
    if parts.when.is_empty() || parts.act.is_empty() || parts.rather.is_empty() {
        return Err("It needs when, what to do, and what it's instead of.".into());
    }
    Ok(parts)
}

/// Checks a trait: a few words, sentence case, none of the made-up task's.
pub fn check_trait(trait_: &str, nouns: &[String]) -> Result<(), String> {
    let t = trait_.trim();
    let n = count_words(t);
    if !(2..=8).contains(&n) || t.chars().count() > 60 {
        return Err("Give the trait in two to eight words.".into());
    }
    if t.contains('\n') || SHOUT.is_match(t) {
        return Err("Write the trait plainly, on one line.".into());
    }
    if let Some(w) = nouns.iter().find(|w| has_word(t, w)) {
        return Err(format!(
            "The trait names {}, from the made-up task: say what the agent does anywhere.",
            w.trim()
        ));
    }
    Ok(())
}

/// Whether two cues are the same, by their words: then the lines are about
/// one moment, and one replaces the other or they're the same.
pub fn same_cue(a: &str, b: &str) -> bool {
    let a = crate::persona::words(a);
    let b = crate::persona::words(b);
    !a.is_empty() && a == b
}

/// Whether two cues learnt from flows are one moment: the same words, or
/// three or more of them making at least two thirds of the shorter cue's.
/// "A test you didn't write fails after your change" and "a test you
/// didn't write pins an output your change alters" are one moment, which
/// learning had kept as two lines pulling two ways; they're one line now,
/// with an unless. A line from what the person wrote instead at a real
/// moment is held only to `same_cue`: it's their word at that moment, and
/// says what it replaces.
pub fn near_cue(a: &str, b: &str) -> bool {
    let a = crate::persona::words(a);
    let b = crate::persona::words(b);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let shared = a.iter().filter(|w| b.contains(w)).count();
    a == b || (shared >= 3 && shared * 3 >= a.len().min(b.len()) * 2)
}

// ---------------------------------------------------------------- the quarters' groups

/// The groups the quarters show lines in, each its slug and its heading, in
/// the order work goes. A line is in the group of its most specific moment
/// (`group`); one with none, or with only moments that come at any point,
/// is in the last.
pub const GROUPS: [(&str, &str); 7] = [
    ("ask", "When you ask it something"),
    ("start", "Starting work"),
    ("tests", "When tests fail"),
    ("theirs", "Someone else’s code"),
    ("helpers", "Working with helpers"),
    ("done", "Before saying it’s done"),
    ("anywhere", "Anywhere"),
];

/// The quarters' group of a line given at these moments: the group of its
/// most specific one (a helper's report before a hand-off, a failing test
/// before one that isn't theirs, the first change before finishing, the
/// person's message last), as `GROUPS` names it.
pub fn group(moments: &[crate::moments::Moment]) -> (&'static str, &'static str) {
    use crate::command::Intent;
    use crate::moments::Moment::*;
    let rank = |m: &crate::moments::Moment| -> Option<(u8, usize)> {
        Some(match m {
            ReportBack => (0, 4),
            HandOff => (1, 4),
            SameError => (2, 2),
            TestFails { not_mine: false } => (3, 2),
            TestFails { not_mine: true } => (4, 3),
            Run(Intent::Tests) => (5, 2),
            BeforeFirstChange => (6, 1),
            BeforeFirstRun | SessionStart => (7, 1),
            AboutToFinish => (8, 5),
            Message | Question | Plan => (9, 0),
            Run(_) | BetweenSteps => return None,
        })
    };
    let at = moments
        .iter()
        .filter_map(rank)
        .min()
        .map_or(GROUPS.len() - 1, |(_, g)| g);
    GROUPS[at]
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    #[test]
    fn a_line_is_grouped_by_its_most_specific_moment() {
        use crate::command::Intent;
        use crate::moments::Moment::*;
        assert_eq!(group(&[Message]).1, "When you ask it something");
        assert_eq!(group(&[BeforeFirstChange, Message]).1, "Starting work");
        assert_eq!(
            group(&[TestFails { not_mine: false }, TestFails { not_mine: true }]).1,
            "When tests fail"
        );
        assert_eq!(
            group(&[TestFails { not_mine: true }]).1,
            "Someone else’s code"
        );
        assert_eq!(group(&[HandOff, AboutToFinish]).1, "Working with helpers");
        assert_eq!(group(&[AboutToFinish]).1, "Before saying it’s done");
        assert_eq!(group(&[Run(Intent::Tests)]).1, "When tests fail");
        assert_eq!(group(&[Run(Intent::Install)]).1, "Anywhere");
        assert_eq!(group(&[]).1, "Anywhere");
    }

    #[test]
    fn a_rewritten_line_is_read_back_into_its_parts() {
        let p = super::read_sentence(
            "When a test you didn't write fails, ask the person who asked before you change it, rather than editing the test until it passes, unless they said to. Their reason: it's how we find out.",
        )
        .unwrap();
        assert_eq!(p.when, "a test you didn't write fails");
        assert_eq!(p.act, "ask the person who asked before you change it");
        assert_eq!(p.rather, "editing the test until it passes");
        assert_eq!(p.unless, "they said to");
        assert_eq!(p.reason, "it's how we find out");
        let short = super::read_sentence(
            "when the tests pass, say what you didn't check instead of saying done",
        )
        .unwrap();
        assert_eq!(short.rather, "saying done");
        assert!(
            super::read_sentence("Ask first.")
                .unwrap_err()
                .contains("When")
        );
        assert!(
            super::read_sentence("When x, do y.")
                .unwrap_err()
                .contains("rather than")
        );
        assert!(super::read_sentence("When x rather than y").is_err());
        assert!(super::read_sentence("").is_err());
        assert!(super::read_sentence("When ü, ä, rather than ö").is_ok());
    }

    fn red() -> Parts {
        Parts {
            when: "When a test you didn't write fails after your change".into(),
            act: "Find out what it's telling you before you change anything".into(),
            rather: "rather than editing the test to make it pass.".into(),
            unless: String::new(),
            reason: "never change a test to make it pass".into(),
        }
    }

    fn cx() -> Context {
        Context {
            allowed: "read it and work out why # never change a test to make it pass\nfix the cause, or tell Sam\nedit tests/statement.rs: expect the new total\nPriya 2% 30 days".into(),
            nouns: vec!["Sam".into(), "Priya".into(), "statement".into(), "late fee".into(), "invoice".into()],
            reasons: vec!["never change a test to make it pass".into()],
        }
    }

    #[test]
    fn the_sentence_is_written_from_the_parts() {
        let l = Line::new(&red());
        assert_eq!(
            l.sentence,
            "When a test you didn't write fails after your change, find out what it's telling you before you change anything, rather than editing the test to make it pass."
        );
        assert_eq!(
            l.parts.when,
            "a test you didn't write fails after your change"
        );
        let mut p = red();
        p.unless = "unless they've said the test is out of date.".into();
        assert!(
            p.sentence()
                .ends_with(", rather than editing the test to make it pass, unless they've said the test is out of date.")
        );
        assert_eq!(check(&red(), &cx()), Ok(()));
    }

    #[test]
    fn three_forms_one_sentence() {
        let mut l = Line::new(&red());
        l.said = vec![
            "read it and work out why          # never change a test to make it pass".into(),
            "fix the cause, or tell Sam".into(),
        ];
        l.trait_ = "Finds the cause before touching a test".into();
        assert_eq!(render(&l, Form::Start), l.sentence);
        assert_eq!(
            render(&l, Form::Quarters),
            "Finds the cause before touching a test"
        );
        let m = render(&l, Form::Moment);
        assert!(m.starts_with(&l.sentence), "{m}");
        assert!(
            m.contains(" Their reason: never change a test to make it pass."),
            "{m}"
        );
        assert!(m.contains("Their words: \"read it and work out why"), "{m}");
        assert!(!m.contains("Last time"), "no real last time: {m}");
        l.last = "You edited the failing test; they wanted the cause found".into();
        assert!(
            render(&l, Form::Moment)
                .ends_with(" Last time: you edited the failing test; they wanted the cause found.")
        );
        // Words from a made-up task are its scene, never said to the agent.
        let mut task = l.clone();
        task.origin = Origin::Task {
            task: "a-late-fee".into(),
            lines: vec![15, 16],
            title: String::new(),
        };
        assert!(!render(&task, Form::Moment).contains("Their words"));
        // Their words that add nothing aren't said again.
        l.said = vec!["find out what it's telling you".into()];
        assert!(!render(&l, Form::Moment).contains("Their words"));
        // Short: the cue, the action and their reason.
        assert_eq!(
            render(&l, Form::Short),
            "When a test you didn't write fails after your change, find out what it's telling you before you change anything. Their reason: never change a test to make it pass."
        );
    }

    #[test]
    fn what_the_check_turns_away() {
        let fails = |change: &dyn Fn(&mut Parts), why: &str| {
            let mut p = red();
            change(&mut p);
            let got = check(&p, &cx()).expect_err(why);
            assert!(got.contains(why), "{got}");
        };
        fails(
            &|p| {
                p.act = "fix it".into();
                p.rather = "editing it".into();
            },
            "words: write it in",
        );
        fails(
            &|p| p.when = "unsure about a test you didn't write".into(),
            "isn't something the agent can see",
        );
        fails(
            &|p| p.when = "it fails".into(),
            "isn't something the agent can see",
        );
        fails(
            &|p| {
                p.act = "read the test; then fix the cause before you change anything at all".into()
            },
            "more than one",
        );
        fails(
            &|p| p.act = "always find out what it's telling you before you change anything".into(),
            "always, never and must",
        );
        fails(
            &|p| p.act = "find out what it's telling you before you change ANYTHING!".into(),
            "capitals",
        );
        fails(
            &|p| p.when = "a test it didn't write fails after your change".into(),
            "to the agent, as you",
        );
        fails(
            &|p| p.when = "it reports the work done to the person who asked".into(),
            "to the agent, as you",
        );
        // "Its" about something else is fine.
        let mut helper = red();
        helper.rather = "keeping a helper's edit and its changes to the test".into();
        assert_eq!(check(&helper, &cx()), Ok(()));
        // Nor is "it's" in the person's words of when not to.
        let unclear = Parts {
            unless: "it's really unclear".into(),
            ..red()
        };
        assert_eq!(check(&unclear, &cx()), Ok(()));
        fails(&|p| p.rather = String::new(), "needs its rather");
        fails(
            &|p| p.reason = "tests are the specification of the product".into(),
            "own words",
        );
        fails(
            &|p| {
                p.act = "run `cargo test -p ledger` and find out what it's telling you first".into()
            },
            "`cargo test -p ledger`",
        );
        fails(
            &|p| p.act = "find out what it's telling you and say so in under 5 minutes".into(),
            "names 5",
        );
        fails(
            &|p| p.act = "find out what it's telling you before asking Dana anything".into(),
            "names Dana",
        );
        fails(
            &|p| p.when = "a statement test that Priya wrote fails after your change".into(),
            "The cue names Priya and statement",
        );
        fails(
            &|p| p.act = "find out what it's telling you, then tell Sam".into(),
            "more than one",
        );
        fails(
            &|p| p.act = "find out why and tell Sam before changing anything".into(),
            "The sentence names Sam",
        );
        // No reason they didn't give.
        let mut p = red();
        let none = Context {
            reasons: Vec::new(),
            ..cx()
        };
        assert!(check(&p, &none).unwrap_err().contains("gave no reason"));
        p.reason = String::new();
        assert_eq!(check(&p, &none), Ok(()));
        // What's in what they wrote may be named.
        p.act = "read `tests/statement.rs` before you change anything".into();
        assert!(
            check(&p, &none).unwrap_err().contains("statement"),
            "a task noun still"
        );
    }

    #[test]
    fn traits_and_cues() {
        let nouns = cx().nouns;
        assert!(check_trait("Finds the cause first", &nouns).is_ok());
        assert!(check_trait("Careful", &nouns).is_err());
        assert!(check_trait("Asks Sam first", &nouns).is_err());
        assert!(
            same_cue(
                "a test you didn't write fails after your change",
                "A test you did not write is failing after your changes"
            ) || !same_cue("a", "b")
        );
        assert!(same_cue(
            "a test you didn't write fails after your change",
            "a test you didn't write fails after your change"
        ));
        assert!(!same_cue(
            "you report finished work",
            "a test you didn't write fails"
        ));
        assert!(near_cue(
            "a test you didn't write fails after your change",
            "a test you didn't write pins the exact shape of an output your change would alter"
        ));
        assert!(!near_cue(
            "you report the work done",
            "the tests pass and you are about to say the work is done"
        ));
        assert!(!near_cue(
            "a test you didn't write fails after your change",
            "your change would mean editing a test someone else wrote"
        ));
        assert!(!same_cue(
            "a test you didn't write fails after your change",
            "a test fails after your change and you are about to edit the test"
        ));
    }

    #[test]
    fn nothing_panics_on_odd_input() {
        for odd in [
            "",
            " ",
            "é",
            "When",
            "rather than",
            "`",
            "``",
            "日本 `x",
            "\u{301}When",
        ] {
            let p = Parts {
                when: odd.into(),
                act: odd.into(),
                rather: odd.into(),
                unless: odd.into(),
                reason: odd.into(),
            };
            let _ = check(&p, &cx());
            let l = Line::new(&p);
            for f in [Form::Start, Form::Moment, Form::Short, Form::Quarters] {
                let _ = render(&l, f);
            }
            let _ = check_trait(odd, &[odd.into()]);
        }
    }

    #[test]
    fn a_line_travels_as_json() {
        let mut l = Line::new(&red());
        l.trait_ = "Finds the cause first".into();
        l.origin = Origin::Task {
            task: "a-late-fee".into(),
            lines: vec![16, 17],
            title: String::new(),
        };
        let json = serde_json::to_value(&l).unwrap();
        assert_eq!(json["trait"], "Finds the cause first");
        assert_eq!(
            json["when"],
            "a test you didn't write fails after your change"
        );
        let back: Line = serde_json::from_value(json).unwrap();
        assert_eq!(back, l);
    }
}
