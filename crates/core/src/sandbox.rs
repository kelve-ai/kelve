//! The sandbox as the web app shows it: its areas and their tasks, a task's
//! brief and legend and the file it opens with, the character's file as
//! the quarters open it ([`character`]), what the editor offers at
//! the caret ([`offer`], and under a session's line in the log,
//! [`offer_instead`]), the lines changed from the file a task opened with
//! ([`changed`]), and a flow beside Standard's ([`beside`]). The
//! shapes the sandbox's routes send are here, exported to TypeScript; a run
//! itself is [`crate::world`]'s.

mod beside;
mod offer;

pub use beside::{BesideLine, BesideRow, beside};
pub use offer::{offer, offer_instead};

use crate::character::fill;
use crate::flow::{Node, Verb, parse, uncommented};
use crate::task::{Character, Content, Size, Task};
use crate::world::{self, Course, Ended, Run, WhatIfRun};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// An area, its themes, and their tasks, made or only named.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AreaView {
    pub id: String,
    pub title: String,
    pub themes: Vec<ThemeView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeView {
    pub id: String,
    pub title: String,
    pub tasks: Vec<TaskItem>,
}

/// A task as the explorer lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskItem {
    pub id: String,
    pub title: String,
    pub size: Size,
    /// Its file's name: `your-first-flow.flow`.
    pub file: String,
    /// Only named: it can't be opened yet.
    pub coming: bool,
    /// Arrives when the person signs in.
    pub new: bool,
    /// Dot writes this one alone.
    pub alone: bool,
    /// A run of the person's reached its end.
    pub done: bool,
    /// The room the sandbox puts itself together as, for it.
    pub skin: Option<String>,
    /// What's going on in it, for finding it by its words: empty for one
    /// only named.
    pub brief: String,
}

/// A name and what it's called.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Named {
    pub id: String,
    pub title: String,
}

/// A task, as its page shows it: the brief and the legend, the file it
/// opens with, its lessons and its other courses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskView {
    pub id: String,
    /// The character's name.
    pub name: String,
    pub title: String,
    pub size: Size,
    pub file: String,
    pub area: Named,
    pub theme: Named,
    /// A file of prompts and answers, which doesn't run: the character's.
    pub keys: bool,
    /// Who asked, and what they said, word for word.
    pub who: String,
    pub ask: String,
    pub brief: String,
    pub people: Vec<PersonView>,
    /// The verbs it gives, each with an example from this task.
    pub tools: Vec<ToolView>,
    pub files: Vec<FileView>,
    /// The forms a block takes, each with an example.
    pub forms: Vec<FormView>,
    /// For the character's file: each prompt, and an answer for the legend.
    pub prompts: Vec<PromptView>,
    /// The file as it opens, new.
    pub start: String,
    /// The person's flow, as they left it: none until they've written one.
    pub flow: Option<String>,
    /// The agent's own flow, for a task it wrote alone.
    pub dot: Option<String>,
    /// For a task that teaches the language: its lessons, in order.
    pub lessons: Vec<LessonView>,
    pub whatifs: Vec<Named>,
    /// It has a flow of Standard's, to set one beside.
    pub standard: bool,
    pub alone: bool,
    pub skin: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonView {
    pub name: String,
    pub about: String,
    pub helper: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolView {
    pub verb: Verb,
    pub example: String,
    /// What it does, in a few words.
    pub means: String,
}

/// A lesson, as the page shows it over the file: what it is, the lines it
/// puts in when asked, and whether a run moves it on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LessonView {
    pub title: String,
    pub text: String,
    pub put: Option<crate::task::Put>,
    /// It's done by a run: the page offers Run beside it.
    pub run: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileView {
    pub name: String,
    /// The few lines an editor would show.
    pub lines: Vec<String>,
}

/// A form a block takes: what a click puts in the file, and an example.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FormView {
    pub put: String,
    pub example: String,
    /// What it does, in a few words.
    pub means: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PromptView {
    pub prompt: String,
    pub answer: String,
}

/// What the editor asks as the person pauses: the flow, and where the
/// caret is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct OfferIn {
    pub flow: String,
    /// The caret's line, from 1.
    pub line: u32,
    /// The caret's line up to the caret.
    pub before: String,
}

/// What's offered at the caret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OfferView {
    /// The letters to add after the caret, or nothing.
    pub offer: String,
}

/// A run asked for: the flow, the what-if it takes (none for the main
/// course), and the happenings left to Standard's way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct RunIn {
    pub flow: String,
    pub whatif: Option<String>,
    pub left: Vec<String>,
}

/// A run, and what comes with it: how the other courses go, once it hasn't
/// stopped; how many lessons are done; and how the person who asked
/// answered Standard's flow on the same course.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunView {
    pub run: Run,
    pub whatifs: Vec<WhatIfRun>,
    pub lessons: u32,
    pub standard: Option<Ended>,
    /// The lines changed from the file the task opened with, once a run in
    /// the main course has reached its end: there's something of theirs
    /// to learn from only when there are some.
    pub changed: Vec<u32>,
}

/// A flow as it stands, as the person writes it, and what its last run
/// showed, for the lessons.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct FlowIn {
    pub flow: String,
    /// The happenings the last run met, and whether it reached its end
    /// since the flow last changed.
    pub met: Vec<String>,
    pub ended: bool,
}

/// The lines of a flow as it stands changed from the file its task opened
/// with, marked as the person writes, and how many of the task's lessons
/// it has done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChangedView {
    /// From 1.
    pub changed: Vec<u32>,
    pub lessons: u32,
}

/// A flow and Standard's, lines matched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BesideView {
    pub rows: Vec<BesideRow>,
}

/// What's offered at the caret.
pub fn offer_view(t: &Task, ask: &OfferIn) -> OfferView {
    OfferView {
        offer: offer(t, &ask.flow, ask.line, &ask.before),
    }
}

/// The lines of a flow as it stands changed from the file its task opened
/// with, and how far into its lessons it has got, by the flow and what the
/// last run showed.
pub fn changed_view(t: &Task, ask: &FlowIn) -> ChangedView {
    let flow = parse(&ask.flow, &t.names());
    ChangedView {
        changed: changed(t, &ask.flow),
        lessons: count(world::lessons_shown(t, &flow, &ask.met, ask.ended)),
    }
}

/// The lines of a flow changed from the file its task opened with
/// (`learn::changed`), from 1.
pub fn changed(t: &Task, flow: &str) -> Vec<u32> {
    crate::learn::changed(&start(t, &t.title), flow)
}

/// A run of a flow, stopping where it has nothing, as the sandbox shows it:
/// with how the other courses go once it hasn't stopped, how many lessons
/// are done, and how the person who asked answered Standard's flow on the
/// same course once it's ended.
pub fn run_view(t: &Task, ask: &RunIn, run: Run) -> RunView {
    let flow = parse(&ask.flow, &t.names());
    let lessons = match ask.whatif {
        None => world::lessons_done(t, &flow, Some(&run)),
        Some(_) => world::lessons_done(t, &flow, None),
    };
    let whatifs = match run.stop {
        None => world::whatifs(t, &ask.flow),
        Some(_) => Vec::new(),
    };
    let standard = (run.ending.is_some() && !t.standard.is_empty())
        .then(|| world::run(t, &t.standard, &standard_course(ask)).ending)
        .flatten();
    let changed = if ask.whatif.is_none() && run.done && run.stop.is_none() {
        changed(t, &ask.flow)
    } else {
        Vec::new()
    };
    RunView {
        run,
        whatifs,
        lessons: count(lessons),
        standard,
        changed,
    }
}

/// The course a run asked for takes: its what-if, stopping where the flow
/// has nothing, but for what was left to Standard's way.
pub fn course(ask: &RunIn) -> Course {
    Course {
        whatif: ask.whatif.clone(),
        stop: true,
        left: ask.left.clone(),
    }
}

/// The same course for Standard's flow, which never stops.
fn standard_course(ask: &RunIn) -> Course {
    Course {
        whatif: ask.whatif.clone(),
        ..Course::default()
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Every area, its themes and their tasks, as the explorer lists them,
/// with those done.
pub fn areas(content: &Content, name: &str, done: &[String]) -> Vec<AreaView> {
    content
        .areas
        .iter()
        .map(|a| AreaView {
            id: a.id.clone(),
            title: a.title.clone(),
            themes: a
                .themes
                .iter()
                .map(|th| ThemeView {
                    id: th.id.clone(),
                    title: th.title.clone(),
                    tasks: th
                        .tasks
                        .iter()
                        .map(|l| {
                            let t = (!l.coming).then(|| content.task(&l.id)).flatten();
                            TaskItem {
                                id: l.id.clone(),
                                title: fill(&l.title, name),
                                size: l.size,
                                file: format!("{}.flow", l.id),
                                coming: t.is_none(),
                                new: l.new,
                                alone: t.is_some_and(|t| t.alone),
                                done: done.contains(&l.id),
                                skin: t.and_then(|t| t.skin.clone()),
                                brief: t.map(|t| fill(&t.brief, name)).unwrap_or_default(),
                            }
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

/// A task, as its page shows it.
pub fn task(content: &Content, t: &Task, name: &str) -> TaskView {
    let area = content.areas.iter().find(|a| a.id == t.area);
    let theme = area.and_then(|a| a.themes.iter().find(|x| x.id == t.theme));
    let named = |id: &str, title: Option<&str>| Named {
        id: id.to_string(),
        title: title.unwrap_or(id).to_string(),
    };
    let title = fill(&t.title, name);
    TaskView {
        id: t.id.clone(),
        name: name.to_string(),
        title: title.clone(),
        size: t.size,
        file: format!("{}.flow", t.id),
        area: named(&t.area, area.map(|a| a.title.as_str())),
        theme: named(&t.theme, theme.map(|x| x.title.as_str())),
        keys: false,
        who: t.who.clone(),
        ask: t.ask.clone(),
        brief: fill(&t.brief, name),
        people: t
            .people
            .iter()
            .map(|p| PersonView {
                name: p.name.clone(),
                about: p.about.clone(),
                helper: p.helper,
            })
            .collect(),
        tools: t
            .tools
            .iter()
            .map(|&verb| ToolView {
                verb,
                example: example(t, verb),
                means: means(verb).to_string(),
            })
            .collect(),
        files: t
            .files
            .iter()
            .map(|f| FileView {
                name: f.name.clone(),
                lines: f.lines.clone(),
            })
            .collect(),
        forms: forms(t),
        prompts: Vec::new(),
        start: start(t, &title),
        flow: None,
        dot: None,
        lessons: t
            .lessons
            .iter()
            .map(|l| LessonView {
                title: fill(&l.title, name),
                text: fill(&l.text, name),
                put: l.put.clone(),
                run: l.done.met.is_some() || l.done.end,
            })
            .collect(),
        whatifs: t
            .whatifs
            .iter()
            .map(|w| named(&w.id, Some(&w.title)))
            .collect(),
        standard: !t.standard.is_empty(),
        alone: t.alone,
        skin: t.skin.clone(),
    }
}

/// The character's file, as the quarters open it: its prompts, each
/// waiting for an answer, and an answer to each in the legend.
pub fn character(c: &Character, name: &str) -> TaskView {
    let title = fill(&c.title, name);
    let mut start = vec![format!("# {title} Answer any, skip any.")];
    start.extend(c.prompts.iter().map(|p| format!("{p}: ")));
    let none = || Named {
        id: String::new(),
        title: String::new(),
    };
    TaskView {
        id: CHARACTER.to_string(),
        name: name.to_string(),
        title,
        size: Size::Small,
        file: format!("{CHARACTER}.txt"),
        area: none(),
        theme: none(),
        keys: true,
        who: String::new(),
        ask: String::new(),
        brief: fill(&c.brief, name),
        people: Vec::new(),
        tools: Vec::new(),
        files: Vec::new(),
        forms: Vec::new(),
        prompts: c
            .legend
            .iter()
            .map(|p| PromptView {
                prompt: p.prompt.clone(),
                answer: p.answer.clone(),
            })
            .collect(),
        start: start.join("\n"),
        flow: None,
        dot: None,
        lessons: Vec::new(),
        whatifs: Vec::new(),
        standard: false,
        alone: false,
        skin: c.skin.clone(),
    }
}

/// The character's file's id, and its name: `character.txt`.
pub const CHARACTER: &str = "character";

/// The file a task opens with: its name and what was asked, as two short
/// comments, and a line to write on; or, for a task that teaches,
/// Standard's flow, to run and then make theirs.
fn start(t: &Task, title: &str) -> String {
    if !t.lessons.is_empty() {
        let body: Vec<&str> = t
            .standard
            .lines()
            .skip_while(|l| l.trim().is_empty() || l.trim_start().starts_with('#'))
            .collect();
        return format!("{}\n", body.join("\n").trim_end());
    }
    let lines = [
        format!("# {title}"),
        format!("# {}: \"{}\"", t.who, t.ask),
        String::new(),
        String::new(),
    ];
    lines.join("\n")
}

/// What a verb does, in a few words, for the legend.
fn means(verb: Verb) -> &'static str {
    match verb {
        Verb::Read => "opens a file",
        Verb::Search => "looks through every file",
        Verb::Edit => "changes a file",
        Verb::Run => "runs the tests, or tries it",
        Verb::Ask => "asks someone, and waits",
        Verb::Think => "a thought, kept",
        Verb::Plan => "a plan, written down",
        Verb::Hand => "gives work to a helper",
        Verb::Say => "what they hear, word for word",
    }
}

/// One example of a verb, from this task: Standard's own step with it where
/// there is one.
fn example(t: &Task, verb: Verb) -> String {
    let v = verb.name();
    let flow = parse(&t.standard, &t.names());
    let theirs = flow.tree.iter().find_map(|n| match n {
        Node::Step(s) => flow
            .line(s.line)
            .map(|l| uncommented(l.raw.trim()).trim().to_string())
            .filter(|raw| raw.starts_with(&format!("{v} ")) || raw.starts_with(&format!("{v}:"))),
        Node::Block(_) => None,
    });
    if let Some(line) = theirs {
        return line;
    }
    let file = t.files.first().map_or("main.rs", |f| f.name.as_str());
    match verb {
        Verb::Read => format!("read {file}"),
        Verb::Search => {
            let word: String = t
                .searches
                .first()
                .and_then(|r| r.pattern.as_deref())
                .and_then(|p| p.split('|').next())
                .unwrap_or("")
                .chars()
                .filter(|c| c.is_ascii_alphabetic() || *c == '_' || *c == ' ')
                .collect();
            format!(
                "search {}",
                if word.trim().is_empty() {
                    "total"
                } else {
                    word.trim()
                }
            )
        }
        Verb::Edit => {
            let f = t
                .edits
                .first()
                .and_then(|r| r.file.as_deref())
                .unwrap_or(file);
            format!("edit {f}: …")
        }
        Verb::Run => "run the tests".to_string(),
        Verb::Ask => format!("ask {}: …?", t.who),
        Verb::Think => "think: …".to_string(),
        Verb::Plan => "plan: …".to_string(),
        Verb::Hand => format!(
            "hand {}: …",
            t.helpers().next().map_or("helper-1", |p| p.name.as_str())
        ),
        Verb::Say => "say: Done.".to_string(),
    }
}

/// The forms a block takes, each with an example from this task.
fn forms(t: &Task) -> Vec<FormView> {
    let form = |put: &str, example: String, means: &str| FormView {
        put: put.to_string(),
        example,
        means: means.to_string(),
    };
    vec![
        form(
            "when ",
            format!(
                "when {}:",
                t.happens
                    .first()
                    .map_or("the tests fail", |e| e.when.as_str())
            ),
            "when that happens",
        ),
        form(
            "before saying done:",
            "before saying done:".to_string(),
            "before each step of a kind",
        ),
        form(
            "after every edit:",
            "after every edit:".to_string(),
            "after each step of a kind",
        ),
        form(
            "if ",
            if t.tests.is_some() {
                "if the tests pass:".to_string()
            } else {
                format!("if {} is away:", t.who)
            },
            "by how things stand",
        ),
        form("otherwise:", "otherwise:".to_string(), "if not"),
        form("# ", "# why".to_string(), "your reason, passed on"),
    ]
}
