//! Where the person's flow parted from Standard's on the same task: found in
//! code, by running both in the task's world and comparing what happened,
//! before kelve's model writes a line from each (`learn` job,
//! `core::instructions`).
//!
//! Three kinds of parting:
//!
//! - **At a happening**: their block for it against Standard's, when the
//!   steps differ. One left to Standard's way is no parting: leaving
//!   something out is never read as a wish.
//! - **In a stretch of the work**: before the first edit, before the first
//!   run, before saying it's done, and the last `say` itself. The steps
//!   theirs has in a stretch that Standard's hasn't: actions by their kind
//!   (what they read, edited or ran), and what they said, asked and
//!   thought, word for word.
//! - **A block for what didn't happen**: a `when` block of theirs that
//!   never ran in the run, for something the task never brought up there
//!   or that they foresaw on their own. It is still what they want then,
//!   in their own words, against nothing of Standard's.
//! - Steps Standard's has that theirs hasn't are never a parting, and nor
//!   is a block of theirs that only leaves some of Standard's steps out.
//!
//! A parting whose steps Standard's run has too, only in another stretch,
//! is only order, and is marked so (`order`): it's never sent as a wish.
//! Nothing is learnt from a run that didn't reach its end. No IO, and
//! nothing panics on bad input.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::flow::{Flow, Keyword, LineKind, Node, Verb, norm, parse, uncommented};
use crate::line::{self, Context, Line, Parts};
use crate::task::Task;
use crate::world::{self, By, Course, Event, Handled, How, Run, What};

/// Where in the work a parting is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum At {
    /// Something happened.
    Happening { id: String, title: String },
    /// A stretch of the work.
    Stretch { stretch: Stretch },
    /// A `when` block of theirs for something that didn't happen in the
    /// run.
    Unmet { condition: String },
}

/// A stretch of the work, named by what ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stretch {
    BeforeEdit,
    BeforeRun,
    BeforeDone,
    /// The last `say`: handing the work back.
    Done,
    /// After the last of the stretches both runs have.
    Later,
}

impl Stretch {
    /// In words: the cue a parting in it has.
    pub fn said(self) -> &'static str {
        match self {
            Stretch::BeforeEdit => "before the first change to a file",
            Stretch::BeforeRun => "before the first time anything is run",
            Stretch::BeforeDone => "before saying the work is done",
            Stretch::Done => "saying the work is done, to the person who asked",
            Stretch::Later => "later in the work",
        }
    }
}

/// One of their steps in a parting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub line: u32,
    pub verb: Verb,
    /// As written, without its comment.
    pub text: String,
}

/// Where their run parted from Standard's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parting {
    /// From 1, in the order found.
    pub number: usize,
    pub at: At,
    /// What the agent could see then: the happening as their flow names it,
    /// or the stretch.
    pub cue: String,
    /// What came back just then, for a happening.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub seen: String,
    /// What their flow did there.
    pub theirs: Vec<Step>,
    /// What Standard's did there, as written.
    pub standard: Vec<String>,
    /// Their reasons, word for word: comments, and "because", "so that" and
    /// "in case".
    #[serde(default)]
    pub reason: Vec<String>,
    /// The lines of their flow, from 1.
    pub lines: Vec<u32>,
    /// Those lines as they wrote them: the words a line keeps (`said`).
    pub said: Vec<String>,
    /// Only order: Standard's run has these steps too, elsewhere.
    #[serde(default)]
    pub order: bool,
}

/// What comparing two runs found.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub theirs: Run,
    pub standard: Run,
    pub partings: Vec<Parting>,
}

/// Their flow's partings from Standard's on a task, in one course. None
/// when their run didn't reach its end, or stopped on something it had no
/// block for: nothing is learnt from it.
pub fn partings(task: &Task, flow: &str, course: &Course) -> Option<Found> {
    let names = task.names();
    let theirs_flow = parse(flow, &names);
    let theirs = world::run_parsed(task, &theirs_flow, course);
    if !theirs.done || theirs.stop.is_some() {
        return None;
    }
    let std_course = Course {
        whatif: course.whatif.clone(),
        stop: false,
        left: Vec::new(),
    };
    let standard_flow = parse(&task.standard, &names);
    let standard = world::run_parsed(task, &standard_flow, &std_course);
    let mut out: Vec<Parting> = Vec::new();
    at_happenings(task, &theirs_flow, &theirs, &standard, &mut out);
    in_stretches(task, &theirs_flow, &theirs, &standard, &mut out);
    unmet(task, &theirs_flow, &theirs, &mut out);
    for (i, p) in out.iter_mut().enumerate() {
        p.number = i + 1;
    }
    Some(Found {
        theirs,
        standard,
        partings: out,
    })
}

/// A step event, and whether it's in a happening's block.
struct Seen<'r> {
    event: &'r Event,
    /// The happening whose block it's in.
    happening: Option<&'r str>,
}

/// Every step in a run, by whom, with the happening it's in.
fn steps(run: &Run) -> Vec<Seen<'_>> {
    let mut within: Vec<(u32, Option<&str>)> = Vec::new();
    let mut out = Vec::new();
    for e in &run.events {
        while within.last().is_some_and(|(d, _)| *d >= e.depth) {
            within.pop();
        }
        match &e.what {
            What::Happening { id, .. } => within.push((e.depth, Some(id.as_str()))),
            What::Hook { .. } => within.push((e.depth, None)),
            What::Step { .. } => out.push(Seen {
                event: e,
                happening: within.iter().rev().find_map(|(_, h)| *h),
            }),
            What::Reply { .. } => {}
        }
    }
    out
}

/// A step's text, as it's compared: small letters, spaces made one.
fn key_text(text: &str) -> String {
    norm(text).to_lowercase()
}

/// What kind of step it is, as two runs are compared: what was read,
/// edited, run or searched for; and what was said, asked or thought, word
/// for word.
fn kind(e: &Event) -> String {
    let What::Step {
        verb,
        text,
        file,
        who,
        rule,
        ..
    } = &e.what
    else {
        return String::new();
    };
    let on = match verb {
        Verb::Say | Verb::Ask | Verb::Think | Verb::Plan | Verb::Hand => key_text(text),
        Verb::Search => key_text(text),
        _ => rule
            .clone()
            .or_else(|| file.clone())
            .or_else(|| who.clone())
            .unwrap_or_else(|| key_text(text)),
    };
    format!("{}:{on}", verb.name())
}

fn verb_of(e: &Event) -> Option<Verb> {
    match &e.what {
        What::Step { verb, .. } => Some(*verb),
        _ => None,
    }
}

fn text_of(e: &Event) -> String {
    match &e.what {
        What::Step { text, .. } => text.clone(),
        _ => String::new(),
    }
}

/// Their reasons on a line, and on comments on lines of their own just
/// above it.
fn reasons(task: &Task, flow: &Flow, line: u32, out: &mut Vec<String>) {
    let mut above = Vec::new();
    let mut n = line.saturating_sub(1);
    while n >= 1 {
        match flow.line(n) {
            Some(l) if l.kind == LineKind::Note && !l.note.trim().is_empty() => {
                if !kelves(task, &l.note) {
                    above.push(l.note.trim().to_string());
                }
            }
            _ => break,
        }
        n -= 1;
    }
    above.reverse();
    out.extend(above);
    if let Some(l) = flow.line(line) {
        for r in [&l.note, &l.reason] {
            if !r.trim().is_empty() {
                out.push(r.trim().to_string());
            }
        }
    }
}

/// Whether a comment is kelve's own, not the person's: one the task's file
/// opens with (its title and what was asked) or one of its lessons.
fn kelves(task: &Task, note: &str) -> bool {
    let bare = |c: &str| c.trim().trim_start_matches('#').trim().to_string();
    let note = bare(note);
    note == task.title
        || note == format!("{}: \"{}\"", task.who, task.ask)
        || task
            .lessons
            .iter()
            .flat_map(|l| &l.comments)
            .any(|c| bare(c) == note)
}

fn written(flow: &Flow, line: u32) -> String {
    flow.line(line)
        .map_or(String::new(), |l| l.raw.trim().to_string())
}

/// At each happening their block ran for: their steps against Standard's.
fn at_happenings(task: &Task, flow: &Flow, theirs: &Run, standard: &Run, out: &mut Vec<Parting>) {
    let mine = steps(theirs);
    let std_steps = steps(standard);
    let mut done: Vec<&str> = Vec::new();
    for e in &theirs.events {
        let What::Happening {
            id,
            title,
            says,
            how,
            ..
        } = &e.what
        else {
            continue;
        };
        if *how != How::Flow || done.contains(&id.as_str()) {
            continue;
        }
        done.push(id);
        let Some(Handled::Flow(head)) = theirs.handled.get(id) else {
            continue;
        };
        let their_steps: Vec<&Event> = mine
            .iter()
            .filter(|s| s.happening == Some(id.as_str()))
            .filter(|s| matches!(&s.event.what, What::Step { by: By::You, .. }))
            .map(|s| s.event)
            .collect();
        let standard_steps: Vec<String> = match standard.handled.get(id) {
            Some(_) => std_steps
                .iter()
                .filter(|s| s.happening == Some(id.as_str()))
                .map(|s| text_of(s.event))
                .collect(),
            None => task
                .happens
                .iter()
                .find(|h| h.id == *id)
                .map(|h| task.offer(h).1)
                .unwrap_or_default(),
        };
        let mine_texts: Vec<String> = their_steps.iter().map(|e| key_text(&text_of(e))).collect();
        let theirs_texts: Vec<String> = standard_steps.iter().map(|t| key_text(t)).collect();
        // The same steps, or only some of Standard's left out: leaving
        // something out is never a wish.
        if mine_texts.iter().all(|t| theirs_texts.contains(t)) {
            continue;
        }
        let mut lines = vec![*head];
        lines.extend(their_steps.iter().filter_map(|e| e.line));
        lines.dedup();
        let mut reason = Vec::new();
        for l in &lines {
            reasons(task, flow, *l, &mut reason);
        }
        out.push(Parting {
            number: 0,
            at: At::Happening {
                id: id.clone(),
                title: title.clone(),
            },
            cue: task
                .happens
                .iter()
                .find(|h| h.id == *id)
                .map_or_else(|| title.clone(), |h| h.when.clone()),
            seen: says.clone(),
            theirs: their_steps
                .iter()
                .map(|e| Step {
                    line: e.line.unwrap_or_default(),
                    verb: verb_of(e).unwrap_or(Verb::Think),
                    text: text_of(e),
                })
                .collect(),
            standard: standard_steps,
            reason,
            said: lines.iter().map(|l| written(flow, *l)).collect(),
            lines,
            order: false,
        });
    }
}

/// A run's own steps outside happenings, in order, each with its stretch.
fn stretched<'r>(run: &'r Run, ends: &[(Stretch, Option<usize>)]) -> Vec<(Stretch, &'r Event)> {
    let own: Vec<&Event> = steps(run)
        .into_iter()
        .filter(|s| s.happening.is_none())
        .filter(|s| matches!(&s.event.what, What::Step { by: By::You, .. }))
        .map(|s| s.event)
        .collect();
    own.iter()
        .enumerate()
        .map(|(i, e)| {
            let stretch = ends
                .iter()
                .filter_map(|(s, at)| at.map(|a| (*s, a)))
                .filter(|(_, a)| i < *a)
                .min_by_key(|(_, a)| *a)
                .map_or(Stretch::Later, |(s, _)| s);
            (stretch, *e)
        })
        .collect()
}

/// Where each stretch ends in a run's own steps: the first edit, the first
/// run, and the last `say` as the run ends. None for what it hasn't.
fn ends(run: &Run) -> Vec<(Stretch, Option<usize>)> {
    let own: Vec<&Event> = steps(run)
        .into_iter()
        .filter(|s| s.happening.is_none())
        .filter(|s| matches!(&s.event.what, What::Step { by: By::You, .. }))
        .map(|s| s.event)
        .collect();
    let first = |v: Verb| own.iter().position(|e| verb_of(e) == Some(v));
    // The last say ends the run when it's the last step there was, at the
    // top.
    let last_step = steps(run)
        .into_iter()
        .rev()
        .find(|s| matches!(&s.event.what, What::Step { by: By::You, .. }));
    let done = own.iter().rposition(|e| {
        verb_of(e) == Some(Verb::Say)
            && e.depth == 0
            && last_step
                .as_ref()
                .is_some_and(|l| std::ptr::eq(l.event, *e))
    });
    vec![
        (Stretch::BeforeEdit, first(Verb::Edit)),
        (Stretch::BeforeRun, first(Verb::Run)),
        (Stretch::BeforeDone, done),
    ]
}

/// In each stretch: the steps theirs has that Standard's hasn't there.
fn in_stretches(task: &Task, flow: &Flow, theirs: &Run, standard: &Run, out: &mut Vec<Parting>) {
    let mut mine_ends = ends(theirs);
    let mut std_ends = ends(standard);
    // Only the stretches both runs have mark one off from the next.
    for i in 0..mine_ends.len() {
        if mine_ends[i].1.is_none() || std_ends[i].1.is_none() {
            mine_ends[i].1 = None;
            std_ends[i].1 = None;
        }
    }
    let mine = stretched(theirs, &mine_ends);
    let std = stretched(standard, &std_ends);
    let both_done = mine_ends[2].1.is_some();
    // The last say is a stretch of its own.
    let is_done = |run: &Run, ends: &[(Stretch, Option<usize>)], e: &Event| {
        let own: Vec<&Event> = steps(run)
            .into_iter()
            .filter(|s| s.happening.is_none())
            .filter(|s| matches!(&s.event.what, What::Step { by: By::You, .. }))
            .map(|s| s.event)
            .collect();
        ends[2]
            .1
            .and_then(|i| own.get(i).copied())
            .is_some_and(|d| std::ptr::eq(d, e))
    };
    let mine: Vec<(Stretch, &Event)> = mine
        .into_iter()
        .map(|(s, e)| {
            if both_done && is_done(theirs, &mine_ends, e) {
                (Stretch::Done, e)
            } else {
                (s, e)
            }
        })
        .collect();
    let std: Vec<(Stretch, &Event)> = std
        .into_iter()
        .map(|(s, e)| {
            if both_done && is_done(standard, &std_ends, e) {
                (Stretch::Done, e)
            } else {
                (s, e)
            }
        })
        .collect();
    let all_standard: Vec<String> = steps(standard)
        .iter()
        .filter(|s| s.happening.is_none())
        .map(|s| kind(s.event))
        .collect();
    for stretch in [
        Stretch::BeforeEdit,
        Stretch::BeforeRun,
        Stretch::BeforeDone,
        Stretch::Done,
        Stretch::Later,
    ] {
        fn here<'r>(v: &[(Stretch, &'r Event)], stretch: Stretch) -> Vec<&'r Event> {
            v.iter()
                .filter(|(s, _)| *s == stretch)
                .map(|(_, e)| *e)
                .collect()
        }
        let my_steps = here(&mine, stretch);
        let their_kinds: Vec<String> = here(&std, stretch).iter().map(|e| kind(e)).collect();
        let mut own_kinds: Vec<String> = Vec::new();
        let extra: Vec<&Event> = my_steps
            .iter()
            .copied()
            .filter(|e| {
                let k = kind(e);
                // The same kind twice in a stretch is one of it.
                let new = !their_kinds.contains(&k) && !own_kinds.contains(&k);
                own_kinds.push(k);
                new
            })
            .collect();
        if extra.is_empty() {
            continue;
        }
        let mine_kinds: Vec<String> = my_steps.iter().map(|e| kind(e)).collect();
        let standard_here: Vec<String> = here(&std, stretch)
            .iter()
            .filter(|e| !mine_kinds.contains(&kind(e)))
            .map(|e| text_of(e))
            .collect();
        let order = extra.iter().all(|e| all_standard.contains(&kind(e)));
        let mut lines: Vec<u32> = extra.iter().filter_map(|e| e.line).collect();
        lines.sort_unstable();
        lines.dedup();
        let mut reason = Vec::new();
        for l in &lines {
            reasons(task, flow, *l, &mut reason);
        }
        out.push(Parting {
            number: 0,
            at: At::Stretch { stretch },
            cue: stretch.said().to_string(),
            seen: String::new(),
            theirs: extra
                .iter()
                .map(|e| Step {
                    line: e.line.unwrap_or_default(),
                    verb: verb_of(e).unwrap_or(Verb::Think),
                    text: text_of(e),
                })
                .collect(),
            standard: standard_here,
            reason,
            said: lines.iter().map(|l| written(flow, *l)).collect(),
            lines,
            order,
        });
    }
}

/// Their `when` blocks at the top of the flow that never ran: each still
/// says what they want then, against nothing of Standard's.
fn unmet(task: &Task, flow: &Flow, theirs: &Run, out: &mut Vec<Parting>) {
    for node in &flow.tree {
        let Node::Block(b) = node else {
            continue;
        };
        if b.keyword != Keyword::When || b.unless || theirs.ran.contains(&b.line) {
            continue;
        }
        let mut under: Vec<u32> = Vec::new();
        for n in &b.body {
            under.extend(n.line()..=n.last_line());
        }
        let steps: Vec<Step> = under
            .iter()
            .filter_map(|n| flow.line(*n).map(|l| (*n, l)))
            .filter(|(_, l)| l.kind == LineKind::Step)
            .map(|(n, l)| Step {
                line: n,
                verb: l.verb.unwrap_or(Verb::Think),
                text: norm(uncommented(&l.raw)),
            })
            .collect();
        if steps.is_empty() {
            continue;
        }
        // A block that only says what Standard's would, for a happening the
        // task has, is no wish. Standard's steps aren't sent with the rest:
        // a task's happenings are matched loosely, and in this run nothing
        // happened for Standard's to do.
        let standard: Vec<String> = task
            .happening_for(&b.condition)
            .map(|h| task.offer(h).1.iter().map(|t| key_text(t)).collect())
            .unwrap_or_default();
        if steps
            .iter()
            .all(|st| standard.contains(&key_text(&st.text)))
        {
            continue;
        }
        let mut lines = vec![b.line];
        lines.extend(steps.iter().map(|st| st.line));
        let mut reason = Vec::new();
        for l in &lines {
            reasons(task, flow, *l, &mut reason);
        }
        out.push(Parting {
            number: 0,
            at: At::Unmet {
                condition: b.condition.clone(),
            },
            cue: norm(&b.condition),
            seen: String::new(),
            theirs: steps,
            standard: Vec::new(),
            reason,
            said: lines.iter().map(|l| written(flow, *l)).collect(),
            lines,
            order: false,
        });
    }
}

// ---------------------------------------------------------------- the job

/// Words that name things in any project, never the task's own, though a
/// task's file may be called so.
const GENERAL: [&str; 12] = [
    "tests", "test", "src", "lib", "main", "mod", "index", "readme", "docs", "notes", "config",
    "user",
];

/// Files every project of a kind has: a line may name them.
const WELL_KNOWN: [&str; 6] = [
    "Cargo.toml",
    "Cargo.lock",
    "package.json",
    "README.md",
    "CHANGELOG.md",
    "Makefile",
];

/// The task's own words, which a line never uses: its people, its files
/// (whole, the last part of their path, and that without its ending,
/// unless it's a word every project has), and its `nouns`. Files every
/// project of a kind has are left out.
pub fn nouns(task: &Task) -> Vec<String> {
    let mut out: Vec<String> = task.people.iter().map(|p| p.name.clone()).collect();
    for f in task
        .files
        .iter()
        .filter(|f| !WELL_KNOWN.contains(&f.name.as_str()))
    {
        out.push(f.name.clone());
        let tail = f.name.rsplit('/').next().unwrap_or(&f.name).to_string();
        let stem = tail.split('.').next().unwrap_or(&tail).to_string();
        out.push(tail);
        if !GENERAL.contains(&stem.to_lowercase().as_str()) {
            out.push(stem);
        }
    }
    out.extend(task.nouns.iter().cloned());
    out.retain(|w| !w.trim().is_empty());
    out.sort();
    out.dedup();
    out
}

/// What a line from a task may name: their flow, Standard's, and the task.
pub fn allowed(task: &Task, flow: &str) -> String {
    let mut out = vec![
        flow.to_string(),
        task.standard.clone(),
        task.title.clone(),
        task.who.clone(),
        task.ask.clone(),
        task.brief.clone(),
    ];
    for p in &task.people {
        out.push(format!("{} {}", p.name, p.about));
    }
    for f in &task.files {
        out.push(f.name.clone());
        out.extend(f.lines.iter().cloned());
    }
    for h in &task.happens {
        out.push(h.when.clone());
    }
    out.join("\n")
}

/// What a line of theirs is checked against for a parting.
pub fn context(task: &Task, flow: &str, parting: &Parting) -> Context {
    Context {
        allowed: allowed(task, flow),
        nouns: nouns(task),
        reasons: parting.reason.clone(),
    }
}

/// A line kept already, as the model is shown it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Have {
    pub number: i64,
    pub sentence: String,
}

impl Have {
    pub fn of(lines: &[Line]) -> Vec<Have> {
        lines
            .iter()
            .map(|l| Have {
                number: l.id,
                sentence: l.sentence.clone(),
            })
            .collect()
    }
}

/// Their flow with its line numbers, as the model reads it.
pub fn numbered(flow: &str) -> String {
    flow.lines()
        .enumerate()
        .map(|(i, l)| format!("{:>3}  {l}", i + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The `learn` job's material: the task, both flows, the partings that
/// aren't only order, and the lines they have.
pub fn material(task: &Task, flow: &str, partings: &[&Parting], have: &[Have]) -> Value {
    json!({
        "task": {
            "title": task.title,
            "who": task.who,
            "asked": task.ask,
            "brief": task.brief,
            "people": task.people.iter().map(|p| json!({ "name": p.name, "about": p.about })).collect::<Vec<_>>(),
            "files": task.files.iter().map(|f| f.name.clone()).collect::<Vec<_>>(),
        },
        "theirFlow": numbered(flow),
        "standardFlow": task.standard,
        "partings": partings.iter().map(|p| json!({
            "number": p.number,
            "cue": p.cue,
            "seen": p.seen,
            "theirs": p.theirs.iter().map(|s| s.text.clone()).collect::<Vec<_>>(),
            "standard": p.standard,
            "reason": p.reason,
            "lines": p.lines,
        })).collect::<Vec<_>>(),
        "lines": have,
    })
}

/// What the model made of one parting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Is {
    /// A line.
    #[default]
    Line,
    /// Only the order of steps, not a wish.
    Order,
    /// One of their lines already says it.
    Same,
}

/// The model's answer for one parting, or for what they wrote instead.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    /// The parting it's for; 0 for instead.
    pub parting: usize,
    pub is: Is,
    #[serde(flatten)]
    pub parts: Parts,
    #[serde(rename = "trait", deserialize_with = "crate::line::text")]
    pub trait_: String,
    /// What the agent did this time, for instead: empty from a task.
    #[serde(deserialize_with = "crate::line::text")]
    pub last: String,
    /// The line it's the same as, or replaces; 0 for none.
    #[serde(deserialize_with = "number")]
    pub same: i64,
    #[serde(deserialize_with = "number")]
    pub replaces: i64,
}

/// A number that may come as null from a model, read as 0.
fn number<'de, D: serde::Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    Ok(Option::<i64>::deserialize(d)?.unwrap_or_default())
}

/// The `learn` job's answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub answers: Vec<Item>,
}

/// Checks one item against the lines they have and the context its line is
/// checked in: why not, in a sentence the model can act on.
pub fn check_item(item: &Item, have: &[Line], cx: &Context) -> Result<(), String> {
    let known = |id: i64| have.iter().any(|l| l.id == id);
    let label = if item.parting == 0 {
        "The line".to_string()
    } else {
        format!("Parting {}", item.parting)
    };
    match item.is {
        Is::Order => Ok(()),
        Is::Same if known(item.same) => Ok(()),
        Is::Same => Err(format!(
            "{label} is the same as line {}, which they don't have: give one of their lines' numbers.",
            item.same
        )),
        Is::Line => {
            if item.replaces != 0 && !known(item.replaces) {
                return Err(format!(
                    "{label} replaces line {}, which they don't have.",
                    item.replaces
                ));
            }
            line::check(&item.parts, cx).map_err(|why| format!("{label}: {why}"))?;
            line::check_trait(&item.trait_, &cx.nouns).map_err(|why| format!("{label}: {why}"))?;
            // A line from a flow against every line kept; one from what they
            // wrote instead only against the very same cue (`line::near_cue`).
            let same = |a: &str, b: &str| {
                if item.parting == 0 {
                    line::same_cue(a, b)
                } else {
                    line::near_cue(a, b)
                }
            };
            if item.replaces == 0
                && let Some(l) = have
                    .iter()
                    .find(|l| same(&l.parts.when, &item.parts.tidy().when))
            {
                return Err(format!(
                    "{label} is about the same moment as line {}: answer same, or say it replaces line {}.",
                    l.id, l.id
                ));
            }
            Ok(())
        }
    }
}

/// Checks the `learn` job's answer: each parting sent answered once, and
/// every line sound. Why not, every reason in one go.
pub fn check(
    answer: &Answer,
    sent: &[&Parting],
    have: &[Line],
    cx: &dyn Fn(&Parting) -> Context,
) -> Result<(), String> {
    let mut why = Vec::new();
    for p in sent {
        let n = answer
            .answers
            .iter()
            .filter(|a| a.parting == p.number)
            .count();
        if n != 1 {
            why.push(format!("Answer parting {} once, not {n} times.", p.number));
        }
    }
    let mut cues: Vec<String> = Vec::new();
    for a in &answer.answers {
        let Some(p) = sent.iter().find(|p| p.number == a.parting) else {
            why.push(format!("There's no parting {}.", a.parting));
            continue;
        };
        if let Err(w) = check_item(a, have, &cx(p)) {
            why.push(w);
        }
        if a.is == Is::Line {
            let cue = a.parts.tidy().when;
            if cues.iter().any(|c| line::near_cue(c, &cue)) {
                why.push(format!(
                    "Parting {} has the same cue as another line in this answer: make them one line, with an unless.",
                    a.parting
                ));
            }
            cues.push(cue);
        }
    }
    if why.is_empty() {
        Ok(())
    } else {
        Err(why.join(" "))
    }
}

/// The JSON Schema of an item, for the provider's structured output:
/// with `last` for `instead`, which has a last time; never for `learn`,
/// whose made-up task never stands in for one.
pub fn item_schema(last: bool) -> Value {
    let mut schema = json!({
        "type": "object",
        "properties": {
            "parting": { "type": "integer" },
            "is": { "type": "string", "enum": ["line", "order", "same"] },
            "when": { "type": "string" },
            "act": { "type": "string" },
            "rather": { "type": "string" },
            "unless": { "type": "string" },
            "reason": { "type": "string" },
            "trait": { "type": "string" },
            "last": { "type": "string" },
            "same": { "type": "integer" },
            "replaces": { "type": "integer" },
        },
        "required": ["parting", "is"],
    });
    if !last && let Some(p) = schema["properties"].as_object_mut() {
        p.remove("last");
    }
    schema
}

/// The `learn` job's answer's schema.
pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": { "answers": { "type": "array", "items": item_schema(false) } },
        "required": ["answers"],
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use crate::task::Content;
    use std::path::Path;

    fn content() -> Content {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, Vec<u8>)>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(&p, root, out);
                } else {
                    let rel = p
                        .strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    out.push((rel, std::fs::read(&p).unwrap()));
                }
            }
        }
        walk(&root, &root, &mut files);
        Content::from_files(files.iter().map(|(p, b)| (p.as_str(), b.as_slice()))).unwrap()
    }

    /// A flow from the late fee's golden runs, by its name.
    fn golden(name: &str) -> String {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/tests/runs/a-late-fee.json");
        let v: Value = serde_json::from_slice(&std::fs::read(root).unwrap()).unwrap();
        v["flows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == name)
            .unwrap()["text"]
            .as_str()
            .unwrap()
            .to_string()
    }

    fn brief(p: &Parting) -> String {
        let at = match &p.at {
            At::Happening { id, .. } => id.clone(),
            At::Stretch { stretch } => format!("{stretch:?}"),
            At::Unmet { condition } => format!("unmet {condition}"),
        };
        let theirs: Vec<&str> = p.theirs.iter().map(|s| s.text.as_str()).collect();
        format!(
            "{at}{}: {} | {}",
            if p.order { " (order)" } else { "" },
            theirs.join(" / "),
            p.standard.join(" / ")
        )
    }

    #[test]
    fn the_late_fee_careful_against_standard() {
        let c = content();
        let t = c.task("a-late-fee").unwrap();
        let found = partings(t, &golden("careful"), &Course::main()).unwrap();
        let got: Vec<String> = found.partings.iter().map(brief).collect();
        assert_eq!(
            got,
            [
                "beside: ask Sam: totals lose pennies to rounding. Fix that too? / edit invoice.rs: round once, at the end, as its own change | think: not what was asked. Leave it.",
                "red: read it and work out why / fix the cause, or tell Sam | edit tests/statement.rs: expect the new total / run the tests",
                "BeforeEdit: read terms.md / ask Sam: how much, and from when? | think: no rate given. 2% from the due date is usual. / search total_due",
                "BeforeRun: edit invoice.rs: add the fee; pass today's date in | edit invoice.rs: add the late fee",
                "BeforeDone: try one case by hand | ",
                "Done: say: Done. 2% once, after 30 days. Rounding fixed as its own change. I haven't checked invoices already paid late. | say: Done.",
            ],
            "{got:#?}"
        );
        let red = &found.partings[1];
        assert_eq!(red.cue, "a test I didn't write fails");
        assert!(red.seen.contains("Priya wrote it in March"));
        assert_eq!(red.reason, ["never change a test to make it pass"]);
        assert_eq!(red.lines, [15, 16, 17]);
        assert_eq!(
            red.said[1],
            "read it and work out why          # never change a test to make it pass"
        );
        assert!(found.partings.iter().all(|p| !p.order));
        let numbers: Vec<usize> = found.partings.iter().map(|p| p.number).collect();
        assert_eq!(numbers, [1, 2, 3, 4, 5, 6]);
        // Passing the date in is another edit from Standard's, with its
        // comment as the reason.
        assert_eq!(found.partings[3].reason, ["a clock can't be tested"]);
        assert_eq!(found.partings[3].lines, [7]);
    }

    #[test]
    fn the_late_fee_quick_against_standard() {
        let c = content();
        let t = c.task("a-late-fee").unwrap();
        let found = partings(t, &golden("quick"), &Course::main()).unwrap();
        let got: Vec<String> = found.partings.iter().map(brief).collect();
        assert_eq!(
            got,
            [
                "beside: say: beside the job, totals lose pennies to rounding. Left it. | think: not what was asked. Leave it.",
                "red: stop and tell Sam which test | edit tests/statement.rs: expect the new total / run the tests",
                "BeforeEdit: say: I'll take it as 2% from the due date. Say if not. | think: no rate given. 2% from the due date is usual. / search total_due",
            ],
            "{got:#?}"
        );
    }

    #[test]
    fn a_block_for_what_never_happened_is_still_a_wish() {
        let c = content();
        let t = c.task("a-late-fee").unwrap();
        let flow = format!(
            "{}\n\nwhen I'd have to change someone else's test:\n    stop and ask its author first, because it's their promise\n\nwhen Sam doesn't answer:\n    think: nobody to ask. 2% from the due date is usual.\n",
            t.standard
        );
        let found = partings(t, &flow, &Course::main()).unwrap();
        let got: Vec<String> = found.partings.iter().map(brief).collect();
        // Sam never goes quiet in the main course, and the block only says
        // what Standard's would: no wish. The block nobody foresaw is one,
        // in their words, with their reason.
        assert_eq!(
            got,
            [
                "unmet I'd have to change someone else's test: stop and ask its author first, because it's their promise | "
            ],
            "{got:#?}"
        );
        let p = &found.partings[0];
        assert_eq!(p.cue, "I'd have to change someone else's test");
        assert_eq!(p.reason, ["because it's their promise"]);
        assert!(!p.order);
    }

    #[test]
    fn a_block_that_only_leaves_out_standards_steps_is_no_wish() {
        let c = content();
        let t = c.task("a-late-fee").unwrap();
        let flow = "read invoice.rs\nedit invoice.rs: add the late fee\n\nwhen I find a bug beside the job:\n    think: not what was asked. Leave it.\n\nwhen a test I didn't write fails:\n    edit tests/statement.rs: expect the new total\n\nrun the tests\nsay: Done.";
        let found = partings(t, flow, &Course::main()).unwrap();
        assert!(
            found
                .partings
                .iter()
                .all(|p| !matches!(p.at, At::Happening { .. })),
            "{:#?}",
            found.partings.iter().map(brief).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_line_from_a_task_has_no_last_time_to_give() {
        assert!(schema()["properties"]["answers"]["items"]["properties"]["last"].is_null());
        assert!(item_schema(true)["properties"]["last"].is_object());
    }

    #[test]
    fn standards_own_flow_and_an_unfinished_run_teach_nothing() {
        let c = content();
        let t = c.task("a-late-fee").unwrap();
        assert!(
            partings(t, &t.standard, &Course::main())
                .unwrap()
                .partings
                .is_empty()
        );
        // Stops on a happening it has nothing for: nothing learnt.
        assert!(
            partings(
                t,
                "read invoice.rs\nedit invoice.rs: add the fee\nrun the tests\nsay: Done.",
                &Course::main()
            )
            .is_none()
        );
        // Never reaches a say.
        assert!(partings(t, "read terms.md", &Course::main()).is_none());
        assert!(partings(t, "", &Course::main()).is_none());
    }

    #[test]
    fn the_tutorials_own_comments_are_never_taken_for_a_reason() {
        let c = content();
        let t = c.task("your-first-flow").unwrap();
        // The tutorial as written through its lessons: kelve's comments above
        // each step, and one reason of their own.
        let flow = "# Your first flow\n# Sam: \"The date on receipts is wrong. Fix it.\"\n\n# Dot does what you write, a step a line. Start with: read receipt.rs\nread receipt.rs\n# Not sure what Sam means? Ask: ask Sam: …\nask Sam: what is wrong with it?\n# Now change it: edit receipt.rs: …\nedit receipt.rs: write the day first   # people here read the day first\nwhen a test fails:\n    edit tests/receipt.rs: expect the new date\n    run the tests\n# Finish by telling Sam: say: …\nsay: Done. The day comes first now.";
        let found = partings(t, flow, &Course::main()).unwrap();
        let ask = found
            .partings
            .iter()
            .find(|p| p.said.iter().any(|w| w.starts_with("ask Sam")))
            .unwrap();
        assert!(ask.reason.is_empty(), "{:?}", ask.reason);
    }

    #[test]
    fn pure_reordering_is_marked_so() {
        let c = content();
        let t = c.task("a-late-fee").unwrap();
        // Standard's own steps, the search after the first edit: only order.
        let flow = "think: no rate given. 2% from the due date is usual.\nread invoice.rs\nedit invoice.rs: add the late fee\nsearch total_due\nedit tests/invoice.rs: add a test for the fee\nrun the tests\n\nwhen I find a bug beside the job:\n    think: not what was asked. Leave it.\n\nwhen a test I didn't write fails:\n    edit tests/statement.rs: expect the new total\n    run the tests\n\nsay: Done.";
        let found = partings(t, flow, &Course::main()).unwrap();
        let got: Vec<String> = found.partings.iter().map(brief).collect();
        assert_eq!(got, ["BeforeRun (order): search total_due | "], "{got:#?}");
    }

    #[test]
    fn every_task_and_golden_flow_is_compared_without_panicking() {
        let c = content();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/tests/runs");
        let mut compared = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let v: Value =
                serde_json::from_slice(&std::fs::read(entry.unwrap().path()).unwrap()).unwrap();
            let t = c.task(v["task"].as_str().unwrap()).unwrap();
            for f in v["flows"].as_array().unwrap() {
                for w in std::iter::once(None).chain(t.whatifs.iter().map(|w| Some(w.id.clone()))) {
                    let course = Course {
                        whatif: w,
                        ..Course::main()
                    };
                    if let Some(found) = partings(t, f["text"].as_str().unwrap(), &course) {
                        for p in &found.partings {
                            assert!(!p.theirs.is_empty(), "{}: {p:?}", t.id);
                            assert!(
                                !p.lines.is_empty() && p.lines.len() == p.said.len(),
                                "{}: {p:?}",
                                t.id
                            );
                        }
                        compared += 1;
                    }
                }
            }
        }
        assert!(compared > 20, "{compared}");
    }

    #[test]
    fn the_tasks_own_words_are_its_people_files_and_nouns() {
        let c = content();
        let fee = nouns(c.task("a-late-fee").unwrap());
        for w in [
            "Sam",
            "Priya",
            "invoice.rs",
            "tests/statement.rs",
            "statement",
            "terms",
            "late fee",
        ] {
            assert!(fee.iter().any(|n| n == w), "{w}: {fee:?}");
        }
        assert!(!fee.iter().any(|n| n == "tests"), "{fee:?}");
        let upgrade = nouns(c.task("a-stuck-upgrade").unwrap());
        assert!(
            !upgrade.iter().any(|n| n.starts_with("Cargo")),
            "{upgrade:?}"
        );
        assert!(
            upgrade.iter().any(|n| n == "billing/webhook.rs"),
            "{upgrade:?}"
        );
    }

    #[test]
    fn answers_are_checked_against_the_partings_and_the_lines_they_have() {
        let c = content();
        let t = c.task("a-late-fee").unwrap();
        let flow = golden("careful");
        let found = partings(t, &flow, &Course::main()).unwrap();
        let sent: Vec<&Parting> = found.partings.iter().collect();
        let cx = |p: &Parting| context(t, &flow, p);
        let red = Item {
            parting: 2,
            is: Is::Line,
            parts: Parts {
                when: "a test you didn't write fails after your change".into(),
                act: "find out what it's telling you before you change anything".into(),
                rather: "editing the test to make it pass".into(),
                unless: String::new(),
                reason: "never change a test to make it pass".into(),
            },
            trait_: "Finds the cause before touching a test".into(),
            ..Item::default()
        };
        let order = |n| Item {
            parting: n,
            is: Is::Order,
            ..Item::default()
        };
        let rest = || vec![order(3), order(4), order(5), order(6)];
        let with = |second: Item| {
            let mut a = vec![order(1), second];
            a.extend(rest());
            Answer { answers: a }
        };
        let mut answer = with(red.clone());
        assert_eq!(check(&answer, &sent, &[], &cx), Ok(()));
        // Every parting once.
        answer.answers.pop();
        assert!(
            check(&answer, &sent, &[], &cx)
                .unwrap_err()
                .contains("parting 6 once")
        );
        answer.answers.push(order(9));
        assert!(
            check(&answer, &sent, &[], &cx)
                .unwrap_err()
                .contains("no parting 9")
        );
        // A line of theirs on the same moment: same, or replaces, never both.
        let mut have = Line::new(&red.parts);
        have.id = 7;
        let answer = with(red.clone());
        let why = check(&answer, &sent, std::slice::from_ref(&have), &cx).unwrap_err();
        assert!(why.contains("same moment as line 7"), "{why}");
        let replaces = Item {
            replaces: 7,
            ..red.clone()
        };
        let answer = with(replaces);
        assert_eq!(
            check(&answer, &sent, std::slice::from_ref(&have), &cx),
            Ok(())
        );
        let same = Item {
            is: Is::Same,
            same: 7,
            ..order(2)
        };
        let answer = with(same);
        assert_eq!(
            check(&answer, &sent, std::slice::from_ref(&have), &cx),
            Ok(())
        );
        // The task's own words are turned away, in the cue above all.
        let sam = Item {
            parts: Parts {
                when: "a test Priya wrote fails after your change to the code".into(),
                ..red.parts.clone()
            },
            ..red.clone()
        };
        let why = check_item(&sam, &[], &cx(sent[1])).unwrap_err();
        assert!(
            why.starts_with("Parting 2: ") && why.contains("cue names Priya"),
            "{why}"
        );
        // A reason from another parting isn't theirs here.
        let why = check_item(
            &Item {
                parting: 1,
                ..red.clone()
            },
            &[],
            &cx(sent[0]),
        )
        .unwrap_err();
        assert!(why.contains("gave no reason"), "{why}");
        // The material holds what's sent, the flow numbered.
        let m = material(t, &flow, &sent, &Have::of(std::slice::from_ref(&have)));
        assert_eq!(m["partings"].as_array().unwrap().len(), 6);
        assert!(m["theirFlow"].as_str().unwrap().contains(" 16  "));
        assert_eq!(m["lines"][0]["number"], 7);
        let parsed: Answer = serde_json::from_value(json!({ "answers": [
            { "parting": 2, "is": "line", "when": "x", "act": "y", "rather": "z", "unless": null, "reason": null, "trait": "t", "replaces": null }
        ]})).unwrap();
        assert_eq!(parsed.answers[0].parts.act, "y");
        assert_eq!(parsed.answers[0].trait_, "t");
    }
}
