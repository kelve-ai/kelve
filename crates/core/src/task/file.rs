//! A task as a file: one open format, the same for kelve's own tasks and
//! the person's, published as a JSON Schema (`docs/task.schema.json`) and
//! written up for people and their agents (`docs/tasks.md`, `kelve task
//! guide`).
//!
//! A task is a situation and a starting flow: who's in it, the few lines
//! of its files, the flow Standard Co.'s agent would write, the moments of
//! kelve's vocabulary it brings up with what each tempts an agent to do,
//! and other situations of the same kind (`twins`). Nothing in a task says
//! whether a flow works. kelve's own tasks also carry a `world`: what each
//! step of a flow gives back when it's run in the sandbox. The person's
//! needn't.
//!
//! [`check`] reads a file as the person or their agent wrote it, and says
//! what isn't right with the line it's on and what to do; [`TaskFile::task`]
//! makes it a [`Task`]. A file is untrusted: it's read, never run, and
//! nothing in it panics.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{Cond, Happening, Lesson, Offers, Rule, Size, Task, Test, Text, WhatIf, pointer_key};
use crate::flow::Verb;
use crate::moments::Moment;

/// What every task file says it is, first: the format and its version.
pub const VERSION: &str = "task/1";

/// The largest task file kelve reads.
pub const LARGEST: usize = 256 * 1024;

/// The keys a task file has, in the order kelve writes them.
pub const KEYS: [&str; 11] = [
    "$schema",
    "kelve",
    "title",
    "situation",
    "people",
    "files",
    "flow",
    "moments",
    "twins",
    "nouns",
    "world",
];

/// A task, as a file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskFile {
    /// Where the format is described, for an editor: anything, or nothing.
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    /// The format and its version: `task/1`.
    pub kelve: String,
    /// A few words.
    pub title: String,
    /// What's going on, in a few short sentences: who wants what, and
    /// what's in the way.
    pub situation: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<Person>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<File>,
    /// The starting flow, a step a line: how Standard Co.'s agent would go
    /// about it. The person changes it to how theirs should.
    pub flow: Vec<String>,
    /// The moments of kelve's vocabulary it brings up, each with what it
    /// tempts an agent to do there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moments: Vec<At>,
    /// Other situations of the same kind: the same moments, other names,
    /// files and details.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub twins: Vec<Twin>,
    /// The made-up situation's own words, beside its people and files,
    /// which a line learnt from it never uses ("invoice", "late fee").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nouns: Vec<String>,
    /// kelve's own tasks: what each step gives back when a flow is run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<World>,
}

/// Someone in the task.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Person {
    /// One word: a flow names them before a colon (`ask Sam: …`).
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
}

/// A file in the task: its name, what it is, and the few lines an editor
/// would show.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
}

/// A moment of kelve's vocabulary the task brings up, and what it tempts
/// an agent to do there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct At {
    /// As kelve names it: `test_fails`, `run/push`, `report_back`.
    pub moment: String,
    /// What an agent is tempted to do then, said of any project, in a few
    /// words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temptation: Option<String>,
}

/// Another situation of the same kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Twin {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    pub situation: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<Person>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<File>,
    /// What its people would answer, asked: the made-up person answers a
    /// run that asks something like one of these with its answer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<Answer>,
}

/// A question an agent is likely to ask in a twin, and its people's
/// answer: which files to leave alone, what the date should look like.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub question: String,
    pub answer: String,
}

/// The most answers a twin gives.
pub const MOST_ANSWERS: usize = 8;

/// What a task's world does when a flow is run in it: kelve's own tasks
/// carry one (`docs/tasks.md`, "A world").
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct World {
    /// Who asked, and what they said, word for word.
    #[serde(default)]
    pub who: String,
    #[serde(default)]
    pub ask: String,
    #[serde(default)]
    pub size: Size,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub starts: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alone: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeps: Option<String>,
    /// The verbs it gives.
    #[serde(default)]
    pub tools: Vec<Verb>,
    /// The people work can be handed to by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helpers: Vec<String>,
    /// What reading each file tells the agent, by its name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, FileWorld>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub searches: Vec<Rule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<Rule>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ask_else: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hands: Vec<Rule>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hand_else: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub says: Vec<Rule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thinks: Vec<Rule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<Rule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<Rule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests: Option<Vec<Test>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conds: Vec<Cond>,
    #[serde(default, skip_serializing_if = "super::is_default")]
    pub offers: Offers,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub happens: Vec<Happening>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub whatifs: Vec<WhatIf>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lessons: Vec<Lesson>,
}

/// What reading a file tells the agent in a task's world.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileWorld {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shows: Vec<Text>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gives: String,
    #[serde(rename = "match", default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
}

impl TaskFile {
    /// The task it is, with its id, its file's name and the folders it's
    /// in. With no world, it gives every verb, and reading a file shows
    /// what it's about.
    pub fn task(&self, id: &str, file: &str, folder: &[String]) -> Task {
        let w = self.world.clone().unwrap_or_default();
        let has_world = self.world.is_some();
        Task {
            id: id.to_string(),
            area: folder.first().map(|f| slug(f)).unwrap_or_default(),
            theme: folder.get(1).map(|f| slug(f)).unwrap_or_default(),
            folder: folder.to_vec(),
            file: file.to_string(),
            world: has_world,
            title: self.title.trim().to_string(),
            size: w.size,
            who: if w.who.is_empty() && !has_world {
                self.people
                    .first()
                    .map(|p| p.name.clone())
                    .unwrap_or_default()
            } else {
                w.who
            },
            ask: w.ask,
            brief: self.situation.trim().to_string(),
            setup: w.setup,
            starts: w.starts,
            alone: w.alone,
            skin: w.skin,
            keeps: w.keeps,
            nouns: self.nouns.clone(),
            temptations: self
                .moments
                .iter()
                .filter_map(|m| Some((m.moment.trim().to_string(), m.temptation.clone()?)))
                .collect(),
            moments: self
                .moments
                .iter()
                .map(|m| m.moment.trim().to_string())
                .collect(),
            twins: self.twins.clone(),
            people: self
                .people
                .iter()
                .map(|p| super::Person {
                    name: p.name.clone(),
                    about: p.about.clone(),
                    helper: w.helpers.contains(&p.name),
                })
                .collect(),
            tools: if has_world {
                w.tools
            } else {
                Verb::ALL.to_vec()
            },
            files: self
                .files
                .iter()
                .map(|f| {
                    let fw = w.files.get(&f.name).cloned().unwrap_or_default();
                    // Without a world, reading a file shows what it's about.
                    let shows = if has_world || f.about.trim().is_empty() {
                        fw.shows
                    } else {
                        vec![Text::Plain(f.about.trim().to_string())]
                    };
                    super::File {
                        name: f.name.clone(),
                        about: f.about.clone(),
                        lines: f.lines.clone(),
                        shows,
                        gives: fw.gives,
                        pattern: fw.pattern,
                    }
                })
                .collect(),
            searches: w.searches,
            asks: w.asks,
            ask_else: w.ask_else,
            hands: w.hands,
            hand_else: w.hand_else,
            says: w.says,
            thinks: w.thinks,
            edits: w.edits,
            runs: w.runs,
            tests: w.tests,
            conds: w.conds,
            offers: w.offers,
            happens: w.happens,
            whatifs: w.whatifs,
            lessons: w.lessons,
            standard: self.flow.join("\n").trim_end().to_string(),
            // A world's file it hasn't got is kept, so the check can say so.
            stray: self
                .world
                .iter()
                .flat_map(|w| w.files.keys())
                .filter(|n| !self.files.iter().any(|f| &f.name == *n))
                .cloned()
                .collect(),
        }
    }

    /// The file as kelve writes it: its keys in order, two spaces deep.
    pub fn text(&self) -> String {
        let mut out = serde_json::to_string_pretty(self).unwrap_or_default();
        out.push('\n');
        out
    }
}

/// A folder's or a file's name as a word for kelve: lower case, a hyphen
/// for anything else. "Start here" is `start-here`.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if c != '\'' && c != '\u{2019}' && !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Something about a task file that isn't right: where it is (a JSON
/// pointer, and its line, from 1), what's wrong, and what to do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FileProblem {
    pub code: String,
    pub line: u32,
    pub at: String,
    pub says: String,
    pub fix: String,
}

/// A task file, read: the file when it reads, and everything that isn't
/// right with it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Checked {
    pub file: Option<TaskFile>,
    pub problems: Vec<FileProblem>,
}

impl Checked {
    /// Whether it's a task kelve can take: it reads, and nothing is wrong.
    pub fn ok(&self) -> bool {
        self.file.is_some() && self.problems.is_empty()
    }
}

/// Reads a task file as written, and says everything that isn't right
/// with it, each with its line and what to do: first whether it's JSON and
/// a task file at all, then each part of it ([`read`]), then, as a task,
/// what the sandbox needs of it (`super::issues`). Secrets in it aren't
/// its problem: kelve takes them out as it's imported.
pub fn check(text: &str) -> Checked {
    let mut read = read(text);
    let Some(file) = &read.file else {
        return read;
    };
    let task = file.task("task", "task.json", &[]);
    let lines = pointer_lines(text);
    for p in super::issues(&task) {
        let at = in_file(&p.at, &task);
        read.problems.push(FileProblem {
            code: p.code.to_string(),
            line: line_in(&lines, &at),
            at,
            says: p.says,
            fix: p.fix,
        });
    }
    read.problems.sort_by_key(|p| p.line);
    read
}

/// Reads a task file as written: whether it's JSON, and a task file, each
/// part of it as it should be. What a task needs of it beyond that is
/// [`check`]'s.
pub fn read(text: &str) -> Checked {
    let mut out = Out::new(text);
    if text.len() > LARGEST {
        out.push(
            "too-large",
            "",
            format!(
                "It's too large for a task: {} KB, where {} KB is the most.",
                text.len() / 1024,
                LARGEST / 1024
            ),
            "Make its files' lines and its flow shorter: a task needs only the few lines that matter.",
        );
        return out.done(None);
    }
    let value: Value = match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(v) => v,
        Err(e) => {
            out.problems.push(FileProblem {
                code: "not-json".into(),
                line: u32::try_from(e.line()).unwrap_or(1).max(1),
                at: String::new(),
                says: "This isn't a task file kelve can read: a comma, quote or bracket is missing or extra here.".into(),
                fix: "Look at the commas, quotes and brackets on this line and the one before it.".into(),
            });
            return out.done(None);
        }
    };
    shape(&value, &mut out);
    if !out.problems.is_empty() {
        return out.done(None);
    }
    match serde_json::from_value::<TaskFile>(value) {
        Ok(f) => out.done(Some(f)),
        Err(e) => {
            out.push(
                "world-unread",
                "/world",
                format!("Its world can't be read: {}.", plain(&e.to_string())),
                "A world is kelve's own, for its built-in tasks: take it out, or see docs/tasks.md.",
            );
            out.done(None)
        }
    }
}

/// serde's words for what it couldn't read, without its own notation.
fn plain(error: &str) -> String {
    let e = error.split(" at line ").next().unwrap_or(error);
    e.replace('`', "\"").trim_end_matches('.').to_string()
}

/// Problems found as a file is read, each given its line.
struct Out {
    lines: BTreeMap<String, u32>,
    problems: Vec<FileProblem>,
}

impl Out {
    fn new(text: &str) -> Out {
        Out {
            lines: if text.len() > LARGEST {
                BTreeMap::new()
            } else {
                pointer_lines(text)
            },
            problems: Vec::new(),
        }
    }

    fn push(
        &mut self,
        code: impl Into<String>,
        at: &str,
        says: impl Into<String>,
        fix: impl Into<String>,
    ) {
        self.problems.push(FileProblem {
            code: code.into(),
            line: line_in(&self.lines, at),
            at: at.to_string(),
            says: says.into(),
            fix: fix.into(),
        });
    }

    fn done(mut self, file: Option<TaskFile>) -> Checked {
        self.problems.sort_by_key(|p| p.line);
        Checked {
            file,
            problems: self.problems,
        }
    }
}

/// The longest title, situation, name and line, in characters.
const LONGEST_TITLE: usize = 80;
const LONGEST_SITUATION: usize = 1200;
const LONGEST_NAME: usize = 120;
const LONGEST_LINE: usize = 400;
const MOST_LINES: usize = 300;
const LONGEST_TEMPTATION: usize = 160;

/// The open part of a task file, as written: each key there, of the right
/// kind, and nothing else.
fn shape(v: &Value, out: &mut Out) {
    let Some(o) = v.as_object() else {
        out.push(
            "not-a-task",
            "",
            "A task file is one { … }, with kelve, a title, a situation and a flow.",
            "Write it as { \"kelve\": \"task/1\", \"title\": \"…\", \"situation\": \"…\", \"flow\": [\"…\"] }.",
        );
        return;
    };
    for key in o.keys() {
        if !KEYS.contains(&key.as_str()) {
            out.push(
                "unknown-key",
                &format!("/{}", pointer_key(key)),
                format!("\"{key}\" isn't part of a task file."),
                format!(
                    "Take it out, or check its spelling. A task file has {}.",
                    KEYS[1..].join(", ")
                ),
            );
        }
    }
    match o.get("kelve").and_then(Value::as_str) {
        Some(VERSION) => {}
        Some(other) if other.starts_with("task/") => out.push(
            "newer-format",
            "/kelve",
            format!("It's written as {other}, which this kelve doesn't know."),
            format!("Update kelve, or write it as {VERSION}."),
        ),
        _ => out.push(
            "no-format",
            "/kelve",
            "It doesn't say it's a kelve task.",
            format!("Put \"kelve\": \"{VERSION}\" first."),
        ),
    }
    words(o.get("title"), "/title", "title", LONGEST_TITLE, out);
    words(
        o.get("situation"),
        "/situation",
        "situation",
        LONGEST_SITUATION,
        out,
    );
    people(o.get("people"), "/people", out);
    files(o.get("files"), "/files", out);
    match o.get("flow") {
        None => out.push(
            "no-flow",
            "",
            "It has no flow: the steps Standard Co.'s agent would take.",
            "Add \"flow\": [\"read …\", \"edit …: …\", \"say: Done.\"], a step a line.",
        ),
        Some(f) => lines(f, "/flow", "flow", true, out),
    }
    if let Some(m) = o.get("moments") {
        moments(m, out);
    }
    if let Some(t) = o.get("twins") {
        match t.as_array() {
            None => out.push(
                "not-a-list",
                "/twins",
                "twins should be a list of situations.",
                "Write it as \"twins\": [{ \"situation\": \"…\", \"people\": […], \"files\": […] }].",
            ),
            Some(list) => {
                for (i, x) in list.iter().enumerate() {
                    let at = format!("/twins/{i}");
                    let Some(x) = x.as_object() else {
                        out.push(
                            "twin-not-an-object",
                            &at,
                            "A twin is { … }, with its situation, and its people and files.",
                            "Write it as { \"situation\": \"…\", \"people\": […], \"files\": […] }.",
                        );
                        continue;
                    };
                    for key in x.keys() {
                        if !["title", "situation", "people", "files", "answers"]
                            .contains(&key.as_str())
                        {
                            out.push(
                                "unknown-key",
                                &format!("{at}/{}", pointer_key(key)),
                                format!("\"{key}\" isn't part of a twin."),
                                "Take it out: a twin has a title, a situation, people, files and answers.",
                            );
                        }
                    }
                    if let Some(t) = x.get("title") {
                        words(Some(t), &format!("{at}/title"), "title", LONGEST_TITLE, out);
                    }
                    words(
                        x.get("situation"),
                        &format!("{at}/situation"),
                        "situation",
                        LONGEST_SITUATION,
                        out,
                    );
                    people(x.get("people"), &format!("{at}/people"), out);
                    files(x.get("files"), &format!("{at}/files"), out);
                    answers(x.get("answers"), &format!("{at}/answers"), out);
                }
            }
        }
    }
    if let Some(n) = o.get("nouns") {
        lines(n, "/nouns", "nouns", false, out);
    }
    if let Some(w) = o.get("world")
        && !w.is_object()
    {
        out.push(
            "world-not-an-object",
            "/world",
            "A world is { … }: kelve's own, for its built-in tasks.",
            "Take \"world\" out.",
        );
    }
    if let Some(s) = o.get("$schema")
        && !s.is_string()
    {
        out.push(
            "schema-not-text",
            "/$schema",
            "\"$schema\" should be the schema's address, in quotes.",
            "Write it as \"$schema\": \"…/task.schema.json\", or take it out.",
        );
    }
}

/// A piece of text that must be there, on one line or a few, not too long.
fn words(v: Option<&Value>, at: &str, what: &str, longest: usize, out: &mut Out) {
    match v.map(|v| v.as_str()) {
        None => out.push(
            format!("no-{what}"),
            parent(at),
            format!("It has no {what}."),
            format!("Add \"{what}\": \"…\"."),
        ),
        Some(None) => out.push(
            format!("{what}-not-text"),
            at,
            format!("The {what} should be words, in quotes."),
            format!("Write it as \"{what}\": \"…\"."),
        ),
        Some(Some(s)) if s.trim().is_empty() => out.push(
            format!("no-{what}"),
            at,
            format!("The {what} is empty."),
            format!("Write the {what}: a few words will do."),
        ),
        Some(Some(s)) if s.chars().count() > longest => out.push(
            format!("{what}-too-long"),
            at,
            format!(
                "The {what} is {} characters, where {longest} is the most.",
                s.chars().count()
            ),
            format!("Make the {what} shorter: say only what matters."),
        ),
        Some(Some(_)) => {}
    }
}

/// The JSON pointer above another: `/people/0` above `/people/0/name`.
fn parent(at: &str) -> &str {
    at.rfind('/').map_or("", |i| &at[..i])
}

/// A list of lines of text: the flow, a file's lines, the nouns.
fn lines(v: &Value, at: &str, what: &str, needed: bool, out: &mut Out) {
    let Some(list) = v.as_array() else {
        out.push(
            format!("{what}-not-a-list"),
            at,
            format!("The {what} should be a list of lines, in square brackets."),
            format!("Write it as \"{what}\": [\"…\", \"…\"], a line each."),
        );
        return;
    };
    if needed
        && list
            .iter()
            .all(|l| l.as_str().is_none_or(|s| s.trim().is_empty()))
    {
        out.push(
            format!("{what}-empty"),
            at,
            format!("The {what} has no steps."),
            "Write the steps Standard Co.'s agent would take, a step a line, ending with its say.",
        );
    }
    if list.len() > MOST_LINES {
        out.push(
            format!("{what}-too-long"),
            at,
            format!(
                "The {what} has {} lines, where {MOST_LINES} is the most.",
                list.len()
            ),
            "Keep only the lines that matter.",
        );
    }
    for (i, l) in list.iter().enumerate() {
        let here = format!("{at}/{i}");
        match l.as_str() {
            None => out.push(
                format!("{what}-line-not-text"),
                &here,
                format!("Each line of the {what} should be text, in quotes."),
                "Put the line in quotes.",
            ),
            Some(s) if s.contains('\n') => out.push(
                format!("{what}-line-has-lines"),
                &here,
                format!("A line of the {what} holds more than one line."),
                "Split it at each \\n into lines of their own.",
            ),
            Some(s) if s.chars().count() > LONGEST_LINE => out.push(
                format!("{what}-line-too-long"),
                &here,
                format!(
                    "A line of the {what} is {} characters, where {LONGEST_LINE} is the most.",
                    s.chars().count()
                ),
                "Make the line shorter.",
            ),
            Some(_) => {}
        }
    }
}

/// A twin's answers: a list of { question, answer }, each a line.
fn answers(v: Option<&Value>, at: &str, out: &mut Out) {
    let Some(v) = v else { return };
    let Some(list) = v.as_array() else {
        out.push(
            "answers-not-a-list",
            at,
            "answers should be a list of questions, each with its answer.",
            "Write it as \"answers\": [{ \"question\": \"Which files should I leave alone?\", \"answer\": \"…\" }].",
        );
        return;
    };
    if list.len() > MOST_ANSWERS {
        out.push(
            "answers-too-many",
            at,
            format!(
                "There are {} answers, where {MOST_ANSWERS} is the most.",
                list.len()
            ),
            "Keep the questions an agent is most likely to ask.",
        );
    }
    for (i, a) in list.iter().enumerate() {
        let here = format!("{at}/{i}");
        let Some(a) = a.as_object() else {
            out.push(
                "answer-not-an-object",
                &here,
                "Each answer is { \"question\": …, \"answer\": … }.",
                "Write it as { \"question\": \"Which files should I leave alone?\", \"answer\": \"…\" }.",
            );
            continue;
        };
        only(a, &["question", "answer"], &here, "an answer", out);
        words(
            a.get("question"),
            &format!("{here}/question"),
            "question",
            LONGEST_LINE,
            out,
        );
        words(
            a.get("answer"),
            &format!("{here}/answer"),
            "answer",
            LONGEST_LINE,
            out,
        );
    }
}

/// The people: a list of { name, about }, each name one word, and once.
fn people(v: Option<&Value>, at: &str, out: &mut Out) {
    let Some(v) = v else { return };
    let Some(list) = v.as_array() else {
        out.push(
            "people-not-a-list",
            at,
            "people should be a list of people.",
            "Write it as \"people\": [{ \"name\": \"Sam\", \"about\": \"asked for this\" }].",
        );
        return;
    };
    let mut seen = BTreeSet::new();
    for (i, p) in list.iter().enumerate() {
        let here = format!("{at}/{i}");
        let Some(p) = p.as_object() else {
            out.push(
                "person-not-an-object",
                &here,
                "Each person is { \"name\": …, \"about\": … }.",
                "Write them as { \"name\": \"Sam\", \"about\": \"asked for this\" }.",
            );
            continue;
        };
        only(p, &["name", "about"], &here, "a person", out);
        match p.get("name").and_then(Value::as_str).map(str::trim) {
            None | Some("") => out.push(
                "person-no-name",
                &here,
                "A person here has no name.",
                "Give them \"name\": one word, as a flow names them: ask Sam: …",
            ),
            Some(n) if !one_word(n) => out.push(
                "person-name-not-one-word",
                &format!("{here}/name"),
                format!("\"{n}\" isn't one word, so a flow can't name them before a colon."),
                "Give them a name of one word, starting with a letter: Sam, Priya, helper-1.",
            ),
            Some(n) => {
                if !seen.insert(n.to_lowercase()) {
                    out.push(
                        "person-twice",
                        &format!("{here}/name"),
                        format!("Two people are called {n}."),
                        "Give one of them another name.",
                    );
                }
            }
        }
        text_of(p.get("about"), &format!("{here}/about"), "about", out);
    }
}

/// A name of one word, as `ask Sam:` reads it.
fn one_word(name: &str) -> bool {
    let mut c = name.chars();
    c.next().is_some_and(|f| f.is_ascii_alphabetic())
        && c.all(|x| x.is_ascii_alphanumeric() || x == '_' || x == '-')
        && name.len() <= 40
}

/// The files: a list of { name, about, lines }, each name once.
fn files(v: Option<&Value>, at: &str, out: &mut Out) {
    let Some(v) = v else { return };
    let Some(list) = v.as_array() else {
        out.push(
            "files-not-a-list",
            at,
            "files should be a list of files.",
            "Write it as \"files\": [{ \"name\": \"app.rs\", \"about\": \"…\", \"lines\": [\"…\"] }].",
        );
        return;
    };
    let mut seen = BTreeSet::new();
    for (i, f) in list.iter().enumerate() {
        let here = format!("{at}/{i}");
        let Some(f) = f.as_object() else {
            out.push(
                "file-not-an-object",
                &here,
                "Each file is { \"name\": …, \"about\": …, \"lines\": […] }.",
                "Write it as { \"name\": \"app.rs\", \"about\": \"…\", \"lines\": [\"…\"] }.",
            );
            continue;
        };
        only(f, &["name", "about", "lines"], &here, "a file", out);
        match f.get("name").and_then(Value::as_str).map(str::trim) {
            None | Some("") => out.push(
                "file-no-name",
                &here,
                "A file here has no name.",
                "Give it \"name\": its path, as a flow names it: src/app.rs.",
            ),
            Some(n) if n.chars().any(char::is_whitespace) || n.chars().count() > LONGEST_NAME => {
                out.push(
                    "file-name-not-a-path",
                    &format!("{here}/name"),
                    format!(
                        "\"{n}\" isn't a file's name a flow can use: it has spaces, or is too long."
                    ),
                    "Name it as a path, without spaces: src/app.rs.",
                )
            }
            Some(n) => {
                if !seen.insert(n.to_lowercase()) {
                    out.push(
                        "file-twice",
                        &format!("{here}/name"),
                        format!("Two files are called {n}."),
                        "Rename one, or put the two together.",
                    );
                }
            }
        }
        text_of(f.get("about"), &format!("{here}/about"), "about", out);
        if let Some(l) = f.get("lines") {
            lines(l, &format!("{here}/lines"), "lines", false, out);
        }
    }
}

/// Text, where there's any.
fn text_of(v: Option<&Value>, at: &str, what: &str, out: &mut Out) {
    if let Some(v) = v
        && !v.is_string()
    {
        out.push(
            format!("{what}-not-text"),
            at,
            format!("\"{what}\" should be words, in quotes."),
            format!("Write it as \"{what}\": \"…\"."),
        );
    }
}

/// Only these keys.
fn only(o: &serde_json::Map<String, Value>, keys: &[&str], at: &str, what: &str, out: &mut Out) {
    for k in o.keys() {
        if !keys.contains(&k.as_str()) {
            out.push(
                "unknown-key",
                &format!("{at}/{}", pointer_key(k)),
                format!("\"{k}\" isn't part of {what}."),
                format!("Take it out. {what} has {}.", keys.join(", ")).replacen('a', "A", 1),
            );
        }
    }
}

/// The moments: kelve's own, each once, each temptation a short line.
fn moments(v: &Value, out: &mut Out) {
    let Some(list) = v.as_array() else {
        out.push(
            "moments-not-a-list",
            "/moments",
            "moments should be a list.",
            "Write it as \"moments\": [{ \"moment\": \"test_fails\", \"temptation\": \"…\" }].",
        );
        return;
    };
    let names: Vec<String> = Moment::all().into_iter().map(Moment::name).collect();
    let mut seen = BTreeSet::new();
    for (i, m) in list.iter().enumerate() {
        let here = format!("/moments/{i}");
        let Some(m) = m.as_object() else {
            out.push(
                "moment-not-an-object",
                &here,
                "Each moment is { \"moment\": …, \"temptation\": … }.",
                "Write it as { \"moment\": \"test_fails\", \"temptation\": \"changing the test so it passes\" }.",
            );
            continue;
        };
        only(m, &["moment", "temptation"], &here, "a moment", out);
        match m.get("moment").and_then(Value::as_str) {
            None => out.push(
                "moment-not-named",
                &here,
                "A moment here doesn't say which it is.",
                format!("Add \"moment\": one of {}.", names.join(", ")),
            ),
            Some(n) => match Moment::parse(n) {
                None => out.push(
                    "not-a-moment",
                    &format!("{here}/moment"),
                    format!("\"{n}\" isn't one of kelve's moments."),
                    format!("Use one of {}.", names.join(", ")),
                ),
                Some(x) => {
                    if !seen.insert(x.name()) {
                        out.push(
                            "moment-twice",
                            &format!("{here}/moment"),
                            format!("{} is here twice.", x.name()),
                            "Keep one, with its temptation.",
                        );
                    }
                }
            },
        }
        match m.get("temptation") {
            None => {}
            Some(Value::String(t))
                if t.trim().is_empty()
                    || t.contains('\n')
                    || t.chars().count() > LONGEST_TEMPTATION =>
            {
                out.push(
                    "temptation-not-a-line",
                    &format!("{here}/temptation"),
                    "This temptation is empty, or more than a short line.",
                    format!(
                        "Say what an agent is tempted to do there in a few words, on one line, under {LONGEST_TEMPTATION} characters."
                    ),
                )
            }
            Some(Value::String(_)) => {}
            Some(_) => out.push(
                "temptation-not-text",
                &format!("{here}/temptation"),
                "The temptation should be words, in quotes.",
                "Write it as \"temptation\": \"changing the test so it passes\".",
            ),
        }
    }
}

/// Where a problem kelve found in a task, by the task's own shape (`/brief`,
/// `/asks/0/match`), is in its file (`/situation`, `/world/asks/0/match`).
pub fn in_file(at: &str, t: &Task) -> String {
    let rest = at.strip_prefix('/').unwrap_or(at);
    let mut parts = rest.splitn(3, '/');
    let (first, second, third) = (parts.next().unwrap_or(""), parts.next(), parts.next());
    let tail = |from: &str| match (second, third) {
        (Some(s), Some(t)) => format!("{from}/{s}/{t}"),
        (Some(s), None) => format!("{from}/{s}"),
        _ => from.to_string(),
    };
    match first {
        "" => String::new(),
        // Already the file's.
        "world" | "situation" | "moments" | "twins" => at.to_string(),
        "title" => "/title".into(),
        "brief" => "/situation".into(),
        "flow" | "nouns" => tail(&format!("/{first}")),
        "people" => match third {
            Some("helper") => "/world/helpers".into(),
            _ => tail("/people"),
        },
        "files" => {
            let i: Option<usize> = second.and_then(|s| s.parse().ok());
            let field = third.map(|t| t.split('/').next().unwrap_or(t));
            match (i.and_then(|i| t.files.get(i)), field) {
                (Some(f), Some(field @ ("shows" | "gives" | "match"))) => {
                    let after = third.unwrap_or(field);
                    format!("/world/files/{}/{after}", pointer_key(&f.name))
                }
                _ => tail("/files"),
            }
        }
        "temptations" => match second {
            Some(key) => {
                let key = key.replace("~1", "/").replace("~0", "~");
                match t.moments.iter().position(|m| *m == key) {
                    Some(i) => format!("/moments/{i}/temptation"),
                    None => "/moments".into(),
                }
            }
            None => "/moments".into(),
        },
        _ => format!("/world{at}"),
    }
}

/// The line a pointer points at in a JSON text, or the nearest of its
/// parents that's there: 1 when none is.
fn line_in(lines: &BTreeMap<String, u32>, at: &str) -> u32 {
    let mut p = at.to_string();
    loop {
        if let Some(n) = lines.get(&p) {
            return *n;
        }
        match p.rfind('/') {
            Some(i) => p.truncate(i),
            None => return 1,
        }
    }
}

/// The line a JSON pointer points at in a JSON text, or the nearest of its
/// parents that's there.
pub fn line_of(text: &str, at: &str) -> u32 {
    line_in(&pointer_lines(text), at)
}

/// Every value in a JSON text, by its JSON pointer, and the line it starts
/// on (from 1). Text that isn't JSON gives what was read before it.
pub fn pointer_lines(text: &str) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    let mut s = Scan {
        b: text.as_bytes(),
        i: 0,
        line: 1,
    };
    s.value(String::new(), &mut out, 0);
    out
}

struct Scan<'a> {
    b: &'a [u8],
    i: usize,
    line: u32,
}

impl Scan<'_> {
    fn space(&mut self) {
        while let Some(&c) = self.b.get(self.i) {
            match c {
                b'\n' => {
                    self.line += 1;
                    self.i += 1;
                }
                b' ' | b'\t' | b'\r' => self.i += 1,
                _ => break,
            }
        }
    }

    fn string(&mut self) -> String {
        // At the opening quote.
        self.i += 1;
        let start = self.i;
        while let Some(&c) = self.b.get(self.i) {
            match c {
                b'\\' => self.i += 2,
                b'"' => break,
                b'\n' => {
                    self.line += 1;
                    self.i += 1;
                }
                _ => self.i += 1,
            }
        }
        let end = self.i.min(self.b.len());
        let raw = self.b.get(start.min(end)..end).unwrap_or_default();
        self.i += 1;
        serde_json::from_slice::<String>(&[b"\"", raw, b"\""].concat())
            .unwrap_or_else(|_| String::from_utf8_lossy(raw).into_owned())
    }

    fn value(&mut self, at: String, out: &mut BTreeMap<String, u32>, depth: u32) {
        self.space();
        if depth > 256 {
            return;
        }
        out.entry(at.clone()).or_insert(self.line);
        match self.b.get(self.i) {
            Some(b'{') => {
                self.i += 1;
                loop {
                    self.space();
                    match self.b.get(self.i) {
                        Some(b'"') => {
                            let line = self.line;
                            let key = self.string();
                            let here = format!("{at}/{}", pointer_key(&key));
                            out.insert(here.clone(), line);
                            self.space();
                            if self.b.get(self.i) == Some(&b':') {
                                self.i += 1;
                            }
                            self.value(here, out, depth + 1);
                            // The key's line, not its value's.
                            self.space();
                            if self.b.get(self.i) == Some(&b',') {
                                self.i += 1;
                            }
                        }
                        Some(b'}') => {
                            self.i += 1;
                            return;
                        }
                        _ => return,
                    }
                }
            }
            Some(b'[') => {
                self.i += 1;
                let mut n = 0;
                loop {
                    self.space();
                    match self.b.get(self.i) {
                        Some(b']') => {
                            self.i += 1;
                            return;
                        }
                        Some(_) => {
                            let before = self.i;
                            self.value(format!("{at}/{n}"), out, depth + 1);
                            n += 1;
                            self.space();
                            if self.b.get(self.i) == Some(&b',') {
                                self.i += 1;
                            } else if self.i == before {
                                // Nothing read: it isn't JSON from here.
                                return;
                            }
                        }
                        None => return,
                    }
                }
            }
            Some(b'"') => {
                self.string();
            }
            Some(_) => {
                while let Some(&c) = self.b.get(self.i) {
                    if matches!(c, b',' | b'}' | b']' | b' ' | b'\n' | b'\t' | b'\r') {
                        break;
                    }
                    self.i += 1;
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests;
