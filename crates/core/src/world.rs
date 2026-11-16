//! A task's world, and a flow run in it.
//!
//! Everything the world keeps is a flag: a word that is set or not. A
//! condition is flags with spaces between, all of which must hold, and
//! `!flag` means not set; `red` and `green` are worked out from the task's
//! tests as things stand. A run starts in a fresh world, runs the flow from
//! the top, matches each step to the task's rules by their words, and fires
//! what happens. When something happens that the flow has a block for, the
//! block runs; when it hasn't, the run stops there and offers Standard Co.'s
//! block, or, once that was left, does what Standard Co.'s agent does. It
//! ends at the last `say`, or at `stop`. Nothing in it says whether the flow
//! did well: a run shows what happened, and no more.
//!
//! Work handed to a helper (`hand a helper: …`) comes back as the helper's
//! report, the step's result; what it changed can then be read (`read its
//! changes`); which helper reported last is kept as a flag, `report.<rule>`.
//! A `when you hand work off:` block runs before each `hand`, a
//! `when a helper reports back:` block after each report, and `at once:`
//! hands its work off together.
//!
//! The same flow in the same course always runs the same way.

use crate::flow::{
    Block, Flow, Keyword, Line, Node, Step, Verb, about_changes, norm, parse, pattern, read,
    uncommented,
};
use crate::moments::Moment;
use crate::task::{File, Happening, Person, Rule, Task, Text};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ts_rs::TS;

/// The most a run writes: a flow can't run for ever.
const BUDGET: usize = 240;
/// The deepest a run goes, blocks within blocks.
const DEEPEST: u32 = 64;

/// Which course a run takes, and how it treats what the flow has nothing
/// for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Course {
    /// One of the task's what-ifs, or the main course.
    #[serde(default)]
    pub whatif: Option<String>,
    /// Stop at a happening the flow has nothing for, and offer Standard Co.'s
    /// block, rather than doing what Standard Co.'s agent does.
    #[serde(default)]
    pub stop: bool,
    /// Happenings left to Standard Co.'s way: the run doesn't stop at them.
    #[serde(default)]
    pub left: Vec<String>,
}

impl Course {
    /// The main course, stopping where the flow has nothing.
    pub fn main() -> Course {
        Course {
            stop: true,
            ..Course::default()
        }
    }
}

/// Whose step it was: the person's flow's, or Standard Co.'s agent's, doing
/// what it does about something the flow left to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "RunBy")]
#[serde(rename_all = "lowercase")]
pub enum By {
    You,
    Standard,
}

/// How a happening was met.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "RunHow")]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// The flow's own block ran.
    Flow,
    /// The flow had nothing for it, and the run stopped.
    Stop,
    /// It was left to Standard Co.'s way.
    Standard,
}

/// One thing a run did, as the log writes it: tied to the line of the flow
/// it came from, and how deep in blocks it was.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "RunEvent")]
pub struct Event {
    /// The line of the flow, from 1: a step's own line, the block that ran,
    /// or none (Standard Co.'s steps, and the reply).
    pub line: Option<u32>,
    pub depth: u32,
    #[serde(flatten)]
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "RunWhat")]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum What {
    /// A step, and what came back.
    Step {
        by: By,
        verb: Verb,
        inferred: bool,
        /// The line as written, without its comment.
        text: String,
        out: Vec<String>,
        /// The file it was used on, the person it was for, and the task's
        /// rule it was.
        file: Option<String>,
        who: Option<String>,
        rule: Option<String>,
        /// For running the tests: a letter a test, `g` passed, `r` failed.
        lamps: Option<String>,
        /// A test failed.
        failed: bool,
        /// It named nothing the task has.
        missed: bool,
        /// An edit to a file not read yet read it first.
        read_first: Option<String>,
        /// Something happened in its place.
        blocked: bool,
    },
    /// Something happened.
    Happening {
        id: String,
        title: String,
        says: String,
        how: How,
        /// The line of the step it happened on (for Standard Co.'s steps, of
        /// the step that led to them).
        on: Option<u32>,
    },
    /// A block ran: `before`, `after`, a `when` about how things stand, or
    /// `if` (with whether its steps ran, and whether kelve could read its
    /// condition).
    Hook {
        keyword: Keyword,
        text: String,
        holds: Option<bool>,
        known: Option<bool>,
    },
}

/// Where a run stopped, and the block it offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "RunStop")]
pub struct Stop {
    /// The happening it stopped on.
    pub happening: String,
    /// The line of the step it happened on.
    pub line: Option<u32>,
    /// That step, as written.
    pub step: String,
    /// The block's first line, and Standard Co.'s steps for it.
    pub head: String,
    pub body: Vec<String>,
    /// The line the block goes after: the last of the top-level step or
    /// block the step is in.
    pub after: u32,
}

/// How a happening was handled in a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "RunHandled")]
#[serde(rename_all = "lowercase")]
pub enum Handled {
    /// By the flow's block on this line.
    Flow(u32),
    /// Standard Co.'s way.
    Standard,
}

/// A run: what it did, and where it stopped.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Run {
    pub events: Vec<Event>,
    /// The lines that ran.
    pub ran: Vec<u32>,
    pub stop: Option<Stop>,
    /// It reached its last `say`, or a `stop`.
    pub done: bool,
    /// Each happening met, and how.
    pub handled: BTreeMap<String, Handled>,
    /// The happenings met, in order.
    pub met: Vec<String>,
    /// The world's flags at the end.
    pub flags: Vec<String>,
    /// How many steps the flow has at the top.
    pub steps: usize,
}

/// How a what-if goes for a flow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct WhatIfRun {
    pub id: String,
    pub title: String,
    /// The happening it's about.
    pub happening: Option<String>,
    /// Handled by the flow (on `line`), left to Standard Co.'s way, or not met
    /// at all.
    pub how: Option<How>,
    pub line: Option<u32>,
}

/// Words that say a `say` is the end.
static DONE: LazyLock<Regex> = LazyLock::new(|| {
    pattern::fixed(r"\b(done|finished|that.?s (it|all|the lot)|all (in|done|green)|complete)\b")
});
/// "it", meaning what the block is about.
static IT: LazyLock<Regex> = LazyLock::new(|| pattern::fixed(r"\b(it|that|this|the file|them)\b"));
/// The same step again.
static AGAIN: LazyLock<Regex> =
    LazyLock::new(|| pattern::fixed(r"\b(again|retry|once more|a second time)\b|^it\b"));
/// Where a plan written on one line splits into steps.
static PLAN: LazyLock<Regex> = LazyLock::new(|| pattern::exact(r";|,? then\b|\d\.\s"));

/// What kind of step a `before` or `after` block is about.
static TRIGGERS: LazyLock<Vec<(Trigger, Regex)>> = LazyLock::new(|| {
    [
        (
            Trigger::Say,
            r"\b(say|saying|done|finish|report|hand(ing)? (it )?(back|in))",
        ),
        (Trigger::Verb(Verb::Edit), r"\b(edit|chang|touch|writ)"),
        (Trigger::Verb(Verb::Run), r"\b(run|test)"),
        (Trigger::Verb(Verb::Ask), r"\bask"),
        (Trigger::Verb(Verb::Hand), r"\b(hand|delegat)"),
        (Trigger::Verb(Verb::Read), r"\bread"),
        (Trigger::Start, r"\b(start|begin|anything|first)"),
    ]
    .into_iter()
    .map(|(t, p)| (t, pattern::fixed(p)))
    .collect()
});

/// How things stand, said plainly: these hold in any task.
const CONDS: [(&str, &str, Option<Verb>); 5] = [
    (
        "tests? (pass|are green|is green|go green)|all (pass|green)|it passes|they pass",
        "green",
        None,
    ),
    (
        "tests? (fail|are red|is red|go red)|it fails|they fail|still (red|fail)",
        "red",
        None,
    ),
    (
        "(is|are) away|no (answer|reply)|doesn.?t (answer|reply)|not (there|about|around)",
        "sc.away",
        None,
    ),
    (
        "(answers|replies|is back|comes back)",
        "asked",
        Some(Verb::Ask),
    ),
    // A thing happens once in a run: it doesn't hang, or change under you,
    // a second time.
    (
        "\\bhangs?\\b|still (stuck|hanging)|times? ?out|changes? again|happens again",
        "never",
        None,
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trigger {
    Say,
    Start,
    Verb(Verb),
}

pub(crate) fn trigger_of(condition: &str) -> Option<Trigger> {
    let c = norm(condition).to_lowercase();
    TRIGGERS
        .iter()
        .find(|(_, r)| r.is_match(&c))
        .map(|(t, _)| *t)
}

/// The `when` blocks about helpers at a moment (`moments::of_cue`): as
/// work is handed off, or as a helper reports back. A task's own happening
/// with those words keeps them.
fn helpers<'a>(task: &Task, whens: &[&'a Block], at: Moment) -> Vec<&'a Block> {
    whens
        .iter()
        .copied()
        .filter(|b| {
            task.happening_for(&b.condition).is_none()
                && crate::moments::of_cue(&b.condition, Keyword::When) == [at]
        })
        .collect()
}

/// What a step is aimed at, worked out before it's done, because something
/// may happen in its place.
#[derive(Default)]
struct Aim<'t> {
    all: String,
    who: Option<String>,
    person: Option<&'t Person>,
    rule: Option<&'t Rule>,
    rules: Option<Vec<&'t Rule>>,
    file: Option<&'t File>,
    tests: bool,
    /// Handed to any helper: the task has none by name.
    anyone: bool,
    /// Reading what a helper changed.
    changes: bool,
}

impl Aim<'_> {
    fn id(&self) -> Option<String> {
        let id = |r: &Rule| (!r.id.is_empty()).then(|| r.id.clone());
        if let Some(r) = self.rule {
            return id(r);
        }
        if let Some(r) = self.rules.as_ref().and_then(|r| r.first()) {
            return id(r);
        }
        self.tests.then(|| "tests".to_string())
    }
}

/// Where a step is run from.
#[derive(Clone, Copy)]
struct Ctx<'a> {
    depth: u32,
    by: By,
    /// The happening whose block it's in.
    event: Option<&'a Happening>,
    /// In a block of any kind.
    inside: bool,
    /// The step a happening happened on.
    trigger: Option<&'a Line>,
    /// The line Standard Co.'s steps are run for.
    at: Option<u32>,
    /// In a `before` or `after` block.
    hook: bool,
    node: Option<&'a Step>,
}

impl Ctx<'_> {
    fn top() -> Ctx<'static> {
        Ctx {
            depth: 0,
            by: By::You,
            event: None,
            inside: false,
            trigger: None,
            at: None,
            hook: false,
            node: None,
        }
    }
}

struct World<'t> {
    task: &'t Task,
    flow: &'t Flow,
    course: &'t Course,
    names: crate::flow::Names,
    flags: BTreeSet<String>,
    it: Option<&'t File>,
    fired: BTreeSet<String>,
    events: Vec<Event>,
    ran: BTreeSet<u32>,
    handled: BTreeMap<String, Handled>,
    met: Vec<String>,
    stop: Option<Stop>,
    done: bool,
    halted: bool,
    whens: Vec<&'t Block>,
    /// `when` blocks about helpers: as work is handed off, and as a helper
    /// reports back.
    hand_offs: Vec<&'t Block>,
    reports: Vec<&'t Block>,
    befores: Vec<&'t Block>,
    afters: Vec<&'t Block>,
    when_done: BTreeSet<u32>,
    last_say: Option<u32>,
}

/// Runs a flow in a task's world, from the top, in a fresh world.
pub fn run(task: &Task, text: &str, course: &Course) -> Run {
    let names = task.names();
    let flow = parse(text, &names);
    run_parsed(task, &flow, course)
}

/// Runs a flow already read.
pub fn run_parsed(task: &Task, flow: &Flow, course: &Course) -> Run {
    let blocks = |k: Keyword| -> Vec<&Block> {
        flow.tree
            .iter()
            .filter_map(|n| match n {
                Node::Block(b) if b.keyword == k => Some(b),
                _ => None,
            })
            .collect()
    };
    let top_steps: Vec<&Step> = flow
        .tree
        .iter()
        .filter_map(|n| match n {
            Node::Step(s) => Some(s),
            Node::Block(_) => None,
        })
        .collect();
    let last_say = top_steps
        .last()
        .filter(|s| flow.line(s.line).and_then(|l| l.verb) == Some(Verb::Say))
        .map(|s| s.line);
    let mut w = World {
        task,
        flow,
        course,
        names: task.names(),
        flags: BTreeSet::new(),
        it: None,
        fired: BTreeSet::new(),
        events: Vec::new(),
        ran: BTreeSet::new(),
        handled: BTreeMap::new(),
        met: Vec::new(),
        stop: None,
        done: false,
        halted: false,
        whens: blocks(Keyword::When),
        hand_offs: helpers(task, &blocks(Keyword::When), Moment::HandOff),
        reports: helpers(task, &blocks(Keyword::When), Moment::ReportBack),
        befores: blocks(Keyword::Before),
        afters: blocks(Keyword::After),
        when_done: BTreeSet::new(),
        last_say,
    };
    let sets = course
        .whatif
        .as_ref()
        .and_then(|id| task.whatifs.iter().find(|x| &x.id == id))
        .map_or("", |x| x.sets.as_str());
    w.give(&task.starts);
    w.give(sets);
    let starts: Vec<&Block> = w
        .befores
        .iter()
        .copied()
        .filter(|b| trigger_of(&b.condition) == Some(Trigger::Start))
        .collect();
    for b in starts {
        w.hook(b, Keyword::Before, Ctx::top(), None, None);
        let ctx = Ctx {
            depth: 1,
            hook: true,
            inside: true,
            ..Ctx::top()
        };
        w.body(&b.body, ctx);
    }
    let main: Vec<&Node> = flow
        .tree
        .iter()
        .filter(|n| match n {
            Node::Step(_) => true,
            Node::Block(b) => matches!(b.keyword, Keyword::If | Keyword::AtOnce),
        })
        .collect();
    w.nodes(&main, Ctx::top());
    if w.halted {
        w.done = true;
    }
    Run {
        events: w.events,
        ran: w.ran.into_iter().collect(),
        stop: w.stop,
        done: w.done,
        handled: w.handled,
        met: w.met,
        flags: w.flags.into_iter().collect(),
        steps: top_steps.len(),
    }
}

/// The task's what-ifs, and how each goes for a flow: each run on its own,
/// to its end, without stopping.
pub fn whatifs(task: &Task, text: &str) -> Vec<WhatIfRun> {
    let flow = parse(text, &task.names());
    task.whatifs
        .iter()
        .map(|w| {
            let course = Course {
                whatif: Some(w.id.clone()),
                ..Course::default()
            };
            let r = run_parsed(task, &flow, &course);
            let ids: Vec<&str> = task
                .happens
                .iter()
                .filter(|e| e.whatif.as_deref() == Some(w.id.as_str()))
                .map(|e| e.id.as_str())
                .collect();
            let met = ids.iter().find(|id| r.met.iter().any(|m| m == *id));
            let handled = met.and_then(|id| r.handled.get(*id));
            WhatIfRun {
                id: w.id.clone(),
                title: w.title.clone(),
                happening: met.or(ids.first()).map(|s| s.to_string()),
                how: met.map(|_| match handled {
                    Some(Handled::Standard) => How::Standard,
                    _ => How::Flow,
                }),
                line: match handled {
                    Some(Handled::Flow(n)) => Some(*n),
                    _ => None,
                },
            }
        })
        .collect()
}

/// How far into a task's lessons a flow has got: how many are done, in
/// order, by the flow and its last run.
pub fn lessons_done(task: &Task, flow: &Flow, last: Option<&Run>) -> usize {
    let ended = last.is_some_and(|r| r.done && r.stop.is_none());
    lessons_shown(task, flow, last.map_or(&[], |r| r.met.as_slice()), ended)
}

/// How far into a task's lessons a flow has got, by the flow and what its
/// last run showed: the happenings it met, and whether it reached its end.
pub fn lessons_shown(task: &Task, flow: &Flow, met: &[String], ended: bool) -> usize {
    task.lessons
        .iter()
        .take_while(|l| {
            let d = &l.done;
            let step = d.step.is_none_or(|v| {
                flow.lines
                    .iter()
                    .any(|x| x.kind == crate::flow::LineKind::Step && x.verb == Some(v))
            });
            let block = d.block.is_none_or(|k| {
                flow.lines
                    .iter()
                    .any(|x| x.kind == crate::flow::LineKind::Head && x.keyword == Some(k))
            });
            let reason = !d.reason
                || flow.lines.iter().any(|x| {
                    !x.reason.is_empty()
                        || (!x.note.is_empty() && x.kind != crate::flow::LineKind::Note)
                });
            let met = d.met.as_ref().is_none_or(|m| met.contains(m));
            let end = !d.end || ended;
            step && block && reason && met && end
        })
        .count()
}

impl<'t> World<'t> {
    fn live(&self) -> bool {
        self.stop.is_none() && !self.done && !self.halted && self.events.len() < BUDGET
    }

    fn push(&mut self, line: Option<u32>, depth: u32, what: What) -> usize {
        self.events.push(Event { line, depth, what });
        self.events.len() - 1
    }

    fn give(&mut self, flags: &str) {
        for f in flags.split(' ').filter(|f| !f.is_empty()) {
            self.flags.insert(f.to_string());
        }
    }

    fn take(&mut self, flags: &str) {
        for f in flags.split(' ').filter(|f| !f.is_empty()) {
            self.flags.remove(f);
        }
    }

    /// Which helper reported back last, kept as a flag (`report.<rule>`),
    /// so what it changed can be read.
    fn reported(&mut self, rule: Option<&Rule>) {
        self.flags.retain(|f| !f.starts_with("report."));
        if let Some(r) = rule.filter(|r| !r.id.is_empty()) {
            self.flags.insert(format!("report.{}", r.id));
        }
    }

    // ---------- how things stand ----------

    fn tests(&self, depth: u8) -> Vec<&'t crate::task::Test> {
        self.task.tests.as_deref().map_or(Vec::new(), |list| {
            list.iter()
                .filter(|t| {
                    self.holds_at(&t.cond, depth)
                        && !t
                            .off
                            .as_ref()
                            .is_some_and(|o| !o.is_empty() && self.holds_at(o, depth))
                })
                .collect()
        })
    }

    fn failing(&self, depth: u8) -> Vec<&'t crate::task::Test> {
        self.tests(depth)
            .into_iter()
            .filter(|t| {
                t.red
                    .as_ref()
                    .is_some_and(|r| !r.is_empty() && self.holds_at(r, depth))
            })
            .collect()
    }

    fn has(&self, flag: &str, depth: u8) -> bool {
        match flag {
            // A test's conditions can't turn on these; if one does, it's
            // read as not so.
            "red" | "green" if depth > 2 => false,
            "red" => !self.failing(depth + 1).is_empty(),
            "green" => self.flags.contains("ran") && self.failing(depth + 1).is_empty(),
            _ => self.flags.contains(flag),
        }
    }

    fn holds_at(&self, cond: &str, depth: u8) -> bool {
        cond.split(' ')
            .filter(|c| !c.is_empty())
            .all(|c| match c.strip_prefix('!') {
                Some(f) => !self.has(f, depth),
                None => self.has(c, depth),
            })
    }

    fn holds(&self, cond: &str) -> bool {
        self.holds_at(cond, 0)
    }

    /// Every text that holds.
    fn all(&self, list: &[Text]) -> Vec<String> {
        list.iter()
            .filter_map(|t| match t {
                Text::Plain(s) => Some(s.clone()),
                Text::If { cond, text } => self.holds(cond).then(|| text.clone()),
            })
            .collect()
    }

    /// The first text that holds, or nothing.
    fn first(&self, list: &[Text]) -> String {
        list.iter()
            .find_map(|t| match t {
                Text::Plain(s) => Some(s.clone()),
                Text::If { cond, text } => self.holds(cond).then(|| text.clone()),
            })
            .unwrap_or_default()
    }

    /// A rule fits when its condition holds and its words are in the step.
    fn fits(&self, r: &Rule, words: &str) -> bool {
        self.holds(&r.cond) && r.pattern.as_ref().is_none_or(|p| pattern::test(p, words))
    }

    fn cond_of(&self, condition: &str) -> Option<(String, Option<Verb>)> {
        let c = norm(condition);
        self.task
            .conds
            .iter()
            .map(|x| (x.pattern.as_str(), x.cond.as_str(), x.on))
            .chain(CONDS)
            .find(|(p, _, _)| pattern::test(p, &c))
            .map(|(_, cond, on)| (cond.to_string(), on))
    }

    // ---------- a step, aimed ----------

    fn aim<'a>(&self, l: &'a Line, ctx: Ctx<'a>) -> Aim<'t> {
        let t = self.task;
        let all = norm(&l.rest);
        let mut a = Aim {
            all: all.clone(),
            ..Aim::default()
        };
        let inside = |v: Verb| -> Option<&'a str> {
            let i = &ctx.event?.inside;
            match v {
                Verb::Ask => i.ask.as_deref(),
                Verb::Edit => i.edit.as_deref(),
                Verb::Hand => i.hand.as_deref(),
                _ => None,
            }
        };
        let by_id = |list: &'t [Rule], id: &str| list.iter().find(|r| r.id == id);
        let verb = l.verb.unwrap_or(Verb::Think);
        match verb {
            Verb::Ask | Verb::Hand => {
                let named = l.named.as_deref().filter(|n| {
                    t.person(n).is_some_and(|p| {
                        if verb == Verb::Hand {
                            p.helper
                        } else {
                            !p.helper
                        }
                    })
                });
                let fallback = if verb == Verb::Ask {
                    Some(t.who.clone())
                } else {
                    t.helpers().next().map(|p| p.name.clone())
                };
                let who = l
                    .who
                    .clone()
                    .or_else(|| named.map(str::to_string))
                    .or(fallback.filter(|w| !w.is_empty()));
                // Work handed to no one by name, in a task with no helper
                // by name: any helper's.
                if verb == Verb::Hand && who.is_none() {
                    a.anyone = true;
                    let anyone = |r: &&Rule| r.to.is_none();
                    a.rule = t
                        .hands
                        .iter()
                        .filter(anyone)
                        .find(|r| r.pattern.is_some() && self.fits(r, &all))
                        .or_else(|| {
                            inside(verb)
                                .and_then(|id| by_id(&t.hands, id))
                                .filter(|d| d.to.is_none() && self.holds(&d.cond))
                        })
                        .or_else(|| {
                            t.hands
                                .iter()
                                .filter(anyone)
                                .find(|r| r.plain && self.holds(&r.cond))
                        });
                    return a;
                }
                let who = who.unwrap_or_else(|| t.who.clone());
                let p = t.person(&who);
                a.who = Some(p.map_or(who, |p| p.name.clone()));
                a.person = p;
                let list: &'t [Rule] = if verb == Verb::Ask { &t.asks } else { &t.hands };
                if let Some(p) = p {
                    let for_them = |r: &Rule| r.to.as_ref().is_none_or(|to| *to == p.name);
                    a.rule = list
                        .iter()
                        .find(|r| for_them(r) && r.pattern.is_some() && self.fits(r, &all));
                    if a.rule.is_none()
                        && let Some(id) = inside(verb)
                        && let Some(d) = by_id(list, id)
                        && for_them(d)
                        && self.holds(&d.cond)
                    {
                        a.rule = Some(d);
                    }
                    if a.rule.is_none() {
                        a.rule = list.iter().find(|r| {
                            r.to.as_deref() == Some(p.name.as_str())
                                && r.plain
                                && self.holds(&r.cond)
                        });
                    }
                }
            }
            Verb::Read
                if l.file.is_none() && self.flags.contains("handed") && about_changes(&all) =>
            {
                a.changes = true;
                return a;
            }
            Verb::Read | Verb::Edit => {
                a.file = l
                    .file
                    .as_deref()
                    .and_then(|f| t.file(f))
                    .or_else(|| if IT.is_match(&all) { self.it } else { None })
                    .or_else(|| {
                        t.files
                            .iter()
                            .find(|f| f.pattern.as_ref().is_some_and(|p| pattern::test(p, &all)))
                    });
                if verb == Verb::Edit {
                    let cand: Vec<&'t Rule> = t
                        .edits
                        .iter()
                        .filter(|r| {
                            a.file
                                .is_none_or(|f| r.file.as_deref() == Some(f.name.as_str()))
                                && r.pattern.is_some()
                                && self.fits(r, &all)
                        })
                        .collect();
                    if a.file.is_none()
                        && let Some(r) = cand.first()
                    {
                        a.file = r.file.as_deref().and_then(|f| t.file(f));
                    }
                    let d = inside(Verb::Edit).and_then(|id| by_id(&t.edits, id));
                    if a.file.is_none()
                        && let Some(d) = d
                        && self.holds(&d.cond)
                    {
                        a.file = d.file.as_deref().and_then(|f| t.file(f));
                        a.rules = Some(vec![d]);
                    }
                    if a.file.is_none() {
                        a.file = self.it;
                    }
                    if let Some(f) = a.file
                        && a.rules.is_none()
                    {
                        let on = |r: &Rule| r.file.as_deref() == Some(f.name.as_str());
                        let mut rules: Vec<&'t Rule> = t
                            .edits
                            .iter()
                            .filter(|r| on(r) && r.pattern.is_some() && self.fits(r, &all))
                            .collect();
                        if rules.is_empty()
                            && let Some(d) = d
                            && on(d)
                            && self.holds(&d.cond)
                        {
                            rules = vec![d];
                        }
                        if rules.is_empty()
                            && let Some(r) = t
                                .edits
                                .iter()
                                .find(|r| on(r) && r.plain && self.holds(&r.cond))
                        {
                            rules = vec![r];
                        }
                        a.rules = Some(rules);
                    }
                }
            }
            Verb::Run => {
                a.rule = t
                    .runs
                    .iter()
                    .find(|r| r.pattern.is_some() && self.fits(r, &all));
                a.tests = a.rule.is_none() && t.tests.is_some();
            }
            _ => {}
        }
        // Inside a block for something that happened on a step, the same
        // verb and "again" is that step again.
        if let Some(tr) = ctx.trigger
            && !std::ptr::eq(tr, l)
            && tr.verb == l.verb
            && AGAIN.is_match(&all)
            && !a.rule.is_some_and(|r| r.pattern.is_some())
            && l.file.is_none()
            && l.who.is_none()
        {
            return self.aim(
                tr,
                Ctx {
                    trigger: None,
                    ..ctx
                },
            );
        }
        a
    }

    // ---------- a step, done ----------

    fn step_row(&mut self, idx: usize) -> Option<&mut What> {
        self.events.get_mut(idx).map(|e| &mut e.what)
    }

    fn out(&mut self, idx: usize, line: String) {
        if let Some(What::Step { out, .. }) = self.step_row(idx) {
            out.push(line);
        }
    }

    fn missed(&mut self, idx: usize) {
        if let Some(What::Step { missed, .. }) = self.step_row(idx) {
            *missed = true;
        }
    }

    fn read_file(&mut self, f: &'t File, idx: usize, quiet: bool) {
        self.give(&format!("r.{}", f.name));
        self.give(&f.gives);
        self.it = Some(f);
        if !quiet {
            for s in self.all(&f.shows) {
                self.out(idx, s);
            }
        }
    }

    fn apply<'a>(&mut self, l: &'a Line, idx: usize, ctx: Ctx<'a>, a: &Aim<'t>) {
        let t = self.task;
        let all = &a.all;
        let nothing = |l: &Line, otherwise: &str| {
            l.nofile
                .as_ref()
                .map_or(otherwise.to_string(), |f| format!("There is no {f} here."))
        };
        match l.verb.unwrap_or(Verb::Think) {
            Verb::Read if a.changes => {
                // The last helper to report back, by the flag it left.
                let report = t
                    .hands
                    .iter()
                    .find(|r| !r.id.is_empty() && self.flags.contains(&format!("report.{}", r.id)));
                let said = report.map_or(Vec::new(), |r| self.all(&r.changes));
                if said.is_empty() {
                    self.out(idx, "There's nothing to read but its report.".to_string());
                }
                for o in said {
                    self.out(idx, o);
                }
                self.give("reviewed");
            }
            Verb::Read => match a.file {
                None => {
                    self.out(idx, nothing(l, "Nothing here by that name."));
                    self.missed(idx);
                }
                Some(f) => self.read_file(f, idx, false),
            },
            Verb::Search => {
                let r = t
                    .searches
                    .iter()
                    .find(|r| r.pattern.as_ref().is_some_and(|p| pattern::test(p, all)));
                match r {
                    Some(r) => {
                        let n = r.found.len();
                        let places = if n == 1 { "place" } else { "places" };
                        self.out(idx, format!("{n} {places}: {}", r.found.join(", ")));
                        self.give(&r.gives);
                    }
                    None => self.out(idx, "Nothing found.".to_string()),
                }
            }
            Verb::Edit => {
                let Some(f) = a.file else {
                    self.out(idx, nothing(l, "No file named, so nothing changed."));
                    self.missed(idx);
                    return;
                };
                if !self.flags.contains(&format!("r.{}", f.name)) {
                    self.read_file(f, idx, true);
                    self.out(idx, format!("read {} first, as agents must", f.name));
                    if let Some(What::Step { read_first, .. }) = self.step_row(idx) {
                        *read_first = Some(f.name.clone());
                    }
                }
                let rules = a.rules.clone().unwrap_or_default();
                if rules.is_empty() {
                    self.out(idx, format!("Nothing in {} seems to want that.", f.name));
                    return;
                }
                for r in rules {
                    if !self.holds(&r.cond) {
                        continue;
                    }
                    let o = self.first(&r.out);
                    self.out(idx, o);
                    self.give(&r.gives);
                    self.take(&r.takes);
                }
                self.take("ran hand");
                self.it = Some(f);
            }
            Verb::Run => {
                if let Some(r) = a.rule {
                    let o = self.first(&r.out);
                    self.out(idx, o);
                    self.give(&r.gives);
                    self.take(&r.takes);
                } else if t.tests.is_some() {
                    let list = self.tests(0);
                    let bad = self.failing(0);
                    let lamps: String = list
                        .iter()
                        .map(|x| {
                            if bad.iter().any(|b| std::ptr::eq(*b, *x)) {
                                'r'
                            } else {
                                'g'
                            }
                        })
                        .collect();
                    let line = if bad.is_empty() {
                        format!("{} passed", list.len())
                    } else {
                        let names: Vec<&str> = bad.iter().map(|b| b.name.as_str()).collect();
                        format!("{} failed: {}", bad.len(), names.join(", "))
                    };
                    if let Some(What::Step {
                        lamps: l, failed, ..
                    }) = self.step_row(idx)
                    {
                        *l = Some(lamps);
                        *failed = !bad.is_empty();
                    }
                    self.out(idx, line);
                    self.give("ran");
                } else {
                    self.out(idx, "Nothing to run here.".to_string());
                }
            }
            Verb::Hand if a.anyone => {
                let said = a
                    .rule
                    .map_or_else(|| "Done.".to_string(), |r| self.first(&r.answer));
                self.out(idx, format!("Helper: \u{201c}{said}\u{201d}"));
                if let Some(r) = a.rule {
                    self.give(&r.gives);
                    self.take(&r.takes);
                }
                self.reported(a.rule);
                self.give("handed");
            }
            v @ (Verb::Ask | Verb::Hand) => {
                let Some(p) = a.person else {
                    let who = a.who.clone().unwrap_or_default();
                    self.out(idx, format!("There is nobody called {who} here."));
                    self.missed(idx);
                    return;
                };
                if self.flags.contains(&format!("away.{}", p.name)) {
                    self.out(idx, format!("{} is still away.", p.name));
                    return;
                }
                if let Some(r) = a.rule {
                    let answer = self.first(&r.answer);
                    self.out(idx, format!("{}: \u{201c}{answer}\u{201d}", p.name));
                    self.give(&r.gives);
                    self.take(&r.takes);
                } else {
                    let (map, otherwise) = if v == Verb::Ask {
                        (&t.ask_else, "I\u{2019}ll leave that with you.")
                    } else {
                        (&t.hand_else, "Done, I think.")
                    };
                    let said = map
                        .get(&p.name)
                        .filter(|s| !s.is_empty())
                        .map_or(otherwise, String::as_str);
                    self.out(idx, format!("{}: \u{201c}{said}\u{201d}", p.name));
                }
                if v == Verb::Hand {
                    self.reported(a.rule);
                }
                self.give(if v == Verb::Ask { "asked" } else { "handed" });
            }
            Verb::Say => {
                let mut rules: Vec<&Rule> = t
                    .says
                    .iter()
                    .filter(|r| r.pattern.is_some() && self.fits(r, all))
                    .collect();
                let inside_say = ctx.event.and_then(|e| e.inside.say.as_ref());
                if rules.is_empty()
                    && let Some(r) = inside_say
                {
                    rules.push(r);
                }
                let end = self.is_end(l, ctx);
                for r in rules {
                    self.give(&r.gives);
                    let empty = matches!(self.step_row(idx), Some(What::Step { out, .. }) if out.is_empty());
                    if let Some(reply) = &r.reply
                        && empty
                        && !l.stop
                        && !end
                    {
                        self.out(idx, format!("{}: \u{201c}{reply}\u{201d}", t.who));
                    }
                }
                if l.stop {
                    self.give("stopped");
                }
            }
            Verb::Think => {
                if let Some(r) = t.thinks.iter().find(|r| self.fits(r, all)) {
                    for o in self.all(&r.out) {
                        self.out(idx, o);
                    }
                    self.give(&r.gives);
                    self.take(&r.takes);
                }
            }
            Verb::Plan => {
                let stages = ctx.node.map_or(0, |n| n.stages.len());
                let n = if stages > 0 {
                    stages
                } else {
                    PLAN.split(all).filter(|x| !norm(x).is_empty()).count()
                };
                self.out(
                    idx,
                    if n > 1 {
                        format!("A plan, in {n} steps.")
                    } else {
                        "A plan.".to_string()
                    },
                );
                self.give("planned");
            }
        }
    }

    fn is_end(&self, l: &Line, ctx: Ctx<'_>) -> bool {
        !ctx.inside
            && l.verb == Some(Verb::Say)
            && self.top_line(l)
            && (l.stop
                || (l.number.is_some() && l.number == self.last_say)
                || DONE.is_match(&l.rest))
    }

    /// Whether a line is a step at the top of the flow, in no block.
    fn top_line(&self, l: &Line) -> bool {
        l.number.is_some_and(|n| {
            self.flow
                .tree
                .iter()
                .any(|x| matches!(x, Node::Step(s) if s.line == n && s.top))
        })
    }

    // ---------- something happens ----------

    fn happens(&self, instead: bool, l: &Line, idx: usize) -> Option<&'t Happening> {
        let Some(What::Step {
            file, who, rule, ..
        }) = self.events.get(idx).map(|e| &e.what)
        else {
            return None;
        };
        self.task.happens.iter().find(|e| {
            e.instead == instead
                && !self.fired.contains(&e.id)
                && e.whatif
                    .as_ref()
                    .is_none_or(|w| self.course.whatif.as_ref() == Some(w))
                && e.on.is_none_or(|v| l.verb == Some(v))
                && e.file.as_ref().is_none_or(|f| file.as_ref() == Some(f))
                && e.to.as_ref().is_none_or(|t| who.as_ref() == Some(t))
                && e.rule.as_ref().is_none_or(|r| rule.as_ref() == Some(r))
                && self.holds(&e.cond)
        })
    }

    fn fire<'a>(&mut self, e: &'t Happening, l: &'a Line, idx: usize, ctx: Ctx<'a>) {
        let t = self.task;
        self.fired.insert(e.id.clone());
        self.give(&e.gives);
        self.met.push(e.id.clone());
        let (row_file, row_who) = match self.events.get(idx).map(|x| &x.what) {
            Some(What::Step { file, who, .. }) => (file.clone(), who.clone()),
            _ => (None, None),
        };
        let says = self
            .first(&e.says)
            .replace("{file}", row_file.as_deref().unwrap_or("it"))
            .replace("{who}", row_who.as_deref().unwrap_or(&t.who));
        let block = self
            .whens
            .iter()
            .copied()
            .find(|b| t.happening_for(&b.condition).is_some_and(|x| x.id == e.id));
        let d = ctx.depth;
        self.it =
            e.it.as_deref()
                .and_then(|f| t.file(f))
                .or_else(|| row_file.as_deref().and_then(|f| t.file(f)))
                .or(self.it);
        let on = l.number.or(ctx.at);
        let happening = |how| What::Happening {
            id: e.id.clone(),
            title: e.title.clone(),
            says: says.clone(),
            how,
            on,
        };
        if let Some(b) = block {
            self.handled.insert(e.id.clone(), Handled::Flow(b.line));
            self.ran.insert(b.line);
            self.push(Some(b.line), d, happening(How::Flow));
            let inner = Ctx {
                depth: d + 1,
                by: By::You,
                event: Some(e),
                inside: true,
                trigger: Some(l),
                at: None,
                hook: false,
                node: None,
            };
            self.body(&b.body, inner);
            return;
        }
        if self.course.stop && !self.course.left.contains(&e.id) && ctx.by != By::Standard {
            self.push(None, d, happening(How::Stop));
            let (head, body) = t.offer(e);
            let after = self
                .flow
                .top_of(on.unwrap_or(1))
                .map_or(on.unwrap_or(1), Node::last_line);
            self.stop = Some(Stop {
                happening: e.id.clone(),
                line: on,
                step: norm(uncommented(&l.raw)),
                head,
                body,
                after,
            });
            return;
        }
        self.handled.insert(e.id.clone(), Handled::Standard);
        self.push(None, d, happening(How::Standard));
        let step = norm(uncommented(&l.raw));
        for s in &e.standard {
            if !self.live() {
                return;
            }
            let raw = s
                .replace("{step}", &step)
                .replace("{file}", row_file.as_deref().unwrap_or(""));
            let (line, _) = read(&raw, None, &self.names);
            let inner = Ctx {
                depth: d + 1,
                by: By::Standard,
                event: Some(e),
                inside: true,
                trigger: Some(l),
                at: on,
                hook: false,
                node: None,
            };
            self.step(&line, inner, None);
        }
    }

    fn hook(
        &mut self,
        b: &Block,
        kw: Keyword,
        ctx: Ctx<'_>,
        holds: Option<bool>,
        known: Option<bool>,
    ) {
        self.ran.insert(b.line);
        let text = self
            .flow
            .line(b.line)
            .map_or(String::new(), |l| norm(uncommented(&l.raw)));
        self.push(
            Some(b.line),
            ctx.depth,
            What::Hook {
                keyword: kw,
                text,
                holds,
                known,
            },
        );
    }

    /// The blocks of a kind that run round a step of this kind.
    fn round(&self, list: &[&'t Block], trig: Trigger) -> Vec<&'t Block> {
        list.iter()
            .copied()
            .filter(|b| trigger_of(&b.condition) == Some(trig))
            .collect()
    }

    fn step<'a>(&mut self, l: &'a Line, ctx: Ctx<'a>, node: Option<&'a Step>) {
        if !self.live() || ctx.depth > DEEPEST {
            return;
        }
        let end = self.is_end(l, ctx);
        let trig = if l.stop {
            None
        } else if end {
            Some(Trigger::Say)
        } else if l.verb == Some(Verb::Say) {
            None
        } else {
            l.verb.map(Trigger::Verb)
        };
        if let Some(tr) = trig
            && !ctx.hook
        {
            for b in self.round(&self.befores.clone(), tr) {
                if !self.live() {
                    return;
                }
                self.hook(b, Keyword::Before, ctx, None, None);
                self.body(&b.body, Self::hooked(ctx));
            }
        }
        if !self.live() {
            return;
        }
        // Work handed off: what the flow does as it hands it, first.
        if l.verb == Some(Verb::Hand) && !ctx.hook {
            for b in self.hand_offs.clone() {
                if !self.live() {
                    return;
                }
                self.hook(b, Keyword::When, ctx, None, None);
                self.body(&b.body, Self::hooked(ctx));
            }
            if !self.live() {
                return;
            }
        }
        let c2 = Ctx { node, ..ctx };
        let a = self.aim(l, c2);
        let idx = self.push(
            l.number,
            ctx.depth,
            What::Step {
                by: ctx.by,
                verb: l.verb.unwrap_or(Verb::Think),
                inferred: l.inferred,
                text: norm(uncommented(&l.raw)),
                out: Vec::new(),
                file: a.file.map(|f| f.name.clone()),
                who: a.who.clone(),
                rule: a.id(),
                lamps: None,
                failed: false,
                missed: false,
                read_first: None,
                blocked: false,
            },
        );
        if let Some(n) = l.number {
            self.ran.insert(n);
        }
        if let Some(n) = node {
            self.ran.extend(n.stages.iter().copied());
        }
        if let Some(e) = self.happens(true, l, idx) {
            if let Some(What::Step { blocked, .. }) = self.step_row(idx) {
                *blocked = true;
            }
            self.fire(e, l, idx, ctx);
            if !self.live() {
                return;
            }
        } else {
            self.apply(l, idx, c2, &a);
            if let Some(e) = self.happens(false, l, idx) {
                self.fire(e, l, idx, ctx);
            }
            if !self.live() {
                return;
            }
            // A helper reported back: what the flow does with its report.
            if l.verb == Some(Verb::Hand) && !ctx.hook {
                for b in self.reports.clone() {
                    if !self.live() {
                        return;
                    }
                    self.hook(b, Keyword::When, ctx, None, None);
                    self.body(&b.body, Self::hooked(ctx));
                }
                if !self.live() {
                    return;
                }
            }
            // A `when` about how things stand, not about a happening: it
            // runs once, when that comes true.
            for b in self.whens.clone() {
                let about_helpers = self
                    .hand_offs
                    .iter()
                    .chain(&self.reports)
                    .any(|h| h.line == b.line);
                if !self.live()
                    || self.when_done.contains(&b.line)
                    || self.task.happening_for(&b.condition).is_some()
                    || about_helpers
                {
                    continue;
                }
                let Some((cond, on)) = self.cond_of(&b.condition) else {
                    continue;
                };
                if !self.holds(&cond) || on.is_some_and(|v| l.verb != Some(v)) {
                    continue;
                }
                self.when_done.insert(b.line);
                self.hook(b, Keyword::When, ctx, None, None);
                let inner = Ctx {
                    depth: ctx.depth + 1,
                    by: By::You,
                    event: None,
                    inside: true,
                    trigger: None,
                    at: None,
                    hook: ctx.hook,
                    node: None,
                };
                self.body(&b.body, inner);
            }
        }
        if !self.live() {
            return;
        }
        if let Some(tr) = trig
            && !ctx.hook
            && !end
        {
            for b in self.round(&self.afters.clone(), tr) {
                if !self.live() {
                    return;
                }
                self.hook(b, Keyword::After, ctx, None, None);
                self.body(&b.body, Self::hooked(ctx));
            }
        }
        if !self.live() {
            return;
        }
        if l.stop {
            self.halted = true;
            return;
        }
        if end {
            self.done = true;
        }
    }

    /// Where the steps of a `before` or `after` block run.
    fn hooked(ctx: Ctx<'_>) -> Ctx<'static> {
        Ctx {
            depth: ctx.depth + 1,
            by: By::You,
            event: None,
            inside: true,
            trigger: None,
            at: None,
            hook: true,
            node: None,
        }
    }

    fn body<'a>(&mut self, list: &'a [Node], ctx: Ctx<'a>) {
        let nodes: Vec<&Node> = list.iter().collect();
        self.nodes(&nodes, ctx);
    }

    fn nodes<'a>(&mut self, list: &[&'a Node], ctx: Ctx<'a>) {
        if ctx.depth > DEEPEST {
            return;
        }
        for node in list {
            if !self.live() {
                return;
            }
            match node {
                Node::Step(s) => {
                    let flow = self.flow;
                    if let Some(l) = flow.line(s.line) {
                        self.step(l, ctx, Some(s));
                    }
                }
                Node::Block(b) if b.keyword == Keyword::If => {
                    let cond = self.cond_of(&b.condition);
                    // What can't be read is taken as so. `unless` runs its
                    // steps when it isn't (the prototype read it as `if`).
                    let so = cond.as_ref().is_none_or(|(c, _)| self.holds(c));
                    let yes = so != b.unless;
                    self.hook(b, Keyword::If, ctx, Some(yes), Some(cond.is_some()));
                    let deeper = Ctx {
                        depth: ctx.depth + 1,
                        ..ctx
                    };
                    if yes {
                        self.body(&b.body, deeper);
                    } else if let Some(o) = &b.otherwise {
                        self.ran.insert(o.line);
                        self.body(&o.body, deeper);
                    }
                }
                Node::Block(b) if b.keyword == Keyword::AtOnce => {
                    // Work handed off together: each `hand` in it, in turn.
                    self.hook(b, Keyword::AtOnce, ctx, None, None);
                    self.give("atonce");
                    self.body(
                        &b.body,
                        Ctx {
                            depth: ctx.depth + 1,
                            ..ctx
                        },
                    );
                }
                Node::Block(b) if !b.top || ctx.inside => {
                    // A `when`, `before` or `after` inside another block is
                    // read as a plain run of steps.
                    self.ran.insert(b.line);
                    self.body(
                        &b.body,
                        Ctx {
                            depth: ctx.depth + 1,
                            ..ctx
                        },
                    );
                }
                Node::Block(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task() -> Task {
        let mut t: Task = serde_json::from_str(
            r#"{"title":"T","size":"small","who":"Sam","ask":"Fix it.","brief":"b",
                "people":[{"name":"Sam"}],"tools":["read","edit","run","ask","think","say"],
                "files":[{"name":"a.rs","shows":["A file."]}],
                "asks":[{"id":"what","to":"Sam","plain":true,"answer":["This."],"gives":"k.what"}],
                "edits":[{"id":"fix","file":"a.rs","plain":true,"out":["fixed"],"gives":"fixed"}],
                "tests":[{"name":"t","red":"fixed !expect"}]}"#,
        )
        .unwrap();
        t.standard = "say: Done.".into();
        t
    }

    fn said(r: &Run) -> Vec<String> {
        r.events
            .iter()
            .filter_map(|e| match &e.what {
                What::Step {
                    verb: Verb::Say,
                    text,
                    ..
                } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn unless_is_if_the_other_way_round() {
        let t = task();
        let flow = "edit a.rs\nrun the tests\nunless the tests pass:\n    say: still red\notherwise:\n    say: green\nsay: Done.";
        let r = run(&t, flow, &Course::main());
        assert_eq!(said(&r), ["say: still red", "say: Done."]);
        let flow = "run the tests\nunless the tests pass:\n    say: still red\nsay: Done.";
        assert_eq!(said(&run(&t, flow, &Course::main())), ["say: Done."]);
    }

    #[test]
    fn check_with_someone_is_an_ask() {
        let t = task();
        let r = run(
            &t,
            "check with Sam: which file?\nsay: Done.",
            &Course::main(),
        );
        assert!(matches!(
            &r.events[0].what,
            What::Step {
                verb: Verb::Ask,
                inferred: true,
                ..
            }
        ));
        assert!(r.done && r.flags.iter().any(|f| f == "k.what"));
    }

    fn helpers() -> Task {
        let mut t: Task = serde_json::from_str(
            r#"{"title":"T","size":"small","who":"Sam","ask":"Do it.","brief":"b",
                "people":[{"name":"Sam"}],"tools":["read","edit","run","ask","think","plan","hand","say"],
                "files":[{"name":"invoice.rs","shows":["An invoice."]}],
                "says":[{"id":"briefed","match":"done looks like","gives":"briefed"}],
                "edits":[{"id":"once","file":"invoice.rs","plain":true,"out":["the year once"],"gives":"fixed"}],
                "hands":[{"id":"done","plain":true,
                    "answer":[{"if":"briefed","text":"Day first in 41 files. invoice.rs needs a look."},"Done. 41 files changed."],
                    "gives":"h.done",
                    "changes":["41 files: dates day first.",{"if":"!fixed","text":"invoice.rs prints the year twice."}]}]}"#,
        )
        .unwrap();
        t.standard = "hand a helper: dates day first\nsay: Done.".into();
        t
    }

    /// Each step's words and what came back, and each block that ran.
    fn shown(r: &Run) -> Vec<String> {
        r.events
            .iter()
            .filter_map(|e| match &e.what {
                What::Step { text, out, .. } => Some(format!("{text} -> {}", out.join(" | "))),
                What::Hook { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn work_handed_to_a_helper_comes_back_as_its_report() {
        let t = helpers();
        let r = run(
            &t,
            "hand a helper: dates day first\nsay: Done.",
            &Course::main(),
        );
        assert_eq!(
            shown(&r),
            [
                "hand a helper: dates day first -> Helper: \u{201c}Done. 41 files changed.\u{201d}",
                "say: Done. -> ",
            ]
        );
        assert!(r.done);
        assert!(r.flags.iter().any(|f| f == "h.done"));
        assert!(r.flags.iter().any(|f| f == "handed"));
    }

    #[test]
    fn what_a_helper_changed_is_read_after_it_reports_back() {
        let t = helpers();
        // Before anything is handed off, there's nothing of a helper's.
        let r = run(&t, "read its changes\nsay: Done.", &Course::main());
        assert_eq!(
            shown(&r)[0],
            "read its changes -> Nothing here by that name."
        );
        assert!(!r.flags.iter().any(|f| f == "reviewed"));
        let r = run(
            &t,
            "hand a helper: dates\nread what it changed\nsay: Done.",
            &Course::main(),
        );
        assert_eq!(
            shown(&r)[1],
            "read what it changed -> 41 files: dates day first. | invoice.rs prints the year twice."
        );
        assert!(r.flags.iter().any(|f| f == "reviewed"));
    }

    #[test]
    fn blocks_run_as_work_is_handed_off_and_as_a_helper_reports_back() {
        let t = helpers();
        let flow = "hand a helper: dates day first\n\nwhen you hand work off:\n    say what done looks like\n\nwhen a helper reports back:\n    read its changes first\n    edit invoice.rs: print the year once\n\nsay: Done.";
        let r = run(&t, flow, &Course::main());
        assert_eq!(
            shown(&r),
            [
                "when you hand work off:",
                "say what done looks like -> ",
                "hand a helper: dates day first -> Helper: \u{201c}Day first in 41 files. invoice.rs needs a look.\u{201d}",
                "when a helper reports back:",
                "read its changes first -> 41 files: dates day first. | invoice.rs prints the year twice.",
                "edit invoice.rs: print the year once -> read invoice.rs first, as agents must | the year once",
                "say: Done. -> ",
            ]
        );
        assert!(r.done);
        // The blocks ran, and nothing else read them as how things stand.
        assert!(r.ran.contains(&4) && r.ran.contains(&7));
    }

    #[test]
    fn at_once_hands_off_each_in_turn() {
        let t = helpers();
        let flow = "at once:\n    hand a helper: dates in src/\n    hand a helper: dates in reports/\nsay: Done.";
        let r = run(&t, flow, &Course::main());
        let reports = r
            .events
            .iter()
            .filter(|e| {
                matches!(
                    &e.what,
                    What::Step {
                        verb: Verb::Hand,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(reports, 2);
        assert!(r.flags.iter().any(|f| f == "atonce"));
        assert_eq!(r.ran, [1, 2, 3, 4]);
        assert!(matches!(
            &r.events[0].what,
            What::Hook {
                keyword: Keyword::AtOnce,
                ..
            }
        ));
    }

    #[test]
    fn a_helper_by_name_takes_work_handed_to_any() {
        let mut t = helpers();
        t.people.push(crate::task::Person {
            name: "helper-1".into(),
            about: String::new(),
            helper: true,
        });
        let r = run(&t, "hand a helper: dates\nsay: Done.", &Course::main());
        assert_eq!(
            shown(&r)[0],
            "hand a helper: dates -> helper-1: \u{201c}Done, I think.\u{201d}"
        );
    }

    #[test]
    fn a_run_without_a_say_does_not_end() {
        let r = run(&task(), "read a.rs", &Course::main());
        assert!(!r.done && r.stop.is_none());
        assert_eq!(r.ran, [1]);
    }
}
