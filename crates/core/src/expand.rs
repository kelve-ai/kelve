//! From a person's answer to the rules kelve keeps (docs/persona.md): what
//! kelve's model is given to expand an answer (`material`), the shape its
//! answer must fit (`schema`), and the guard, in code, that every line it
//! writes passes before it's kept (`check`).
//!
//! The model may write and improve the wording; the thinking stays the
//! person's. So the guard refuses a command, crate, path or number in a
//! rule, its reason or its example that's in neither the answer nor the
//! work it was about (`specifics`); a reason the person didn't give; and a
//! trigger that doesn't parse, or doesn't match the work the answer came
//! from. What fails goes back to the model once with why; then the answer
//! is kept as a plain rule of the person's own words (`plain`), so nothing
//! they said is lost. No IO.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::fence::fence;
use crate::persona::{Check, Looks, Triggers, glob, words};
use crate::skills::WorkKind;

/// What an answer was about, as the model and the guard read it: the
/// answer as given, the question, what the agent decided and the paths it
/// didn't take, a few lines of the change, the repository and the files,
/// commands and tools of the work.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Work {
    /// The person's answer, as they gave it.
    pub said: String,
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub did: String,
    #[serde(default)]
    pub not_taken: Vec<String>,
    #[serde(default)]
    pub change: String,
    /// The repository's root, absolute; empty for none.
    #[serde(default)]
    pub root: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub commands: Vec<String>,
    #[serde(default)]
    pub tools: Vec<String>,
    /// The person's own rule, for one they wrote or changed: kept exactly
    /// as they wrote it; the model writes only how it's found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
}

impl Work {
    /// The kinds of file involved, by name: "Rust", "TypeScript".
    pub fn kinds(&self) -> Vec<&'static str> {
        let mut kinds: Vec<&'static str> = self
            .files
            .iter()
            .filter_map(|f| crate::skills::work::kind_of(f))
            .filter(|k| *k != WorkKind::Everywhere)
            .map(WorkKind::label)
            .collect();
        kinds.sort_unstable();
        kinds.dedup();
        kinds
    }

    /// The repository's name: its folder's.
    pub fn repository(&self) -> &str {
        self.root
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
    }

    /// Everything a specific may come from: the answer and the work.
    fn source(&self) -> String {
        let mut out = vec![
            self.said.as_str(),
            self.question.as_str(),
            self.did.as_str(),
            self.change.as_str(),
            self.root.as_str(),
        ];
        out.extend(self.not_taken.iter().map(String::as_str));
        out.extend(self.files.iter().map(String::as_str));
        out.extend(self.commands.iter().map(String::as_str));
        out.extend(self.tools.iter().map(String::as_str));
        if let Some(r) = &self.rule {
            out.push(r);
        }
        out.join("\n")
    }

    /// The work as the model reads it, before it's fenced.
    fn text(&self) -> String {
        let mut out = Vec::new();
        let mut put = |label: &str, text: &str| {
            let text = text.trim();
            if !text.is_empty() {
                out.push(format!("{label}: {text}"));
            }
        };
        put("The question", &self.question);
        put("What the agent decided", &self.did);
        put("Paths it didn't take", &self.not_taken.join("; "));
        put("The repository", self.repository());
        put("Kinds of file", &self.kinds().join(", "));
        put("Files", &self.files.join(", "));
        put("Commands it ran", &self.commands.join("\n"));
        put("Tools it used", &self.tools.join(", "));
        if !self.change.trim().is_empty() {
            out.push(format!(
                "A few lines of the change:\n{}",
                self.change.trim()
            ));
        }
        out.join("\n")
    }
}

/// A rule the persona already has, for the model to say an answer says
/// the same as it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Known {
    pub id: i64,
    pub rule: String,
    #[serde(default)]
    pub group: String,
}

/// One line of the model's answer: a new rule, or, with `same`, an
/// existing rule this answer says again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// The rule this answer says the same as, by its number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same: Option<i64>,
    #[serde(default)]
    pub rule: String,
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub example: String,
    /// When the agent is given it, as a plain sentence for the person.
    #[serde(default)]
    pub when: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub triggers: Triggers,
    #[serde(default)]
    pub situations: Vec<String>,
    /// A pattern that shows the rule is about to be broken, as the model
    /// proposes it: kept only when it's proven on the work (`check_of`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<CheckIn>,
}

/// A check as the model proposes it: the pattern, where it looks, and
/// what the person wanted instead, from their answer or the work, which it
/// mustn't fire on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckIn {
    #[serde(default)]
    pub pattern: String,
    #[serde(default)]
    pub looks: Looks,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub instead: String,
}

#[derive(Debug, Deserialize)]
struct Answer {
    #[serde(default)]
    lines: Vec<Line>,
}

/// The most lines one answer makes, and the most situations a line has.
pub const MOST_LINES: usize = 5;
const LEAST_SITUATIONS: usize = 3;
const MOST_SITUATIONS: usize = 5;
/// The most a rule may be, in characters: one sentence.
pub const MOST_RULE: usize = 400;
/// The most a group's name may be, in characters.
const MOST_GROUP: usize = 40;
/// The most rules the model is shown to say an answer is the same as.
pub const MOST_KNOWN: usize = 80;

/// The JSON Schema of `expand`'s answer.
pub fn schema() -> Value {
    let text = |what: &str| json!({ "type": "string", "description": what });
    json!({
        "type": "object",
        "properties": {
            "lines": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "same": { "type": "integer", "description": "The number of an existing rule this answer says the same as. Leave the rest empty then." },
                        "rule": text("One sentence in the person's voice: what to do, when, and the exception."),
                        "why": text("The reason, only if the person gave one; else empty."),
                        "example": text("What the agent did, and what the person wanted instead; else empty."),
                        "when": text("When their agent is given it, as a plain sentence starting \"When your agent\"."),
                        "group": text("The group it belongs under: an existing one, or a new one named as a way of thinking."),
                        "triggers": {
                            "type": "object",
                            "properties": {
                                "files": { "type": "array", "items": { "type": "string" } },
                                "tool": { "type": "string" },
                                "command": { "type": "string" },
                            },
                            "required": ["files"],
                        },
                        "situations": { "type": "array", "items": { "type": "string" } },
                        "check": {
                            "type": "object",
                            "description": "Only when the work plainly shows it: a pattern that shows the rule is about to be broken.",
                            "properties": {
                                "pattern": text("A regular expression, matched as written, on what an edit writes or on a command."),
                                "looks": { "type": "string", "enum": ["edit", "command"] },
                                "files": { "type": "array", "items": { "type": "string" } },
                                "instead": text("What the person wanted instead, copied from their answer or the work; else empty."),
                            },
                            "required": ["pattern", "looks", "files", "instead"],
                        },
                    },
                    "required": ["rule", "why", "example", "when", "group", "triggers", "situations"],
                },
            },
        },
        "required": ["lines"],
    })
}

/// What kelve's model is given: the answer, fenced; what it was about,
/// fenced; whether the rule is the person's own, to keep as written; the
/// groups the persona has; and its rules, to say an answer is the same as
/// one. Under `guard`, what the guard reads, never given to the model.
pub fn material(work: &Work, groups: &[String], known: &[Known]) -> Value {
    let rules: Vec<String> = known
        .iter()
        .take(MOST_KNOWN)
        .map(|k| format!("[{}] {} ({})", k.id, k.rule.trim(), k.group.trim()))
        .collect();
    let said = work.rule.as_deref().unwrap_or(&work.said);
    let text = work.text();
    json!({
        "said": fence("said", said),
        "work": (!text.is_empty()).then(|| fence("work", &text)),
        "theirs": work.rule.is_some(),
        "groups": fence("groups", &groups.join("\n")),
        "rules": fence("rules", &rules.join("\n")),
        "guard": {
            "work": work,
            "known": known.iter().take(MOST_KNOWN).map(|k| k.id).collect::<Vec<_>>(),
        },
    })
}

/// Whether the model's answer is in shape and passes the guard: the lines
/// to keep, or why not, in sentences the model can act on. Read against
/// the material it was given (`material`).
pub fn check(material: &Value, value: &Value) -> Result<Vec<Line>, String> {
    let work: Work = serde_json::from_value(material["guard"]["work"].clone()).unwrap_or_default();
    let known: Vec<i64> =
        serde_json::from_value(material["guard"]["known"].clone()).unwrap_or_default();
    let answer: Answer = serde_json::from_value(value.clone())
        .map_err(|_| "The answer must be an object with lines, in the shape given.".to_string())?;
    let lines = answer.lines;
    if lines.is_empty() {
        return Err("Give at least one line: what the person's answer says to do.".into());
    }
    if lines.len() > MOST_LINES {
        return Err(format!(
            "Give at most {MOST_LINES} lines: one for each separate thing the answer says."
        ));
    }
    let mut problems = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        let at = format!("Line {}", n + 1);
        if let Some(id) = line.same {
            if work.rule.is_some() {
                problems.push(format!("{at}: the person wrote this rule themselves, so it can't be the same as another. Write how it's found."));
            } else if !known.contains(&id) {
                problems.push(format!(
                    "{at}: there's no rule [{id}]. Name one of the rules given, or write a new line."
                ));
            }
            continue;
        }
        problems.extend(
            line_problems(&work, line)
                .into_iter()
                .map(|p| format!("{at}: {p}")),
        );
    }
    if problems.is_empty() {
        Ok(lines)
    } else {
        Err(format!(
            "{} Fix those and answer again, whole.",
            problems.join(" ")
        ))
    }
}

/// What's wrong with one new line.
fn line_problems(work: &Work, line: &Line) -> Vec<String> {
    let mut out = Vec::new();
    let source = work.source();
    let theirs = work.rule.is_some();
    if !theirs {
        let rule = line.rule.trim();
        if rule.is_empty() {
            out.push("the rule is empty. Write it as one sentence in the person's voice.".into());
        } else if rule.chars().count() > MOST_RULE || rule.contains('\n') {
            out.push(format!(
                "the rule must be one sentence, under {MOST_RULE} characters."
            ));
        }
        for (field, text) in [
            ("rule", &line.rule),
            ("reason", &line.why),
            ("example", &line.example),
        ] {
            for s in invented(text, &source) {
                out.push(format!(
                    "the {field} names `{s}`, which is in neither the answer nor its work. Leave it out: only what the person said or the work showed."
                ));
            }
        }
        if !line.why.trim().is_empty() && !reason_given(&line.why, &work.said) {
            out.push(
                "the reason isn't one the person gave. Leave why empty unless their answer says why."
                    .into(),
            );
        }
    }
    if line.when.trim().is_empty() || line.when.chars().count() > 200 {
        out.push("say when their agent is given it, in one plain sentence.".into());
    }
    let group = line.group.trim();
    if group.is_empty() || group.chars().count() > MOST_GROUP || group.contains('`') {
        out.push(format!(
            "give a group: an existing one, or a few plain words under {MOST_GROUP} characters."
        ));
    }
    let situations: Vec<&String> = line
        .situations
        .iter()
        .filter(|s| !s.trim().is_empty())
        .collect();
    if !(LEAST_SITUATIONS..=MOST_SITUATIONS).contains(&situations.len())
        || situations.iter().any(|s| s.chars().count() > 200)
    {
        out.push(format!(
            "give {LEAST_SITUATIONS} to {MOST_SITUATIONS} situations it would come up in, each a short plain sentence."
        ));
    }
    out.extend(trigger_problems(work, &line.triggers, &source));
    out
}

/// A pattern for a tool or a command, built as the stage builds it.
fn regex(pattern: &str) -> Option<regex::Regex> {
    regex::RegexBuilder::new(pattern)
        .case_insensitive(true)
        .size_limit(1 << 16)
        .build()
        .ok()
}

/// The tools an agent names, for a tool pattern when the work names none.
const TOOLS: [&str; 9] = [
    "Bash",
    "Edit",
    "Write",
    "MultiEdit",
    "Read",
    "NotebookEdit",
    "shell",
    "apply_patch",
    "exec_command",
];

/// What's wrong with a line's triggers: each must parse, and match the work
/// the answer came from.
fn trigger_problems(work: &Work, t: &Triggers, source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let paths = paths_in(work, source);
    for p in &t.files {
        let p = p.trim();
        if p.is_empty() || p.chars().count() > 200 || p.contains(char::is_whitespace) {
            out.push(format!(
                "the file pattern `{p}` doesn't parse. Use a pattern such as `*.rs` or `src/**`."
            ));
        } else if !paths.iter().any(|f| glob(p, f)) {
            out.push(format!(
                "the file pattern `{p}` matches none of the work's files. Use one that does, or none."
            ));
        }
    }
    if let Some(c) = t.command.as_deref().filter(|c| !c.trim().is_empty()) {
        match regex(c) {
            None => out.push(format!(
                "the command pattern `{c}` isn't a regular expression that parses."
            )),
            Some(r) => {
                if !commands_in(work, source).iter().any(|c| r.is_match(c)) {
                    out.push(format!(
                        "the command pattern `{c}` matches no command in the answer or its work. Use one that does, or none."
                    ));
                }
            }
        }
    }
    if let Some(tool) = t.tool.as_deref().filter(|c| !c.trim().is_empty()) {
        match regex(tool) {
            None => out.push(format!(
                "the tool pattern `{tool}` isn't a regular expression that parses."
            )),
            Some(r) => {
                let tools: Vec<&str> = if work.tools.is_empty() {
                    TOOLS.to_vec()
                } else {
                    work.tools.iter().map(String::as_str).collect()
                };
                if !tools.iter().any(|t| r.is_match(t)) {
                    out.push(format!(
                        "the tool pattern `{tool}` matches none of the tools the work used."
                    ));
                }
            }
        }
    }
    out
}

/// The files a file pattern may match: the work's own, the paths named in
/// the answer and its work, and, for a rule with no files, a file of each
/// kind it names ("Rust" gives `main.rs`).
fn paths_in(work: &Work, source: &str) -> Vec<String> {
    let mut out: Vec<String> = work.files.clone();
    out.extend(
        tokens(source)
            .into_iter()
            .filter(|t| t.contains('/') || is_file_name(t)),
    );
    if work.files.is_empty() {
        let lower = source.to_lowercase();
        for kind in WorkKind::ALL {
            if kind != WorkKind::Everywhere
                && lower
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| w == kind.label().to_lowercase())
            {
                out.extend(kind.extensions().iter().map(|e| format!("example.{e}")));
            }
        }
    }
    out
}

/// What a command pattern may match: the work's commands, each line of the
/// answer and its work and its code spans, and each from any word on.
fn commands_in(work: &Work, source: &str) -> Vec<String> {
    let mut out: Vec<String> = work.commands.clone();
    let mut lines: Vec<String> = source.lines().map(str::to_string).collect();
    lines.extend(spans(source));
    for line in lines {
        let line: String = line.chars().take(400).collect();
        for (i, _) in line.char_indices().filter(|(i, c)| {
            !c.is_whitespace()
                && (*i == 0
                    || line[..*i].ends_with(char::is_whitespace)
                    || line[..*i].ends_with('`'))
        }) {
            out.push(line[i..].trim_end_matches('`').to_string());
        }
    }
    out
}

/// The text inside code spans.
fn spans(text: &str) -> Vec<String> {
    text.split('`')
        .enumerate()
        .filter(|(i, _)| i % 2 == 1)
        .map(|(_, s)| s.to_string())
        .filter(|s| !s.trim().is_empty())
        .collect()
}

/// A text's words, split on whitespace, without the punctuation around them.
fn tokens(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || c == '`')
        .map(|t| {
            t.trim_matches(|c: char| {
                matches!(
                    c,
                    ',' | ';' | ':' | '(' | ')' | '"' | '\'' | '[' | ']' | '{' | '}' | '!' | '?'
                ) || c == '.'
            })
        })
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether a word is a file's name: letters before and after a dot.
fn is_file_name(t: &str) -> bool {
    t.rsplit_once('.').is_some_and(|(a, b)| {
        !a.is_empty()
            && !b.is_empty()
            && b.len() <= 8
            && b.chars().all(|c| c.is_ascii_alphanumeric())
            && b.chars().any(|c| c.is_ascii_alphabetic())
    })
}

/// The specifics a text names: what's in its code spans, numbers, paths,
/// file names, flags, and names written as code (`snake_case`, `a::b`,
/// `camelCase`).
pub fn specifics(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in spans(text) {
        out.extend(
            tokens(&s)
                .into_iter()
                .filter(|t| t.chars().count() >= 2 || t.chars().all(|c| c.is_ascii_digit())),
        );
    }
    let outside: String = text
        .split('`')
        .enumerate()
        .filter(|(i, _)| i % 2 == 0)
        .map(|(_, s)| s)
        .collect::<Vec<_>>()
        .join(" ");
    for t in tokens(&outside) {
        let camel = t.char_indices().skip(1).any(|(i, c)| {
            c.is_uppercase() && t[..i].chars().last().is_some_and(char::is_lowercase)
        });
        if t.chars().any(|c| c.is_ascii_digit())
            || t.contains('/')
            || t.contains('_')
            || t.contains("::")
            || t.starts_with("--")
            || t.contains('@')
            || is_file_name(&t)
            || camel
        {
            out.push(t);
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The specifics a text names that aren't in the source: a number must be
/// there whole; anything else, as written, whatever its case.
fn invented(text: &str, source: &str) -> Vec<String> {
    let lower = source.to_lowercase();
    let whole: Vec<&str> = lower
        .split(|c: char| !(c.is_alphanumeric() || c == '.'))
        .map(|t| t.trim_matches('.'))
        .collect();
    specifics(text)
        .into_iter()
        .filter(|s| {
            let s = s.to_lowercase();
            if s.chars().all(|c| c.is_ascii_digit() || c == '.') {
                !whole.contains(&s.trim_matches('.'))
            } else {
                !lower.contains(&s)
            }
        })
        .collect()
}

/// Whether a reason rests on the person's words: most of its words are in
/// their answer.
fn reason_given(why: &str, said: &str) -> bool {
    let why = words(why);
    let said = words(said);
    let shared = why.iter().filter(|w| said.contains(w)).count();
    !why.is_empty() && shared * 2 >= why.len()
}

/// The check a line proposes, kept only when it's safe and proven on the
/// work the answer was about (`Check::prove`): it fires on what the agent
/// did there, the lines its change wrote for an edit, or the commands it
/// ran, with what the decision names in code; and not on what the person
/// wanted instead, where the line says and their answer or the work bears
/// it out. An edit's files must match the work's files, where it has any.
/// None otherwise, and the rule is kept with no check.
pub fn check_of(work: &Work, c: &CheckIn) -> Option<Check> {
    if c.pattern.trim().is_empty() {
        return None;
    }
    let files: Vec<String> = c
        .files
        .iter()
        .map(|f| f.trim().to_string())
        .filter(|f| !f.is_empty())
        .collect();
    if c.looks == Looks::Edit
        && !work.files.is_empty()
        && !files.is_empty()
        && !files.iter().any(|p| work.files.iter().any(|f| glob(p, f)))
    {
        return None;
    }
    let mut did: Vec<String> = match c.looks {
        Looks::Edit => written(&work.change),
        Looks::Command => work.commands.clone(),
    };
    did.extend(spans(&work.did));
    let one = |t: &str| {
        t.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let instead = c.instead.trim();
    let known = !instead.is_empty() && one(&work.source()).contains(&one(instead));
    let instead: Vec<String> = if known {
        vec![instead.to_string()]
    } else {
        Vec::new()
    };
    Check {
        pattern: c.pattern.clone(),
        looks: c.looks,
        files,
    }
    .prove(&did, &instead)
}

/// The lines a change wrote: those it adds, where it's a diff; else every
/// line of it.
fn written(change: &str) -> Vec<String> {
    let diff = change
        .lines()
        .any(|l| l.starts_with('+') || l.starts_with('-'));
    change
        .lines()
        .filter(|l| !diff || (l.starts_with('+') && !l.starts_with("+++")))
        .map(|l| if diff { &l[1..] } else { l }.to_string())
        .filter(|l| !l.trim().is_empty())
        .collect()
}

/// The person's words as a plain rule, when what kelve's model wrote didn't
/// pass: on one line, cut at a sentence's end, or a word's, to fit.
pub fn plain(said: &str) -> String {
    let one = said.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= MOST_RULE {
        return one;
    }
    let cut: String = one.chars().take(MOST_RULE).collect();
    match cut.rfind(['.', '!', '?']) {
        Some(i) if i > MOST_RULE / 3 => cut[..=i].to_string(),
        _ => match cut.rfind(' ') {
            Some(i) => cut[..i].to_string(),
            None => cut,
        },
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn work() -> Work {
        Work {
            said: "No, always cargo add, never edit Cargo.toml by hand. The lockfile drifted last time."
                .into(),
            question: "How should a dependency be added?".into(),
            did: "Added walkdir by editing Cargo.toml".into(),
            not_taken: vec!["Running cargo add walkdir".into()],
            change: "+walkdir = \"2\"".into(),
            root: "/w/ledger".into(),
            files: vec!["crates/engine/Cargo.toml".into()],
            ..Work::default()
        }
    }

    fn good() -> Value {
        json!({ "lines": [{
            "rule": "Add a Rust dependency with `cargo add`, never by editing Cargo.toml by hand.",
            "why": "The lockfile drifted last time.",
            "example": "You added `walkdir = \"2\"` to Cargo.toml by hand; they wanted `cargo add walkdir`.",
            "when": "When your agent adds or updates a Rust dependency.",
            "group": "Adding things",
            "triggers": { "files": ["Cargo.toml"], "command": "^cargo\\s+add\\b" },
            "situations": ["Adding a dependency to a crate", "Updating a crate's version", "Starting a new crate"],
        }]})
    }

    fn m(w: &Work) -> Value {
        material(
            w,
            &["Adding things".into()],
            &[Known {
                id: 7,
                rule: "Ask first.".into(),
                group: "When to ask".into(),
            }],
        )
    }

    #[test]
    fn a_line_from_the_answer_and_its_work_passes() {
        let lines = check(&m(&work()), &good()).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].group, "Adding things");
    }

    #[test]
    fn specifics_are_code_numbers_paths_and_names_written_as_code() {
        assert_eq!(
            specifics(
                "Use `cargo add`, keep money in pence as i64, see src/lib.rs and Cargo.toml, pass --locked, call fooBar or snake_case. Plain words aren't."
            ),
            [
                "--locked",
                "Cargo.toml",
                "add",
                "cargo",
                "fooBar",
                "i64",
                "snake_case",
                "src/lib.rs"
            ]
        );
    }

    #[test]
    fn the_guard_refuses_each_kind_of_invented_specific() {
        let cases = [
            (
                "rule",
                "Run `cargo update` after adding a dependency.",
                "`update`",
            ),
            (
                "rule",
                "Pin every dependency with `cargo add`, using thiserror_impl too.",
                "`thiserror_impl`",
            ),
            (
                "example",
                "You edited crates/server/Cargo.toml by hand.",
                "`crates/server/Cargo.toml`",
            ),
            (
                "rule",
                "Never add more than 3 dependencies with `cargo add`.",
                "`3`",
            ),
            ("rule", "Use `cargo add --locked`.", "`--locked`"),
        ];
        for (field, text, named) in cases {
            let mut v = good();
            v["lines"][0][field] = json!(text);
            let why = check(&m(&work()), &v).unwrap_err();
            assert!(why.contains(named), "{field}: {why}");
            assert!(why.contains("neither the answer nor its work"), "{why}");
        }
        // A reason the person didn't give.
        let mut v = good();
        v["lines"][0]["why"] = json!("Reproducible builds need exact versions.");
        assert!(
            check(&m(&work()), &v)
                .unwrap_err()
                .contains("reason isn't one the person gave")
        );
    }

    #[test]
    fn triggers_must_parse_and_match_the_work() {
        let refused = [
            (
                json!({ "files": ["*.py"] }),
                "matches none of the work's files",
            ),
            (json!({ "files": ["bad pattern"] }), "doesn't parse"),
            (
                json!({ "files": [], "command": "^npm install" }),
                "matches no command",
            ),
            (
                json!({ "files": [], "command": "(cargo" }),
                "isn't a regular expression",
            ),
            (
                json!({ "files": [], "tool": "Browser" }),
                "matches none of the tools",
            ),
        ];
        for (triggers, said) in refused {
            let mut v = good();
            v["lines"][0]["triggers"] = triggers.clone();
            let why = check(&m(&work()), &v).unwrap_err();
            assert!(why.contains(said), "{triggers}: {why}");
        }
        let mut v = good();
        v["lines"][0]["triggers"] =
            json!({ "files": ["crates/**/Cargo.toml"], "tool": "Bash", "command": "cargo add" });
        assert!(check(&m(&work()), &v).is_ok());
    }

    #[test]
    fn same_must_name_a_rule_given() {
        let v = json!({ "lines": [{ "same": 7, "rule": "", "why": "", "example": "", "when": "", "group": "", "triggers": { "files": [] }, "situations": [] }] });
        assert_eq!(check(&m(&work()), &v).unwrap()[0].same, Some(7));
        let v = json!({ "lines": [{ "same": 8 }] });
        assert!(check(&m(&work()), &v).unwrap_err().contains("no rule [8]"));
    }

    #[test]
    fn the_persons_own_rule_needs_only_how_its_found() {
        let w = Work {
            said: "Don't mock what the browser already has. Use the real URLSearchParams.".into(),
            rule: Some(
                "Don't mock what the browser already has. Use the real URLSearchParams.".into(),
            ),
            ..Work::default()
        };
        let v = json!({ "lines": [{
            "rule": "Something the model would rather say with `jest.mock`.",
            "why": "", "example": "",
            "when": "When your agent writes a test in TypeScript.",
            "group": "Checking the work",
            "triggers": { "files": ["*.ts"] },
            "situations": ["Writing a test", "Mocking a browser API", "Testing a page"],
        }]});
        // The rule is theirs: what the model wrote of it is never kept, so
        // it's never checked; a file kind it names isn't one it can use.
        let why = check(&material(&w, &[], &[]), &v).unwrap_err();
        assert!(why.contains("`*.ts`"), "{why}");
        let mut ok = v.clone();
        ok["lines"][0]["triggers"] = json!({ "files": [] });
        assert!(check(&material(&w, &[], &[]), &ok).is_ok());
        let typed = Work {
            said: "In TypeScript, use the real URLSearchParams.".into(),
            rule: Some("In TypeScript, use the real URLSearchParams.".into()),
            ..Work::default()
        };
        assert!(check(&material(&typed, &[], &[]), &v).is_ok());
    }

    #[test]
    fn the_material_fences_the_answer_and_keeps_the_guard_apart() {
        let v = m(&work());
        assert!(v["said"].as_str().unwrap().starts_with("<said>\n"));
        let w = v["work"].as_str().unwrap();
        assert!(w.contains("The repository: ledger"), "{w}");
        assert!(
            w.contains("Kinds of file: Config") || w.contains("Kinds of file: Rust"),
            "{w}"
        );
        assert!(
            v["rules"]
                .as_str()
                .unwrap()
                .contains("[7] Ask first. (When to ask)")
        );
        assert_eq!(v["guard"]["known"], json!([7]));
    }

    #[test]
    fn a_check_is_kept_only_when_it_fires_on_the_work_and_not_on_the_correction() {
        let w = Work {
            said: "Don't unwrap in the library; use `?` like `let n = s.parse()?;`.".into(),
            did: "Parsed the amount with `s.parse().unwrap()`".into(),
            change: "-let n = 0;\n+let n = s.parse().unwrap();".into(),
            files: vec!["src/lib.rs".into()],
            ..Work::default()
        };
        let c = CheckIn {
            pattern: r"\.unwrap\(\)".into(),
            looks: Looks::Edit,
            files: vec!["src/**/*.rs".into()],
            instead: "let n = s.parse()?;".into(),
        };
        let kept = check_of(&w, &c).unwrap();
        assert_eq!(kept.pattern, r"\.unwrap\(\)");
        // One that fires on what they wanted instead: dropped.
        let loose = CheckIn {
            pattern: r"s\.parse\(\)".into(),
            ..c.clone()
        };
        assert_eq!(check_of(&w, &loose), None);
        // One that doesn't fire on the work: dropped.
        let other = CheckIn {
            pattern: r"\bexpect\(".into(),
            ..c.clone()
        };
        assert_eq!(check_of(&w, &other), None);
        // An "instead" in neither the answer nor the work isn't known, so
        // it's not what the check is held to.
        let invented = CheckIn {
            instead: "s.parse().unwrap_or_default()".into(),
            ..loose.clone()
        };
        assert!(check_of(&w, &invented).is_some());
        // Files that aren't the work's, or a pattern that doesn't compile
        // or is too large: dropped, and the rule is kept without one.
        for bad in [
            CheckIn {
                files: vec!["web/**/*.ts".into()],
                ..c.clone()
            },
            CheckIn {
                pattern: "(unwrap".into(),
                ..c.clone()
            },
            CheckIn {
                pattern: r"\w{900}\w{900}".into(),
                ..c.clone()
            },
        ] {
            assert_eq!(check_of(&w, &bad), None, "{}", bad.pattern);
        }
        // A command: proven on the commands it ran.
        let ran = Work {
            said: "We use bun here, not npm: `bun add left-pad`.".into(),
            commands: vec!["npm install left-pad".into()],
            ..Work::default()
        };
        let npm = CheckIn {
            pattern: r"^\s*npm\s+(i|install|add)\b".into(),
            looks: Looks::Command,
            files: Vec::new(),
            instead: "bun add left-pad".into(),
        };
        assert!(check_of(&ran, &npm).is_some());
        // A rule of the person's own, with no work to prove it on: none.
        let theirs = Work {
            said: "Never npm.".into(),
            rule: Some("Never npm.".into()),
            ..Work::default()
        };
        assert_eq!(check_of(&theirs, &npm), None);
        // The line's shape takes a check, and leaves it out.
        let mut v = good();
        v["lines"][0]["check"] =
            json!({ "pattern": "x", "looks": "command", "files": [], "instead": "" });
        let lines = check(&m(&work()), &v).unwrap();
        assert_eq!(lines[0].check.as_ref().unwrap().looks, Looks::Command);
        assert!(check(&m(&work()), &good()).unwrap()[0].check.is_none());
    }

    #[test]
    fn plain_keeps_only_their_words() {
        assert_eq!(plain("  one   change\n a commit "), "one change a commit");
        let long = format!("{}. {}", "word ".repeat(60).trim(), "more ".repeat(60));
        let p = plain(&long);
        assert!(p.ends_with('.') && p.chars().count() <= MOST_RULE, "{p}");
        assert!(long.starts_with(&p));
    }
}
