//! The sandbox's content as data: areas and tasks, read from the files in
//! `content/`, with the character's file the quarters open, and the checks
//! that keep every task sound.
//!
//! A task is a folder, `content/tasks/<area>/<theme>/<task>/`, with
//! `task.json` (what the person sees of it, and what its world does) and
//! `standard.flow` (Standard's flow, written in the flow language, so it
//! runs in the same world and is compared as text). `content/areas.json`
//! lists the areas, their themes and their tasks in order, made or only
//! named. `content/character.json` is the character's file: its prompts,
//! and an answer to each for the legend. `docs/tasks.md` is the format for
//! people writing them.
//!
//! Nothing here reads a file: [`Content::from_files`] takes each file's path
//! within `content/` and its bytes, so the server can build them into the
//! binary.

use crate::flow::{Names, Verb, norm, parse, pattern};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How big a task is: a few lines, a page, or a long job in stages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Size {
    Small,
    Medium,
    Big,
}

/// Words that may depend on how things stand: plain, or shown only when its
/// condition holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Text {
    Plain(String),
    If {
        #[serde(rename = "if")]
        cond: String,
        text: String,
    },
}

/// Someone in the task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Person {
    pub name: String,
    #[serde(default)]
    pub about: String,
    /// Work can be handed to them; they aren't asked.
    #[serde(default, skip_serializing_if = "is_false")]
    pub helper: bool,
}

/// A file in the task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub name: String,
    /// The few lines an editor would show.
    #[serde(default)]
    pub lines: Vec<String>,
    /// What reading it tells the agent.
    #[serde(default)]
    pub shows: Vec<Text>,
    /// The flags reading it sets.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gives: String,
    /// Other words a step may name it by.
    #[serde(rename = "match", default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
}

/// A rule of the task's world: the words a step must have, how things must
/// stand, what comes back, and the flags it sets and clears. Tried in order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// Who it's for: a person asked, or handed to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The file an edit changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(rename = "match", default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    #[serde(rename = "if", default, skip_serializing_if = "String::is_empty")]
    pub cond: String,
    /// What a step for that person or file does when no rule's words fit.
    #[serde(default, skip_serializing_if = "is_false")]
    pub plain: bool,
    /// What a step gives back: the first that holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub out: Vec<Text>,
    /// What a person answers: the first that holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answer: Vec<Text>,
    /// What the person who asked says back, to a `say`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
    /// The files a search finds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub found: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gives: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub takes: String,
    /// Steps as people would write them, each of which must reach this
    /// rule: checked like unit tests by `kelve-author words`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<String>,
    /// Near misses: steps that must not reach it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not: Vec<String>,
}

/// A test, run by `run the tests`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Test {
    pub name: String,
    /// When the test is there at all.
    #[serde(rename = "if", default, skip_serializing_if = "String::is_empty")]
    pub cond: String,
    /// When it fails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub red: Option<String>,
    /// When it's switched off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off: Option<String>,
}

/// How things stand, said plainly, for `if …:` and a `when` that is about
/// no happening.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cond {
    #[serde(rename = "match")]
    pub pattern: String,
    #[serde(rename = "if")]
    pub cond: String,
    /// Only after a step of this kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<Verb>,
}

/// What the editor offers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offers {
    /// The step offered inside `before saying done:`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// Standard's steps, offered on an empty line from wherever a flow has
    /// got to: each with how things must stand for it still to be next.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next: Vec<Offer>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub step: String,
    #[serde(rename = "if", default, skip_serializing_if = "String::is_empty")]
    pub cond: String,
}

/// What a step inside a happening's block means when it names nothing: the
/// rule an `ask`, `edit` or `hand` there is, and what a `say` there does.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inside {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub say: Option<Rule>,
}

/// Something that can happen in a task, and when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Happening {
    pub id: String,
    pub title: String,
    /// What the run says when it happens. `{file}` is the step's file, and
    /// `{who}` the person it was for.
    pub says: Vec<Text>,
    /// The kind of step it happens on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<Verb>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The rule the step must be: an id, or `tests` for running the tests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    #[serde(rename = "if", default, skip_serializing_if = "String::is_empty")]
    pub cond: String,
    /// Only in this what-if.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whatif: Option<String>,
    /// It comes in place of the step's own result, not after it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub instead: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gives: String,
    /// The file a block for it is about ("read it").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub it: Option<String>,
    /// How a flow names it, after `when`.
    pub when: String,
    /// Other ways of naming it.
    #[serde(rename = "match")]
    pub pattern: String,
    /// What Standard's agent does about it.
    pub standard: Vec<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub inside: Inside,
}

/// One of the task's other courses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhatIf {
    pub id: String,
    pub title: String,
    /// The flags it starts with.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sets: String,
}

/// What the person who asked says at the end: the first that holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ending {
    #[serde(rename = "if", default, skip_serializing_if = "String::is_empty")]
    pub cond: String,
    pub line: String,
    /// The job isn't done: doing nothing should land here, and Standard's
    /// flow never should.
    #[serde(default, skip_serializing_if = "is_false")]
    pub undone: bool,
}

/// The character's file, which the quarters open: a file of prompts and
/// answers, written in the sandbox's editor, which doesn't run. What the
/// person answers is their agent's character.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    /// `{name}` is the agent's name.
    pub title: String,
    pub brief: String,
    /// The room it's drawn in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin: Option<String>,
    pub prompts: Vec<String>,
    /// An answer to each prompt, for the legend.
    pub legend: Vec<Prompt>,
}

impl Character {
    /// What isn't sound in it, each with a code, where it is and how to fix
    /// it.
    pub fn issues(&self) -> Vec<Problem> {
        let mut out = Found::new("character.json");
        if self.title.trim().is_empty() || self.brief.trim().is_empty() {
            out.push(
                "no-title-or-brief",
                if self.title.trim().is_empty() {
                    "/title"
                } else {
                    "/brief"
                },
                "The character's file needs a title and a brief.",
                "Write a title, and a brief of one short sentence.",
            );
        }
        if self.prompts.is_empty() {
            out.push(
                "keys-no-prompts",
                "/prompts",
                "A file of prompts needs prompts.",
                "Add the prompts, each a few words.",
            );
        }
        for (i, l) in self.legend.iter().enumerate() {
            if !self.prompts.contains(&l.prompt) {
                out.push(
                    "legend-not-a-prompt",
                    format!("/legend/{i}/prompt"),
                    format!("The legend's {} isn't one of the prompts.", l.prompt),
                    format!("Use one of the prompts: {}.", listed(&self.prompts)),
                );
            }
        }
        out.done()
    }
}

/// A prompt in a file of them, with an answer for the legend.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prompt {
    pub prompt: String,
    pub answer: String,
}

/// A step of a task that teaches the language, shown over the file one at
/// a time: a few words on what it is, the lines it puts in the file when
/// they're asked for, and what moves it on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub title: String,
    /// A sentence or two. `code` is a flow's words.
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub put: Option<Put>,
    pub done: Done,
}

/// Lines a lesson puts in the file: after, before or instead of the first
/// line that starts with those words (case ignored), or where the caret is
/// when there's none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Put {
    pub lines: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead: Option<String>,
}

/// What a lesson needs before the next one shows. Everything given must
/// hold; any wording that does it counts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Done {
    /// A step with this verb, anywhere in the flow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<Verb>,
    /// The last run met this happening.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub met: Option<String>,
    /// A block with this keyword.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<crate::flow::Keyword>,
    /// A step with a reason: after a `#`, or "because …".
    #[serde(default, skip_serializing_if = "is_false")]
    pub reason: bool,
    /// The last run reached its end.
    #[serde(default, skip_serializing_if = "is_false")]
    pub end: bool,
}

/// A task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    /// Its folder's name, unique across every area.
    #[serde(skip_deserializing)]
    pub id: String,
    #[serde(skip_deserializing)]
    pub area: String,
    #[serde(skip_deserializing)]
    pub theme: String,
    pub title: String,
    pub size: Size,
    /// Who asked, and what they said.
    #[serde(default)]
    pub who: String,
    #[serde(default)]
    pub ask: String,
    /// One or two short sentences: what's going on. `{name}` is the
    /// character's name.
    pub brief: String,
    /// For a task that is one moment: how things stand as it starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<String>,
    /// The flags the world starts with.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub starts: String,
    /// Dot writes this one alone.
    #[serde(default, skip_serializing_if = "is_false")]
    pub alone: bool,
    /// The room it's drawn in, and what Dot brings home from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeps: Option<String>,
    /// The made-up world's own words, beside its people and files: its
    /// subject ("late fee", "invoice"). They mean nothing in real work, so
    /// a line learnt from the task never uses them (`core::line::check`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nouns: Vec<String>,
    /// What an agent is tempted to do at each of the task's moments, by the
    /// moment's name in kelve's vocabulary (`test_fails`,
    /// `about_to_finish`): the other path the task puts in front of the
    /// person there. A line learnt at that moment says it's done "rather
    /// than" this when the person's own words say nothing of what it's
    /// instead of (`core::learn`). Said of any project, never of the task.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub temptations: BTreeMap<String, String>,
    #[serde(default)]
    pub people: Vec<Person>,
    /// The verbs it gives.
    #[serde(default)]
    pub tools: Vec<Verb>,
    #[serde(default)]
    pub files: Vec<File>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub searches: Vec<Rule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<Rule>,
    /// What each person answers when no rule fits.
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
    /// What `run the tests` does; a task with none has nothing to run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests: Option<Vec<Test>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conds: Vec<Cond>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub offers: Offers,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub happens: Vec<Happening>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub whatifs: Vec<WhatIf>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub endings: Vec<Ending>,
    /// A task that teaches the language, a stage at a time.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lessons: Vec<Lesson>,
    /// Standard's flow, from `standard.flow`.
    #[serde(skip_deserializing)]
    pub standard: String,
}

fn is_false(b: &bool) -> bool {
    !b
}

fn is_default<T: Default + PartialEq>(t: &T) -> bool {
    *t == T::default()
}

impl Task {
    /// What its flow is read with: its files, people and verbs.
    pub fn names(&self) -> Names {
        let files: Vec<&str> = self.files.iter().map(|f| f.name.as_str()).collect();
        let people: Vec<&str> = self.people.iter().map(|p| p.name.as_str()).collect();
        let tools = (!self.tools.is_empty()).then_some(self.tools.as_slice());
        Names::new(&files, &people, tools, false)
    }

    /// A file by its name, or by the last part of its path when only one
    /// file ends so.
    pub fn file(&self, name: &str) -> Option<&File> {
        let lower = name.to_lowercase();
        if lower.is_empty() {
            return None;
        }
        if let Some(f) = self.files.iter().find(|f| f.name.to_lowercase() == lower) {
            return Some(f);
        }
        let mut ends = self
            .files
            .iter()
            .filter(|f| f.name.to_lowercase().rsplit('/').next() == Some(lower.as_str()));
        match (ends.next(), ends.next()) {
            (Some(f), None) => Some(f),
            _ => None,
        }
    }

    /// A person by their name, ignoring case.
    pub fn person(&self, name: &str) -> Option<&Person> {
        let lower = name.to_lowercase();
        self.people.iter().find(|p| p.name.to_lowercase() == lower)
    }

    /// The people work can be handed to, in order.
    pub fn helpers(&self) -> impl Iterator<Item = &Person> {
        self.people.iter().filter(|p| p.helper)
    }

    /// The happening a block's condition is about: the first whose words
    /// match it.
    pub fn happening_for(&self, condition: &str) -> Option<&Happening> {
        let c = norm(condition);
        if c.is_empty() {
            return None;
        }
        self.happens.iter().find(|e| pattern::test(&e.pattern, &c))
    }

    /// The block offered when a run stops on a happening: its first line,
    /// and Standard's steps for it.
    pub fn offer(&self, happening: &Happening) -> (String, Vec<String>) {
        let again = format!("{} it again", happening.on.map_or("do", Verb::name));
        (
            format!("when {}:", happening.when),
            happening
                .standard
                .iter()
                .map(|s| s.replace("{step}", &again).replace("{file}", "it"))
                .collect(),
        )
    }
}

/// An area, its themes, and their tasks, as `areas.json` lists them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub id: String,
    pub title: String,
    pub themes: Vec<Theme>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub id: String,
    pub title: String,
    pub tasks: Vec<Listed>,
}

/// A task as an area lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listed {
    pub id: String,
    pub title: String,
    pub size: Size,
    /// Only named: not made yet.
    #[serde(default, skip_serializing_if = "is_false")]
    pub coming: bool,
    /// Arrives when the person signs in.
    #[serde(default, skip_serializing_if = "is_false")]
    pub new: bool,
}

/// Everything in `content/`.
#[derive(Clone, Debug, Default)]
pub struct Content {
    pub areas: Vec<Area>,
    pub tasks: Vec<Task>,
    pub character: Character,
    /// kelve's bank of ordinary moments in an agent's work, where none of
    /// anyone's lines applies (`ordinary.json`): what a line's floor keeps
    /// out, and what a moment must read less like than a line for the line
    /// to be found (`matching`). Made up, and no one's.
    pub ordinary: Vec<Ordinary>,
}

/// An ordinary moment of an agent's work, in one voice: `you` (the
/// person's message), `agent` (its own words) or `brief` (a helper's).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ordinary {
    pub voice: String,
    pub text: String,
}

/// A file in `content/` that couldn't be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{path}: {why}")]
pub struct ContentError {
    pub path: String,
    pub why: String,
}

fn error(path: &str, why: impl Into<String>) -> ContentError {
    ContentError {
        path: path.to_string(),
        why: why.into(),
    }
}

fn json<T: serde::de::DeserializeOwned>(path: &str, bytes: &[u8]) -> Result<T, ContentError> {
    serde_json::from_slice(bytes).map_err(|e| error(path, e.to_string()))
}

impl Content {
    /// Reads `content/` from its files: each one's path within `content/`
    /// (`areas.json`, `tasks/coding/tests/a-red-test/task.json`, …) and its
    /// bytes. Files it doesn't know, such as `tests/`, are left alone.
    pub fn from_files<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    ) -> Result<Content, ContentError> {
        let mut content = Content::default();
        let mut standards: BTreeMap<String, String> = BTreeMap::new();
        for (path, bytes) in files {
            let path = path.trim_start_matches("./").replace('\\', "/");
            let parts: Vec<&str> = path.split('/').collect();
            match parts.as_slice() {
                ["areas.json"] => content.areas = json(&path, bytes)?,
                ["character.json"] => content.character = json(&path, bytes)?,
                ["ordinary.json"] => content.ordinary = json(&path, bytes)?,
                ["tasks", area, theme, id, "task.json"] => {
                    let mut t: Task = json(&path, bytes)?;
                    t.id = (*id).to_string();
                    t.area = (*area).to_string();
                    t.theme = (*theme).to_string();
                    content.tasks.push(t);
                }
                ["tasks", area, theme, id, "standard.flow"] => {
                    let text = std::str::from_utf8(bytes)
                        .map_err(|_| error(&path, "Standard's flow isn't UTF-8 text."))?;
                    standards.insert(format!("{area}/{theme}/{id}"), text.to_string());
                }
                ["tasks", ..] => {
                    return Err(error(
                        &path,
                        "A task's files are task.json and standard.flow, in tasks/<area>/<theme>/<task>/.",
                    ));
                }
                _ => {}
            }
        }
        for t in &mut content.tasks {
            if let Some(s) = standards.remove(&format!("{}/{}/{}", t.area, t.theme, t.id)) {
                t.standard = s.trim_end().to_string();
            }
        }
        if let Some(path) = standards.keys().next() {
            return Err(error(
                &format!("tasks/{path}/standard.flow"),
                "There's no task.json beside it.",
            ));
        }
        // Listed order, so the same files give the same content however
        // they were found.
        let order: Vec<String> = content
            .areas
            .iter()
            .flat_map(|a| {
                a.themes
                    .iter()
                    .flat_map(|t| t.tasks.iter().map(|x| x.id.clone()))
            })
            .collect();
        content.tasks.sort_by_key(|t| {
            (
                order.iter().position(|x| *x == t.id).unwrap_or(usize::MAX),
                t.id.clone(),
            )
        });
        Ok(content)
    }

    /// A task by its id.
    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    /// Everything that isn't sound, each said in a sentence: none for
    /// content that is.
    pub fn problems(&self) -> Vec<String> {
        self.issues()
            .into_iter()
            .map(|p| match p.file.strip_prefix("tasks/") {
                Some(rest) => {
                    let id = rest.split('/').nth(2).unwrap_or(rest);
                    format!("{id}: {}", p.says)
                }
                None => p.says,
            })
            .collect()
    }

    /// Everything that isn't sound, each with a code, the file and where in
    /// it, a sentence, and how to fix it.
    pub fn issues(&self) -> Vec<Problem> {
        let mut out = Found::new("areas.json");
        let mut seen = BTreeSet::new();
        for (ai, a) in self.areas.iter().enumerate() {
            for (ti, th) in a.themes.iter().enumerate() {
                for (li, l) in th.tasks.iter().enumerate() {
                    let at = format!("/{ai}/themes/{ti}/tasks/{li}");
                    if !seen.insert(l.id.clone()) {
                        out.push(
                            "task-listed-twice",
                            format!("{at}/id"),
                            format!("Two tasks are called {}: a task's id is its own.", l.id),
                            "Give one of them another id.",
                        );
                    }
                    let made = self.tasks.iter().find(|t| t.id == l.id);
                    match (made, l.coming) {
                        (Some(_), true) => out.push(
                            "made-but-coming",
                            format!("{at}/coming"),
                            format!("{} is made, so it isn't coming.", l.id),
                            "Take \"coming\": true out of its entry.",
                        ),
                        (None, false) => out.push(
                            "listed-no-folder",
                            at.clone(),
                            format!(
                                "{} is listed, and has no folder in tasks/{}/{}/.",
                                l.id, a.id, th.id
                            ),
                            format!(
                                "Make it (kelve-author new task {}/{}/{}), or mark it \"coming\": true.",
                                a.id, th.id, l.id
                            ),
                        ),
                        (Some(t), false) => {
                            if t.area != a.id || t.theme != th.id {
                                out.push(
                                    "task-elsewhere",
                                    at.clone(),
                                    format!(
                                        "{} is in tasks/{}/{}/, and listed under {}/{}.",
                                        t.id, t.area, t.theme, a.id, th.id
                                    ),
                                    "Move the folder, or the entry, so the two agree.",
                                );
                            }
                            if t.title != l.title || t.size != l.size {
                                out.push(
                                    "title-or-size-differs",
                                    at.clone(),
                                    format!("{}'s title or size differs from areas.json.", t.id),
                                    format!(
                                        "Make them the same: task.json has \"{}\", {}.",
                                        t.title,
                                        size_name(t.size)
                                    ),
                                );
                            }
                        }
                        (None, true) => {}
                    }
                }
            }
        }
        let mut all = out.done();
        for t in &self.tasks {
            if !seen.contains(&t.id) {
                all.push(Problem {
                    code: "task-not-listed",
                    file: t.path("task.json"),
                    at: String::new(),
                    says: format!("{} has a folder and isn't in areas.json.", t.id),
                    fix: format!(
                        "Add {{ \"id\": \"{}\", \"title\": \"{}\", \"size\": \"{}\" }} to its theme in areas.json.",
                        t.id,
                        t.title,
                        size_name(t.size)
                    ),
                });
            }
            all.extend(issues(t));
        }
        all.extend(self.character.issues());
        all
    }
}

/// Something in `content/` that isn't sound: a code to look it up by, the
/// file within `content/` and a JSON pointer into it (empty for the whole
/// file, or for `standard.flow`), what's wrong in a sentence, and how to
/// fix it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub code: &'static str,
    pub file: String,
    pub at: String,
    pub says: String,
    pub fix: String,
}

/// Problems found in one file, as they're found.
pub(crate) struct Found {
    file: String,
    out: Vec<Problem>,
}

impl Found {
    pub(crate) fn new(file: impl Into<String>) -> Found {
        Found {
            file: file.into(),
            out: Vec::new(),
        }
    }

    pub(crate) fn push(
        &mut self,
        code: &'static str,
        at: impl Into<String>,
        says: impl Into<String>,
        fix: impl Into<String>,
    ) {
        self.out.push(Problem {
            code,
            file: self.file.clone(),
            at: at.into(),
            says: says.into(),
            fix: fix.into(),
        });
    }

    pub(crate) fn done(self) -> Vec<Problem> {
        self.out
    }
}

/// A key as a JSON pointer writes it.
pub fn pointer_key(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

fn size_name(s: Size) -> &'static str {
    match s {
        Size::Small => "small",
        Size::Medium => "medium",
        Size::Big => "big",
    }
}

/// The lists of rules in a task, by the name `task.json` gives each.
pub fn rule_lists(t: &Task) -> [(&'static str, &[Rule]); 7] {
    [
        ("searches", &t.searches),
        ("asks", &t.asks),
        ("hands", &t.hands),
        ("says", &t.says),
        ("thinks", &t.thinks),
        ("edits", &t.edits),
        ("runs", &t.runs),
    ]
}

/// Whether a task's pattern matches the words of a step, as the world
/// matches them: case ignored, written the JavaScript way. A pattern that
/// doesn't compile matches nothing.
pub fn pattern_fits(pattern: &str, words: &str) -> bool {
    pattern::test(pattern, words)
}

impl Task {
    /// A file of this task's folder, within `content/`.
    pub fn path(&self, file: &str) -> String {
        format!("tasks/{}/{}/{}/{file}", self.area, self.theme, self.id)
    }
}

fn listed(names: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    let all: Vec<String> = names.into_iter().map(|n| n.as_ref().to_string()).collect();
    if all.is_empty() {
        "none yet".to_string()
    } else {
        all.join(", ")
    }
}

/// Everything about one task that isn't sound, each said in a sentence:
/// every rule's references exist, every pattern compiles, every
/// happening's `when` leads back to it, and Standard's flow runs through
/// every course to an ending.
pub fn check(t: &Task) -> Vec<String> {
    issues(t).into_iter().map(|p| p.says).collect()
}

/// Everything about one task that isn't sound, each with a code, where it
/// is and how to fix it.
pub fn issues(t: &Task) -> Vec<Problem> {
    let mut out = Found::new(t.path("task.json"));
    if t.title.trim().is_empty() || t.brief.trim().is_empty() {
        let at = if t.title.trim().is_empty() {
            "/title"
        } else {
            "/brief"
        };
        out.push(
            "no-title-or-brief",
            at,
            "A task needs a title and a brief.",
            "Write a title, and a brief of one or two short sentences.",
        );
    }
    let people_names: Vec<&str> = t.people.iter().map(|p| p.name.as_str()).collect();
    let file_names: Vec<&str> = t.files.iter().map(|f| f.name.as_str()).collect();
    if t.who.is_empty() || t.ask.is_empty() {
        out.push(
            "no-who-or-ask",
            if t.who.is_empty() { "/who" } else { "/ask" },
            "A task needs who asked, and what they asked.",
            "Set who (one of its people) and ask (their words).",
        );
    }
    if t.person(&t.who).is_none() {
        out.push(
            "who-not-a-person",
            "/who",
            format!("{}, who asked, isn't one of its people.", t.who),
            format!(
                "Use one of its people ({}), or add {} to people.",
                listed(&people_names),
                t.who
            ),
        );
    }
    if t.tools.is_empty() {
        out.push(
            "no-tools",
            "/tools",
            "A task needs the verbs it gives.",
            "List them in tools, from: read search edit run ask think plan hand say.",
        );
    }
    let mut names = BTreeSet::new();
    for (i, f) in t.files.iter().enumerate() {
        if !names.insert(f.name.to_lowercase()) {
            out.push(
                "file-twice",
                format!("/files/{i}/name"),
                format!("Two files are called {}.", f.name),
                "Rename one, or put the two together.",
            );
        }
    }
    let mut people = BTreeSet::new();
    for (i, p) in t.people.iter().enumerate() {
        if !people.insert(p.name.to_lowercase()) {
            out.push(
                "person-twice",
                format!("/people/{i}/name"),
                format!("Two people are called {}.", p.name),
                "Give one of them another name.",
            );
        }
    }
    let pat = |out: &mut Found, at: String, what: &str, p: &str| {
        if let Some(why) = pattern::problem(p) {
            out.push(
                "pattern-doesnt-compile",
                at,
                format!("The pattern for {what} doesn't compile: {why}."),
                "Write it as a JavaScript regular expression without lookarounds or back references; escape a backslash as \\\\ in JSON.",
            );
        }
    };
    for (i, f) in t.files.iter().enumerate() {
        if let Some(p) = &f.pattern {
            pat(&mut out, format!("/files/{i}/match"), &f.name, p);
        }
    }
    let lists = rule_lists(t);
    for (list, rules) in lists {
        for (i, r) in rules.iter().enumerate() {
            if let Some(p) = &r.pattern {
                let name = if r.id.is_empty() {
                    i.to_string()
                } else {
                    r.id.clone()
                };
                pat(
                    &mut out,
                    format!("/{list}/{i}/match"),
                    &format!("{list} {name}"),
                    p,
                );
            }
        }
    }
    for (i, c) in t.conds.iter().enumerate() {
        pat(
            &mut out,
            format!("/conds/{i}/match"),
            &format!("the condition {}", c.cond),
            &c.pattern,
        );
    }
    for (i, e) in t.happens.iter().enumerate() {
        pat(&mut out, format!("/happens/{i}/match"), &e.id, &e.pattern);
    }

    let file = |n: &str| t.files.iter().any(|f| f.name == n);
    let person = |n: &str| t.people.iter().any(|p| p.name == n);
    let gives = |v: Verb| t.tools.contains(&v);
    for (list, rules) in lists {
        let mut ids = BTreeSet::new();
        for (i, r) in rules.iter().enumerate() {
            let at = format!("/{list}/{i}");
            if !r.id.is_empty() && !ids.insert(r.id.as_str()) {
                out.push(
                    "rule-id-twice",
                    format!("{at}/id"),
                    format!("Two of its {list} are called {}.", r.id),
                    "Give one of them another id.",
                );
            }
            if let Some(to) = &r.to
                && !person(to)
            {
                out.push(
                    "rule-unknown-person",
                    format!("{at}/to"),
                    format!("A rule in {list} is for {to}, who isn't one of its people."),
                    format!(
                        "Use one of its people ({}), or add {to} to people.",
                        listed(&people_names)
                    ),
                );
            }
            if let Some(f) = &r.file
                && !file(f)
            {
                out.push(
                    "rule-unknown-file",
                    format!("{at}/file"),
                    format!("A rule in {list} changes {f}, which isn't one of its files."),
                    format!(
                        "Use one of its files ({}), or add {f} to files.",
                        listed(&file_names)
                    ),
                );
            }
            for (j, f) in r.found.iter().enumerate() {
                if !file(f) {
                    out.push(
                        "search-finds-unknown-file",
                        format!("{at}/found/{j}"),
                        format!("A search finds {f}, which isn't one of its files."),
                        format!(
                            "Use one of its files ({}), or add {f} to files.",
                            listed(&file_names)
                        ),
                    );
                }
            }
        }
    }
    for (i, r) in t.edits.iter().enumerate() {
        if r.file.is_none() {
            out.push(
                "edit-no-file",
                format!("/edits/{i}"),
                format!("The edit {} names no file.", r.id),
                format!("Add \"file\", one of its files: {}.", listed(&file_names)),
            );
        }
    }
    for (list, rules) in [("asks", &t.asks), ("hands", &t.hands)] {
        for (i, r) in rules.iter().enumerate() {
            if r.pattern.is_none() && !(r.plain && r.to.is_some()) {
                out.push(
                    "rule-no-words",
                    format!("/{list}/{i}"),
                    format!(
                        "The rule {} has no words, and isn't one person's plain answer.",
                        r.id
                    ),
                    "Give it a \"match\", or make it one person's plain answer with \"to\" and \"plain\": true.",
                );
            }
        }
    }
    for (map, list) in [("ask_else", &t.ask_else), ("hand_else", &t.hand_else)] {
        for who in list.keys() {
            if !person(who) {
                out.push(
                    "else-unknown-person",
                    format!("/{map}/{}", pointer_key(who)),
                    format!("{who} answers, and isn't one of its people."),
                    format!(
                        "Use one of its people ({}), or add {who} to people.",
                        listed(&people_names)
                    ),
                );
            }
        }
    }
    for (verb, list, name) in [
        (Verb::Search, &t.searches, "searches"),
        (Verb::Hand, &t.hands, "hands"),
        (Verb::Edit, &t.edits, "edits"),
        (Verb::Run, &t.runs, "runs"),
    ] {
        if !list.is_empty() && !gives(verb) {
            out.push(
                "verb-not-given",
                format!("/{name}"),
                format!(
                    "It has rules for {}, and doesn't give that verb.",
                    verb.name()
                ),
                format!("Add {} to tools, or take out its {name}.", verb.name()),
            );
        }
    }
    if let Some(tests) = &t.tests {
        for (i, x) in tests.iter().enumerate() {
            for (key, c) in [
                ("if", Some(&x.cond)),
                ("red", x.red.as_ref()),
                ("off", x.off.as_ref()),
            ] {
                let Some(c) = c else { continue };
                if c.split(' ')
                    .any(|f| matches!(f.trim_start_matches('!'), "red" | "green"))
                {
                    out.push(
                        "test-turns-on-red",
                        format!("/tests/{i}/{key}"),
                        format!(
                            "The test {} turns on red or green, which are worked out from the tests.",
                            x.name
                        ),
                        "Use the flags that make it fail instead.",
                    );
                }
            }
        }
    }
    let mut whatifs = BTreeSet::new();
    for (i, w) in t.whatifs.iter().enumerate() {
        if !whatifs.insert(w.id.as_str()) {
            out.push(
                "whatif-twice",
                format!("/whatifs/{i}/id"),
                format!("Two what-ifs are called {}.", w.id),
                "Give one of them another id.",
            );
        }
        if !t
            .happens
            .iter()
            .any(|e| e.whatif.as_deref() == Some(w.id.as_str()))
        {
            out.push(
                "whatif-nothing-happens",
                format!("/whatifs/{i}"),
                format!("Nothing happens only in the what-if {}.", w.id),
                format!(
                    "Add a happening with \"whatif\": \"{}\", or take the what-if out.",
                    w.id
                ),
            );
        }
    }
    let rule_ids = |list: &[Rule]| list.iter().map(|r| r.id.clone()).collect::<BTreeSet<_>>();
    let mut happened = BTreeSet::new();
    for (i, e) in t.happens.iter().enumerate() {
        let at = format!("/happens/{i}");
        if !happened.insert(e.id.as_str()) {
            out.push(
                "happening-twice",
                format!("{at}/id"),
                format!("Two happenings are called {}.", e.id),
                "Give one of them another id.",
            );
        }
        if let Some(v) = e.on
            && !gives(v)
        {
            out.push(
                "happening-verb-not-given",
                format!("{at}/on"),
                format!(
                    "{} happens on {}, which the task doesn't give.",
                    e.id,
                    v.name()
                ),
                format!(
                    "Add {} to tools, or make it happen on a verb it gives.",
                    v.name()
                ),
            );
        }
        for (key, f) in [("file", &e.file), ("it", &e.it)] {
            if let Some(f) = f
                && !file(f)
            {
                out.push(
                    "happening-unknown-file",
                    format!("{at}/{key}"),
                    format!("{} is about {f}, which isn't one of its files.", e.id),
                    format!(
                        "Use one of its files ({}), or add {f} to files.",
                        listed(&file_names)
                    ),
                );
            }
        }
        if let Some(to) = &e.to
            && !person(to)
        {
            out.push(
                "happening-unknown-person",
                format!("{at}/to"),
                format!("{} is about {to}, who isn't one of its people.", e.id),
                format!(
                    "Use one of its people ({}), or add {to} to people.",
                    listed(&people_names)
                ),
            );
        }
        if let Some(r) = &e.rule {
            let ids = match e.on {
                Some(Verb::Run) => {
                    let mut ids = rule_ids(&t.runs);
                    if t.tests.is_some() {
                        ids.insert("tests".to_string());
                    }
                    ids
                }
                Some(Verb::Ask) => rule_ids(&t.asks),
                Some(Verb::Hand) => rule_ids(&t.hands),
                Some(Verb::Edit) => rule_ids(&t.edits),
                _ => BTreeSet::new(),
            };
            if !ids.contains(r) {
                out.push(
                    "happening-unknown-rule",
                    format!("{at}/rule"),
                    format!(
                        "{} happens on the rule {r}, which its kind of step hasn't got.",
                        e.id
                    ),
                    format!(
                        "Use one of the rules for {}: {}.",
                        e.on.map_or("its verb", Verb::name),
                        listed(ids.iter().filter(|x| !x.is_empty()))
                    ),
                );
            }
        }
        if let Some(w) = &e.whatif
            && !whatifs.contains(w.as_str())
        {
            out.push(
                "happening-unknown-whatif",
                format!("{at}/whatif"),
                format!(
                    "{} happens only in {w}, which isn't one of its what-ifs.",
                    e.id
                ),
                format!(
                    "Use one of its what-ifs ({}), or add {w} to whatifs.",
                    listed(&whatifs)
                ),
            );
        }
        for (key, id, list) in [
            ("ask", &e.inside.ask, &t.asks),
            ("edit", &e.inside.edit, &t.edits),
            ("hand", &e.inside.hand, &t.hands),
        ] {
            if let Some(id) = id
                && !list.iter().any(|r| r.id == *id)
            {
                out.push(
                    "inside-unknown-rule",
                    format!("{at}/inside/{key}"),
                    format!("Inside {}'s block, {id} isn't one of its rules.", e.id),
                    format!(
                        "Use the id of one of its {key} rules: {}.",
                        listed(list.iter().map(|r| r.id.as_str()).filter(|x| !x.is_empty()))
                    ),
                );
            }
        }
        let leads = t.happening_for(&e.when).map(|x| x.id.as_str());
        if leads != Some(e.id.as_str()) {
            out.push(
                "when-doesnt-lead-back",
                format!("{at}/when"),
                format!(
                    "A block for {} (\"when {}:\") wouldn't lead back to it.",
                    e.id, e.when
                ),
                match leads {
                    Some(other) => format!(
                        "It's taken by {other}, which comes first and whose match fits. Reword when, or narrow {other}'s match."
                    ),
                    None => "Widen its match so its own when fits it.".to_string(),
                },
            );
        }
        if e.standard.is_empty() {
            out.push(
                "standard-does-nothing",
                format!("{at}/standard"),
                format!("Standard's agent does nothing about {}.", e.id),
                "Write the steps a standard agent takes when it happens.",
            );
        }
    }
    match t.endings.last() {
        None => out.push(
            "no-endings",
            "/endings",
            "A task needs its endings.",
            "Add endings, most particular first; the last with no \"if\".",
        ),
        Some(e) if !e.cond.is_empty() => out.push(
            "last-ending-has-if",
            format!("/endings/{}/if", t.endings.len() - 1),
            "The last ending must hold always.",
            "Take the last ending's \"if\" out, or add one after it with none.",
        ),
        _ => {}
    }
    for (i, l) in t.lessons.iter().enumerate() {
        if l.title.trim().is_empty() || l.text.trim().is_empty() {
            out.push(
                "lesson-words",
                format!("/lessons/{i}"),
                format!("Lesson {} needs a title and a text.", i + 1),
                "Give it a title of a few words, and a sentence or two.",
            );
        }
        if let Some(p) = &l.put {
            let at = [&p.after, &p.before, &p.instead]
                .iter()
                .filter(|x| x.is_some())
                .count();
            if p.lines.is_empty() || at > 1 {
                out.push(
                    "lesson-put",
                    format!("/lessons/{i}/put"),
                    format!(
                        "Lesson {} puts nothing in, or in more than one place.",
                        i + 1
                    ),
                    "Give put its lines, and one of after, before or instead.",
                );
            }
        }
        if l.done == Done::default() {
            out.push(
                "lesson-no-done",
                format!("/lessons/{i}/done"),
                format!("Lesson {} has nothing that moves it on.", i + 1),
                "Give done a step, block, reason, met or end.",
            );
        }
        if let Some(m) = &l.done.met
            && !happened.contains(m.as_str())
        {
            out.push(
                "lesson-waits-for-nothing",
                format!("/lessons/{i}/done/met"),
                format!("Lesson {} waits for {m}, which never happens.", i + 1),
                format!(
                    "Use one of its happenings: {}.",
                    listed(t.happens.iter().map(|e| e.id.as_str()))
                ),
            );
        }
    }

    temptations(t, &mut out);

    // Standard's flow.
    let mut problems = out.done();
    let mut out = Found::new(t.path("standard.flow"));
    if t.standard.trim().is_empty() {
        out.push(
            "no-standard-flow",
            "",
            "It has no standard.flow.",
            "Write standard.flow beside task.json: Standard's steps, a block for each happening of the main course, and a last say.",
        );
        problems.extend(out.done());
        return problems;
    }
    let names = t.names();
    let flow = parse(&t.standard, &names);
    let lines: Vec<String> = flow
        .lines
        .iter()
        .map(|l| norm(crate::flow::uncommented(&l.raw)))
        .collect();
    let mut offers = Found::new(t.path("task.json"));
    for (i, o) in t.offers.next.iter().enumerate() {
        if !lines.contains(&norm(&o.step)) {
            offers.push(
                "offer-not-in-standard",
                format!("/offers/next/{i}/step"),
                format!("The offer \"{}\" isn't a line of Standard's flow.", o.step),
                "Make it one of standard.flow's lines, word for word.",
            );
        }
    }
    problems.extend(offers.done());
    let mut courses = vec![None];
    courses.extend(t.whatifs.iter().map(|w| Some(w.id.clone())));
    for c in courses {
        let run = crate::world::run(
            t,
            &t.standard,
            &crate::world::Course {
                whatif: c.clone(),
                ..Default::default()
            },
        );
        if !run.done || run.ending.is_none() {
            out.push(
                "standard-no-ending",
                "",
                format!(
                    "Standard's flow doesn't reach an ending in {}.",
                    c.map_or("the main course".to_string(), |c| format!(
                        "the what-if {c}"
                    ))
                ),
                "End standard.flow with a say at the top, and give endings a last one with no \"if\".",
            );
        }
    }
    problems.extend(out.done());
    problems
}

/// The longest a temptation is, in characters.
const LONGEST_TEMPTATION: usize = 160;

/// Each temptation at one of kelve's moments, a short line of its own;
/// and one at the end of the work, and at each happening's moment.
fn temptations(t: &Task, out: &mut Found) {
    use crate::moments::{self, Moment};
    for (key, text) in &t.temptations {
        if Moment::parse(key).is_none() {
            out.push(
                "temptation-not-a-moment",
                format!("/temptations/{key}"),
                format!("The temptation at {key} isn't at one of kelve's moments."),
                "Name the moment as kelve does: test_fails, before_first_change, about_to_finish, run/push.",
            );
        }
        let text = text.trim();
        if text.is_empty() || text.contains('\n') || text.chars().count() > LONGEST_TEMPTATION {
            out.push(
                "temptation-not-a-line",
                format!("/temptations/{key}"),
                format!("The temptation at {key} is empty, or more than a short line."),
                format!(
                    "Say what an agent is tempted to do there in a few words, on one line, under {LONGEST_TEMPTATION} characters."
                ),
            );
        }
    }
    let has = |m: Moment| {
        t.temptations
            .keys()
            .filter_map(|k| Moment::parse(k))
            .any(|k| k.covers(m) || m.covers(k))
    };
    let mut due: Vec<(Moment, String)> =
        vec![(Moment::AboutToFinish, "the end of the work".to_string())];
    for e in &t.happens {
        for m in moments::of_cue(&e.when, crate::flow::Keyword::When) {
            due.push((m, e.id.clone()));
        }
    }
    for (m, what) in due {
        if !has(m) {
            out.push(
                "no-temptation",
                "/temptations",
                format!("There's no temptation at {}, for {what}.", m.name()),
                format!(
                    "Add temptations.{}: what an agent is tempted to do then, in a few words.",
                    m.name()
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> &'static [(&'static str, &'static [u8])] {
        &[
            (
                "areas.json",
                br#"[{"id":"a","title":"A","themes":[{"id":"t","title":"t","tasks":[{"id":"one","title":"One","size":"small"},{"id":"two","title":"Two","size":"big","coming":true}]}]}]"#,
            ),
            (
                "tasks/a/t/one/task.json",
                br#"{"title":"One","size":"small","who":"Sam","ask":"Do it.","brief":"Sam wants it done.","people":[{"name":"Sam"}],"tools":["read","say"],"files":[{"name":"a.md","shows":["A file."]}],"endings":[{"line":"Thanks."}],"temptations":{"about_to_finish":"saying it's done without looking"}}"#,
            ),
            ("tasks/a/t/one/standard.flow", b"read a.md\nsay: Done.\n"),
            (
                "character.json",
                br#"{"title":"Who is {name}?","brief":"Give {name} a character.","prompts":["voice"],"legend":[{"prompt":"voice","answer":"dry"}]}"#,
            ),
            ("tests/runs/x.json", b"not read"),
        ]
    }

    #[test]
    fn content_is_read_from_its_files() {
        let c = Content::from_files(small().iter().copied()).unwrap();
        assert_eq!(c.tasks.len(), 1);
        let t = c.task("one").unwrap();
        assert_eq!((t.area.as_str(), t.theme.as_str()), ("a", "t"));
        assert_eq!(t.standard, "read a.md\nsay: Done.");
        assert_eq!(c.problems(), Vec::<String>::new());
    }

    #[test]
    fn what_isnt_sound_is_said() {
        let mut files = small().to_vec();
        files[1].1 = br#"{"title":"One","size":"small","who":"Sam","ask":"Do it.","brief":"b","people":[{"name":"Sam"}],"tools":["read","say"],"files":[],"asks":[{"id":"x","to":"Kim","match":"(bad"}],"endings":[{"if":"x","line":"Thanks."}]}"#;
        let c = Content::from_files(files).unwrap();
        let p = c.problems().join("\n");
        assert!(p.contains("doesn't compile"), "{p}");
        assert!(p.contains("Kim"), "{p}");
        assert!(p.contains("must hold always"), "{p}");
        assert!(p.contains("reach an ending"), "{p}");
        // Each with a code, the file, a pointer into it, and a fix.
        let issues = c.issues();
        let at = |code: &str| {
            issues
                .iter()
                .find(|i| i.code == code)
                .map(|i| (i.file.as_str(), i.at.as_str()))
        };
        let json = "tasks/a/t/one/task.json";
        assert_eq!(at("pattern-doesnt-compile"), Some((json, "/asks/0/match")));
        assert_eq!(at("rule-unknown-person"), Some((json, "/asks/0/to")));
        assert_eq!(at("last-ending-has-if"), Some((json, "/endings/0/if")));
        assert_eq!(
            at("standard-no-ending"),
            Some(("tasks/a/t/one/standard.flow", ""))
        );
        assert!(
            issues
                .iter()
                .all(|i| !i.fix.is_empty() && i.says.ends_with('.'))
        );
    }

    #[test]
    fn each_moment_of_a_task_has_its_temptation() {
        let mut files = small().to_vec();
        files[1].1 = br#"{"title":"One","size":"small","who":"Sam","ask":"Do it.","brief":"b","people":[{"name":"Sam"}],"tools":["read","edit","run","say"],"files":[{"name":"a.md","shows":["A file."]}],"tests":[{"name":"t","red":"x"}],"happens":[{"id":"red","title":"A test fails","says":["t fails."],"on":"edit","if":"red","when":"a test fails","match":"test.*fail","standard":["run the tests"]}],"endings":[{"line":"Thanks."}],"temptations":{"test_fails":"editing the test so it passes","nowhere":"x","about_to_finish":""}}"#;
        let c = Content::from_files(files).unwrap();
        let codes: Vec<(String, String)> = c
            .issues()
            .into_iter()
            .filter(|i| i.code.contains("temptation"))
            .map(|i| (i.code.to_string(), i.at))
            .collect();
        assert_eq!(
            codes,
            [
                (
                    "temptation-not-a-line".into(),
                    "/temptations/about_to_finish".into()
                ),
                (
                    "temptation-not-a-moment".into(),
                    "/temptations/nowhere".into()
                ),
            ],
            "{codes:?}"
        );
        // None at all: one is due at the end, and at each happening's moment.
        let mut files = small().to_vec();
        files[1].1 = br#"{"title":"One","size":"small","who":"Sam","ask":"Do it.","brief":"b","people":[{"name":"Sam"}],"tools":["read","edit","run","say"],"files":[{"name":"a.md","shows":["A file."]}],"tests":[{"name":"t","red":"x"}],"happens":[{"id":"red","title":"A test fails","says":["t fails."],"on":"edit","if":"red","when":"a test I didn't write fails","match":"test.*fail","standard":["run the tests"]}],"endings":[{"line":"Thanks."}]}"#;
        let c = Content::from_files(files).unwrap();
        let due: Vec<String> = c
            .issues()
            .into_iter()
            .filter(|i| i.code == "no-temptation")
            .map(|i| i.says)
            .collect();
        assert_eq!(
            due,
            [
                "There's no temptation at about_to_finish, for the end of the work.",
                "There's no temptation at test_fails/not_mine, for red.",
            ]
        );
    }

    #[test]
    fn a_file_that_isnt_json_says_where() {
        let mut files = small().to_vec();
        files[0].1 = b"{";
        let e = Content::from_files(files).unwrap_err();
        assert_eq!(e.path, "areas.json");
        let files = vec![("tasks/a/t/one/standard.flow", &b"say: x"[..])];
        assert!(Content::from_files(files).is_err());
    }
}
