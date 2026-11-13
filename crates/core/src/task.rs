//! The sandbox's content as data: areas, tasks and episodes, read from the
//! files in `content/`, and the checks that keep every task sound.
//!
//! A task is a folder, `content/tasks/<area>/<theme>/<task>/`, with
//! `task.json` (what the person sees of it, and what its world does) and
//! `standard.flow` (Standard's flow, written in the flow language, so it
//! runs in the same world and is compared as text). `content/areas.json`
//! lists the areas, their themes and their tasks in order, made or only
//! named. `docs/tasks.md` is the format for people writing them.
//!
//! Nothing here reads a file: [`Content::from_files`] takes each file's path
//! within `content/` and its bytes, so the server can build them into the
//! binary.

use crate::flow::{Names, Verb, norm, parse, pattern};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub use episode::{Beat, Cast, End, Episode, Listed as ListedEpisode, Speaks, Told};

/// How big a task is: a few lines, a page, or a long job in stages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Size {
    Small,
    Medium,
    Big,
}

/// What kind of file a task is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// A flow, which runs.
    #[default]
    Flow,
    /// Prompts and answers, which don't ("Who is Dot?").
    Keys,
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
}

/// A prompt in a file of them, with an answer for the legend.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prompt {
    pub prompt: String,
    pub answer: String,
}

/// A stage of a task that teaches the language: the comments it adds to the
/// file, and what moves it on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub comments: Vec<String>,
    pub done: Done,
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
    #[serde(default)]
    pub mode: Mode,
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
    /// A file of prompts: the prompts, and an answer to each for the legend.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prompts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub legend: Vec<Prompt>,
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
        Names::new(&files, &people, tools, self.mode == Mode::Keys)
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
    /// Every episode, made or only named, in order.
    pub listed_episodes: Vec<ListedEpisode>,
    pub episodes: Vec<Episode>,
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
        let mut episodes: Vec<(String, Episode)> = Vec::new();
        for (path, bytes) in files {
            let path = path.trim_start_matches("./").replace('\\', "/");
            let parts: Vec<&str> = path.split('/').collect();
            match parts.as_slice() {
                ["areas.json"] => content.areas = json(&path, bytes)?,
                ["episodes.json"] => content.listed_episodes = json(&path, bytes)?,
                ["episodes", id, "episode.json"] => {
                    let mut e: Episode = json(&path, bytes)?;
                    e.id = (*id).to_string();
                    episodes.push(((*id).to_string(), e));
                }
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
        content.episodes = episodes.into_iter().map(|(_, e)| e).collect();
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
        let order: Vec<String> = content
            .listed_episodes
            .iter()
            .map(|e| e.id.clone())
            .collect();
        content.episodes.sort_by_key(|e| {
            (
                order.iter().position(|x| *x == e.id).unwrap_or(usize::MAX),
                e.id.clone(),
            )
        });
        Ok(content)
    }

    /// A task by its id.
    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    /// An episode by its id.
    pub fn episode(&self, id: &str) -> Option<&Episode> {
        self.episodes.iter().find(|e| e.id == id)
    }

    /// Everything that isn't sound, each said in a sentence: none for
    /// content that is.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for a in &self.areas {
            for th in &a.themes {
                for l in &th.tasks {
                    if !seen.insert(l.id.clone()) {
                        out.push(format!(
                            "Two tasks are called {}: a task's id is its own.",
                            l.id
                        ));
                    }
                    let made = self.tasks.iter().find(|t| t.id == l.id);
                    match (made, l.coming) {
                        (Some(_), true) => {
                            out.push(format!("{} is made, so it isn't coming.", l.id))
                        }
                        (None, false) => out.push(format!(
                            "{} is listed, and has no folder in tasks/{}/{}/.",
                            l.id, a.id, th.id
                        )),
                        (Some(t), false) => {
                            if t.area != a.id || t.theme != th.id {
                                out.push(format!(
                                    "{} is in tasks/{}/{}/, and listed under {}/{}.",
                                    t.id, t.area, t.theme, a.id, th.id
                                ));
                            }
                            if t.title != l.title || t.size != l.size {
                                out.push(format!(
                                    "{}'s title or size differs from areas.json.",
                                    t.id
                                ));
                            }
                        }
                        (None, true) => {}
                    }
                }
            }
        }
        for t in &self.tasks {
            if !seen.contains(&t.id) {
                out.push(format!("{} has a folder and isn't in areas.json.", t.id));
            }
            out.extend(check(t).into_iter().map(|p| format!("{}: {p}", t.id)));
        }
        for l in &self.listed_episodes {
            match (self.episode(&l.id), l.coming) {
                (Some(_), true) => {
                    out.push(format!("The episode {} is made, so it isn't coming.", l.id))
                }
                (None, false) => out.push(format!(
                    "The episode {} is listed, and has no episode.json.",
                    l.id
                )),
                _ => {}
            }
        }
        for e in &self.episodes {
            if !self.listed_episodes.iter().any(|l| l.id == e.id) {
                out.push(format!("The episode {} isn't in episodes.json.", e.id));
            }
            out.extend(e.problems().into_iter().map(|p| format!("{}: {p}", e.id)));
        }
        out
    }
}

/// Everything about one task that isn't sound: every rule's references
/// exist, every pattern compiles, every happening's `when` leads back to
/// it, and Standard's flow runs through every course to an ending.
pub fn check(t: &Task) -> Vec<String> {
    let mut out = Vec::new();
    if t.title.trim().is_empty() || t.brief.trim().is_empty() {
        out.push("A task needs a title and a brief.".to_string());
    }
    if t.mode == Mode::Keys {
        if t.prompts.is_empty() {
            out.push("A file of prompts needs prompts.".to_string());
        }
        for l in &t.legend {
            if !t.prompts.contains(&l.prompt) {
                out.push(format!(
                    "The legend's {} isn't one of the prompts.",
                    l.prompt
                ));
            }
        }
        return out;
    }
    if t.who.is_empty() || t.ask.is_empty() {
        out.push("A task needs who asked, and what they asked.".to_string());
    }
    if t.person(&t.who).is_none() {
        out.push(format!("{}, who asked, isn't one of its people.", t.who));
    }
    if t.tools.is_empty() {
        out.push("A task needs the verbs it gives.".to_string());
    }
    let mut names = BTreeSet::new();
    for f in &t.files {
        if !names.insert(f.name.to_lowercase()) {
            out.push(format!("Two files are called {}.", f.name));
        }
    }
    let mut people = BTreeSet::new();
    for p in &t.people {
        if !people.insert(p.name.to_lowercase()) {
            out.push(format!("Two people are called {}.", p.name));
        }
    }
    let mut pat = |what: &str, p: &str| {
        if let Some(why) = pattern::problem(p) {
            out.push(format!("The pattern for {what} doesn't compile: {why}."));
        }
    };
    for f in &t.files {
        if let Some(p) = &f.pattern {
            pat(&f.name, p);
        }
    }
    let lists: [(&str, &[Rule]); 7] = [
        ("searches", &t.searches),
        ("asks", &t.asks),
        ("hands", &t.hands),
        ("says", &t.says),
        ("thinks", &t.thinks),
        ("edits", &t.edits),
        ("runs", &t.runs),
    ];
    for (list, rules) in lists {
        for (i, r) in rules.iter().enumerate() {
            if let Some(p) = &r.pattern {
                pat(
                    &format!(
                        "{list} {}",
                        if r.id.is_empty() {
                            i.to_string()
                        } else {
                            r.id.clone()
                        }
                    ),
                    p,
                );
            }
        }
    }
    for c in &t.conds {
        pat(&format!("the condition {}", c.cond), &c.pattern);
    }
    for e in &t.happens {
        pat(&e.id, &e.pattern);
    }

    let file = |n: &str| t.files.iter().any(|f| f.name == n);
    let person = |n: &str| t.people.iter().any(|p| p.name == n);
    let gives = |v: Verb| t.tools.contains(&v);
    for (list, rules) in lists {
        let mut ids = BTreeSet::new();
        for r in rules {
            if !r.id.is_empty() && !ids.insert(r.id.as_str()) {
                out.push(format!("Two of its {list} are called {}.", r.id));
            }
            if let Some(to) = &r.to
                && !person(to)
            {
                out.push(format!(
                    "A rule in {list} is for {to}, who isn't one of its people."
                ));
            }
            if let Some(f) = &r.file
                && !file(f)
            {
                out.push(format!(
                    "A rule in {list} changes {f}, which isn't one of its files."
                ));
            }
            for f in &r.found {
                if !file(f) {
                    out.push(format!("A search finds {f}, which isn't one of its files."));
                }
            }
        }
    }
    for r in &t.edits {
        if r.file.is_none() {
            out.push(format!("The edit {} names no file.", r.id));
        }
    }
    for r in t.asks.iter().chain(&t.hands) {
        if r.pattern.is_none() && !(r.plain && r.to.is_some()) {
            out.push(format!(
                "The rule {} has no words, and isn't one person's plain answer.",
                r.id
            ));
        }
    }
    for who in t.ask_else.keys().chain(t.hand_else.keys()) {
        if !person(who) {
            out.push(format!("{who} answers, and isn't one of its people."));
        }
    }
    for (verb, list) in [
        (Verb::Search, &t.searches),
        (Verb::Hand, &t.hands),
        (Verb::Edit, &t.edits),
        (Verb::Run, &t.runs),
    ] {
        if !list.is_empty() && !gives(verb) {
            out.push(format!(
                "It has rules for {}, and doesn't give that verb.",
                verb.name()
            ));
        }
    }
    if let Some(tests) = &t.tests {
        for x in tests {
            for c in [Some(&x.cond), x.red.as_ref(), x.off.as_ref()]
                .into_iter()
                .flatten()
            {
                if c.split(' ')
                    .any(|f| matches!(f.trim_start_matches('!'), "red" | "green"))
                {
                    out.push(format!(
                        "The test {} turns on red or green, which are worked out from the tests.",
                        x.name
                    ));
                }
            }
        }
    }
    let mut whatifs = BTreeSet::new();
    for w in &t.whatifs {
        if !whatifs.insert(w.id.as_str()) {
            out.push(format!("Two what-ifs are called {}.", w.id));
        }
        if !t
            .happens
            .iter()
            .any(|e| e.whatif.as_deref() == Some(w.id.as_str()))
        {
            out.push(format!("Nothing happens only in the what-if {}.", w.id));
        }
    }
    let rule_ids = |list: &[Rule]| list.iter().map(|r| r.id.clone()).collect::<BTreeSet<_>>();
    let mut happened = BTreeSet::new();
    for e in &t.happens {
        if !happened.insert(e.id.as_str()) {
            out.push(format!("Two happenings are called {}.", e.id));
        }
        if let Some(v) = e.on
            && !gives(v)
        {
            out.push(format!(
                "{} happens on {}, which the task doesn't give.",
                e.id,
                v.name()
            ));
        }
        for f in [&e.file, &e.it].into_iter().flatten() {
            if !file(f) {
                out.push(format!(
                    "{} is about {f}, which isn't one of its files.",
                    e.id
                ));
            }
        }
        if let Some(to) = &e.to
            && !person(to)
        {
            out.push(format!(
                "{} is about {to}, who isn't one of its people.",
                e.id
            ));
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
                out.push(format!(
                    "{} happens on the rule {r}, which its kind of step hasn't got.",
                    e.id
                ));
            }
        }
        if let Some(w) = &e.whatif
            && !whatifs.contains(w.as_str())
        {
            out.push(format!(
                "{} happens only in {w}, which isn't one of its what-ifs.",
                e.id
            ));
        }
        for (id, list) in [
            (&e.inside.ask, &t.asks),
            (&e.inside.edit, &t.edits),
            (&e.inside.hand, &t.hands),
        ] {
            if let Some(id) = id
                && !list.iter().any(|r| r.id == *id)
            {
                out.push(format!(
                    "Inside {}'s block, {id} isn't one of its rules.",
                    e.id
                ));
            }
        }
        if t.happening_for(&e.when).map(|x| x.id.as_str()) != Some(e.id.as_str()) {
            out.push(format!(
                "A block for {} (\"when {}:\") wouldn't lead back to it.",
                e.id, e.when
            ));
        }
        if e.standard.is_empty() {
            out.push(format!("Standard's agent does nothing about {}.", e.id));
        }
    }
    match t.endings.last() {
        None => out.push("A task needs its endings.".to_string()),
        Some(e) if !e.cond.is_empty() => out.push("The last ending must hold always.".to_string()),
        _ => {}
    }

    // Standard's flow.
    if t.standard.trim().is_empty() {
        out.push("It has no standard.flow.".to_string());
        return out;
    }
    let names = t.names();
    let flow = parse(&t.standard, &names);
    let lines: Vec<String> = flow
        .lines
        .iter()
        .map(|l| norm(crate::flow::uncommented(&l.raw)))
        .collect();
    for o in &t.offers.next {
        if !lines.contains(&norm(&o.step)) {
            out.push(format!(
                "The offer \"{}\" isn't a line of Standard's flow.",
                o.step
            ));
        }
    }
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
            out.push(format!(
                "Standard's flow doesn't reach an ending in {}.",
                c.map_or("the main course".to_string(), |c| format!(
                    "the what-if {c}"
                ))
            ));
        }
    }
    for (i, l) in t.lessons.iter().enumerate() {
        if l.comments.is_empty() || l.comments.iter().any(|c| !c.starts_with('#')) {
            out.push(format!(
                "Lesson {} needs comments, each starting with #.",
                i + 1
            ));
        }
        if l.done == Done::default() {
            out.push(format!("Lesson {} has nothing that moves it on.", i + 1));
        }
        if let Some(m) = &l.done.met
            && !happened.contains(m.as_str())
        {
            out.push(format!(
                "Lesson {} waits for {m}, which never happens.",
                i + 1
            ));
        }
    }
    out
}

mod episode;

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
                br#"{"title":"One","size":"small","who":"Sam","ask":"Do it.","brief":"Sam wants it done.","people":[{"name":"Sam"}],"tools":["read","say"],"files":[{"name":"a.md","shows":["A file."]}],"endings":[{"line":"Thanks."}]}"#,
            ),
            ("tasks/a/t/one/standard.flow", b"read a.md\nsay: Done.\n"),
            ("episodes.json", b"[]"),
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
