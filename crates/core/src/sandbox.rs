//! The sandbox as the web app shows it: its areas and their tasks, a task's
//! brief and legend and the file it opens with, the character's file as
//! the quarters open it ([`character`]), what the editor offers at
//! the caret ([`offer`], and under a session's line in the log,
//! [`offer_instead`]), the lines changed from the file a task opened with
//! ([`changed`]), and a flow beside Standard Co.'s ([`beside`]). The
//! shapes the sandbox's routes send are here, exported to TypeScript; a run
//! itself is [`crate::world`]'s.

mod beside;
mod offer;

pub use beside::{BesideLine, BesideRow, beside};
pub use offer::{offer, offer_instead};

use std::collections::BTreeMap;

use crate::character::fill;
use crate::flow::{Node as Step, Verb, parse, uncommented};
use crate::task::{Character, Content, Size, Task};
use crate::tree::{Add, Node, Shown};
use crate::world::{self, Course, Run, WhatIfRun};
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
    /// It has a flow of Standard Co.'s, to set one beside.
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
/// course), and the happenings left to Standard Co.'s way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct RunIn {
    pub flow: String,
    pub whatif: Option<String>,
    pub left: Vec<String>,
}

/// A run, and what comes with it: how the other courses go, once it hasn't
/// stopped, and how many lessons are done. Nothing in it says whether the
/// flow did well.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunView {
    pub run: Run,
    pub whatifs: Vec<WhatIfRun>,
    pub lessons: u32,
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

/// A flow and Standard Co.'s, lines matched.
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
    crate::learn::changed(&start(t), flow)
}

/// A run of a flow, stopping where it has nothing, as the sandbox shows it:
/// with how the other courses go once it hasn't stopped, and how many
/// lessons are done.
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
    let changed = if ask.whatif.is_none() && run.done && run.stop.is_none() {
        changed(t, &ask.flow)
    } else {
        Vec::new()
    };
    RunView {
        run,
        whatifs,
        lessons: count(lessons),
        changed,
    }
}

/// The course a run asked for takes: its what-if, stopping where the flow
/// has nothing, but for what was left to Standard Co.'s way.
pub fn course(ask: &RunIn) -> Course {
    Course {
        whatif: ask.whatif.clone(),
        stop: true,
        left: ask.left.clone(),
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The sandbox's tree as the explorer lists it, by area: each folder at
/// the top is an area, and each folder in it a theme, holding every task in
/// it however deep; what's directly in an area is a theme with no title.
/// Tasks at the top, in no folder, are an area of their own. Nothing in it
/// says which are done.
pub fn areas(tree: &[Shown], tasks: &BTreeMap<String, Task>, name: &str) -> Vec<AreaView> {
    let item = |n: &Shown| -> Option<TaskItem> {
        let t = tasks.get(n.task.as_deref()?)?;
        Some(TaskItem {
            id: t.id.clone(),
            title: fill(&t.title, name),
            size: t.size,
            file: format!("{}.flow", n.name),
            coming: false,
            new: false,
            alone: t.alone,
            skin: t.skin.clone(),
            brief: fill(&t.brief, name),
        })
    };
    fn every<'a>(n: &'a Shown, out: &mut Vec<&'a Shown>) {
        for k in &n.kids {
            if k.task.is_some() {
                out.push(k);
            } else {
                every(k, out);
            }
        }
    }
    let mut out = Vec::new();
    let loose: Vec<TaskItem> = tree
        .iter()
        .filter(|n| n.task.is_some())
        .filter_map(item)
        .collect();
    for folder in tree.iter().filter(|n| n.task.is_none()) {
        let mut themes = Vec::new();
        let here: Vec<TaskItem> = folder
            .kids
            .iter()
            .filter(|n| n.task.is_some())
            .filter_map(item)
            .collect();
        if !here.is_empty() {
            themes.push(ThemeView {
                id: String::new(),
                title: String::new(),
                tasks: here,
            });
        }
        for sub in folder.kids.iter().filter(|n| n.task.is_none()) {
            let mut all = Vec::new();
            every(sub, &mut all);
            themes.push(ThemeView {
                id: sub.id.to_string(),
                title: sub.name.clone(),
                tasks: all.into_iter().filter_map(item).collect(),
            });
        }
        out.push(AreaView {
            id: folder.id.to_string(),
            title: folder.name.clone(),
            themes,
        });
    }
    if !loose.is_empty() {
        out.push(AreaView {
            id: String::new(),
            title: "Not in a folder".to_string(),
            themes: vec![ThemeView {
                id: String::new(),
                title: String::new(),
                tasks: loose,
            }],
        });
    }
    out
}

/// Where a task is in the tree, as its page shows it: its area and theme
/// (the folders it's in, outermost first, as `areas` has them), and its
/// file's name.
pub fn place(tree: &[Shown], task: &str) -> Option<(Named, Named, String)> {
    fn find<'a>(nodes: &'a [Shown], task: &str, path: &mut Vec<&'a Shown>) -> Option<&'a Shown> {
        for n in nodes {
            if n.task.as_deref() == Some(task) {
                return Some(n);
            }
            if n.task.is_none() {
                path.push(n);
                if let Some(found) = find(&n.kids, task, path) {
                    return Some(found);
                }
                path.pop();
            }
        }
        None
    }
    let mut path = Vec::new();
    let node = find(tree, task, &mut path)?;
    let named = |n: Option<&&Shown>| Named {
        id: n.map_or(String::new(), |n| n.id.to_string()),
        title: n.map_or(String::new(), |n| n.name.clone()),
    };
    let area = match path.first() {
        Some(_) => named(path.first()),
        None => Named {
            id: String::new(),
            title: "Not in a folder".to_string(),
        },
    };
    Some((area, named(path.get(1)), format!("{}.flow", node.name)))
}

/// kelve's own tasks as the tree first has them, before the person moves
/// anything: for the example, which has no store.
pub fn first_tree(content: &Content) -> Vec<Shown> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut folders: BTreeMap<String, i64> = BTreeMap::new();
    for add in crate::tree::to_add(&[], content) {
        let id = i64::try_from(nodes.len()).unwrap_or(i64::MAX) + 1;
        let (parent, name, task, builtin) = match add {
            Add::Folder { path, parent, name } => {
                folders.insert(path.clone(), id);
                (
                    parent.and_then(|p| folders.get(&p).copied()),
                    name,
                    None,
                    Some(path),
                )
            }
            Add::Task { task, folder, name } => {
                (folders.get(&folder).copied(), name, Some(task), None)
            }
        };
        let place = crate::tree::next_place(&nodes, parent);
        nodes.push(Node {
            id,
            parent,
            place,
            name,
            task,
            builtin,
        });
    }
    crate::tree::shown(&nodes, &|id| content.task(id).map(|t| t.title.clone()))
}

/// A task, as its page shows it.
pub fn task(t: &Task, name: &str, tree: &[Shown]) -> TaskView {
    let named = |n: Option<&String>| Named {
        id: n.map_or(String::new(), |n| crate::task::slug(n)),
        title: n.cloned().unwrap_or_default(),
    };
    let (area, theme, file) = place(tree, &t.id).unwrap_or_else(|| {
        (
            named(t.folder.first()),
            named(t.folder.get(1)),
            format!("{}.flow", t.id),
        )
    });
    let title = fill(&t.title, name);
    TaskView {
        id: t.id.clone(),
        name: name.to_string(),
        title: title.clone(),
        size: t.size,
        file,
        area,
        theme,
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
        start: start(t),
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
            .map(|w| Named {
                id: w.id.clone(),
                title: w.title.clone(),
            })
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

/// The file a task opens with: its starting flow, Standard Co.'s, to make
/// theirs, without the comments at its head.
fn start(t: &Task) -> String {
    let body: Vec<&str> = t
        .standard
        .lines()
        .skip_while(|l| l.trim().is_empty() || l.trim_start().starts_with('#'))
        .collect();
    let body = body.join("\n");
    let body = body.trim_end();
    if body.is_empty() {
        String::new()
    } else {
        format!("{body}\n")
    }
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

/// One example of a verb, from this task: Standard Co.'s own step with it where
/// there is one.
fn example(t: &Task, verb: Verb) -> String {
    let v = verb.name();
    let flow = parse(&t.standard, &t.names());
    let theirs = flow.tree.iter().find_map(|n| match n {
        Step::Step(s) => flow
            .line(s.line)
            .map(|l| uncommented(l.raw.trim()).trim().to_string())
            .filter(|raw| raw.starts_with(&format!("{v} ")) || raw.starts_with(&format!("{v}:"))),
        Step::Block(_) => None,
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
            t.helpers().next().map_or("a helper", |p| p.name.as_str())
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
    let mut out = vec![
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
    ];
    if t.tools.contains(&Verb::Hand) {
        out.extend([
            form(
                "at once:",
                "at once:".to_string(),
                "work handed off together",
            ),
            form(
                "when a helper reports back:",
                "when a helper reports back:".to_string(),
                "as each helper reports back",
            ),
        ]);
    }
    out
}
