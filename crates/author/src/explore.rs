//! `kelve-author explore`: can every ending, happening, rule, text and
//! failing test of a task be reached? A witness flow for each, and why the
//! rest can't be.
//!
//! Running every short flow doesn't scale (depth 3 on A late fee was
//! 138,584 runs and missed two endings that need six steps). So the
//! explorer searches over the world's state, its flags and which
//! happenings have happened, not over flow text. Each move is one step,
//! run by the real world (`core::world::run`) from that state, injected
//! as the task's starting flags; when something happens, each way of
//! meeting it is a branch (Standard's way, the offered block, or a block
//! of one of the task's own steps, perhaps ending in `stop`). A first,
//! shallow search covers what's near; then, for each target left, a deeper
//! one keeps only the flags that target's condition can come to depend on,
//! planning backwards from it, so states that differ in nothing that
//! matters are one. Every plan is then written as a flow and run whole, to
//! confirm it: a plan the real run disagrees with is reported, since it
//! means the matching does something the author didn't expect.

use crate::check;
use crate::disk::Disk;
use crate::flags::{Eval, literals, uses};
use crate::report::{emit, misuse};
use crate::sandbox::{self, MARK};
use kelve_core::flow::Verb;
use kelve_core::task::{Mode, Task, Text, pattern_fits, rule_lists};
use kelve_core::world::{self, Course, Run, What};
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet};
use std::process::ExitCode;
use std::rc::Rc;

#[derive(clap::Args, Debug)]
pub struct Args {
    /// The task to explore.
    pub task: String,
    /// Only this target: ending:3, happening:red, rule:asks/rate,
    /// text:/files/1/shows/2 or test:statement_total.
    #[arg(long)]
    pub target: Option<String>,
    /// Every witness, not only the endings' and happenings'.
    #[arg(long)]
    pub detail: bool,
    /// The most steps a witness may take.
    #[arg(long, default_value_t = 9)]
    pub depth: usize,
}

/// The most states the first, shallow search keeps, and how deep it goes.
const NEAR_STATES: usize = 300;
const NEAR_DEPTH: usize = 2;
/// The most states a search for one target keeps, and the most runs it
/// makes, so a target that can't be reached is said to be in seconds.
const FAR_STATES: usize = 2500;
const FAR_RUNS: usize = 30_000;

/// Something to reach.
#[derive(Clone, Debug)]
pub struct Target {
    pub id: String,
    pub what: String,
    /// Only in this course: a happening of a what-if.
    pub course: Option<String>,
    /// What must hold, and what must not (each a condition), for it.
    pub all: String,
    pub none: Vec<String>,
    pub kind: Kind,
}

impl Target {
    /// What it needs, said as conditions are written.
    pub fn needs(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        let all = self.all.split_whitespace().collect::<Vec<_>>().join(" ");
        if !all.is_empty() {
            parts.push(all);
        }
        for n in self.none.iter().filter(|n| !n.trim().is_empty()) {
            parts.push(format!("not ({})", n.trim()));
        }
        parts.join(", and ")
    }

    /// How far a state is from it: what must hold and doesn't, and what
    /// mustn't and does.
    fn distance(&self, eval: &Eval<'_>, flags: &BTreeSet<String>) -> usize {
        let unmet = literals(&self.all)
            .filter(|(yes, f)| {
                let lit = if *yes { f.to_string() } else { format!("!{f}") };
                !eval.holds(flags, &lit)
            })
            .count();
        let held = self.none.iter().filter(|n| eval.holds(flags, n)).count();
        unmet + held
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Ending(usize),
    Happening(String),
    Rule(String),
    /// A text, as the pieces between its `{file}` and `{who}`, made plain.
    Text(Vec<String>),
    Test(String),
}

fn text_of(t: &Text) -> (&str, &str) {
    match t {
        Text::Plain(s) => (s.as_str(), ""),
        Text::If { cond, text } => (text.as_str(), cond.as_str()),
    }
}

/// Each text of a list as a target: shown when its owner's condition and
/// its own hold (and, where only the first that holds is shown, none
/// before it).
fn texts(
    out: &mut Vec<Target>,
    list: &[Text],
    at: &str,
    owner: &str,
    first_only: bool,
    course: Option<String>,
) {
    for (j, x) in list.iter().enumerate() {
        let (text, cond) = text_of(x);
        let none: Vec<String> = if first_only {
            list[..j].iter().map(|y| text_of(y).1.to_string()).collect()
        } else {
            Vec::new()
        };
        out.push(Target {
            id: format!("text:{at}/{j}"),
            what: text.to_string(),
            course: course.clone(),
            all: format!("{owner} {cond}"),
            none,
            kind: Kind::Text(sandbox::pieces(text)),
        });
    }
}

/// Every target in a task.
pub fn targets(t: &Task) -> Vec<Target> {
    let mut out = Vec::new();
    for (i, e) in t.endings.iter().enumerate() {
        out.push(Target {
            id: format!("ending:{i}"),
            what: e.line.clone(),
            course: None,
            all: e.cond.clone(),
            none: t.endings[..i].iter().map(|e| e.cond.clone()).collect(),
            kind: Kind::Ending(i),
        });
    }
    for e in &t.happens {
        out.push(Target {
            id: format!("happening:{}", e.id),
            what: e.title.clone(),
            course: e.whatif.clone(),
            all: e.cond.clone(),
            none: Vec::new(),
            kind: Kind::Happening(e.id.clone()),
        });
    }
    for r in sandbox::rules(t) {
        let all = match r.list {
            "inside" => t.happens[r.index].cond.clone(),
            list => rule_lists(t)
                .iter()
                .find(|(l, _)| *l == list)
                .map(|(_, rules)| rules[r.index].cond.clone())
                .unwrap_or_default(),
        };
        let course = match r.list {
            "inside" => t.happens[r.index].whatif.clone(),
            _ => None,
        };
        out.push(Target {
            id: format!("rule:{}", r.name),
            what: r.name.clone(),
            course,
            all,
            none: Vec::new(),
            kind: Kind::Rule(r.mark.clone()),
        });
    }
    for (i, f) in t.files.iter().enumerate() {
        texts(
            &mut out,
            &f.shows,
            &format!("/files/{i}/shows"),
            "",
            false,
            None,
        );
    }
    for (list, rules) in rule_lists(t) {
        for (i, r) in rules.iter().enumerate() {
            texts(
                &mut out,
                &r.out,
                &format!("/{list}/{i}/out"),
                &r.cond,
                true,
                None,
            );
            let at = format!("/{list}/{i}/answer");
            texts(&mut out, &r.answer, &at, &r.cond, true, None);
        }
    }
    for (i, e) in t.happens.iter().enumerate() {
        let at = format!("/happens/{i}/says");
        texts(&mut out, &e.says, &at, &e.cond, true, e.whatif.clone());
    }
    for x in t.tests.iter().flatten() {
        if x.red.as_deref().is_some_and(|r| !r.is_empty()) {
            out.push(Target {
                id: format!("test:{}", x.name),
                what: format!("{} fails", x.name),
                course: None,
                all: format!("{} {}", x.cond, x.red.clone().unwrap_or_default()),
                none: x.off.iter().cloned().collect(),
                kind: Kind::Test(x.name.clone()),
            });
        }
    }
    out
}

/// How a happening is met in a plan.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Body {
    /// No block: Standard's way.
    Standard,
    Steps(Vec<String>),
}

/// A state of the world: its flags, and which happenings have happened.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct State {
    flags: Vec<String>,
    fired: u64,
}

/// A state reached, and the move that reached it.
#[derive(Clone, Debug)]
struct Node {
    state: State,
    parent: Option<usize>,
    step: String,
    block: Option<(usize, Body)>,
    depth: usize,
}

/// A target reached: the node it was reached from, and the last move.
#[derive(Clone, Debug)]
struct Found {
    from: Option<usize>,
    step: Option<String>,
    block: Option<(usize, Body)>,
    /// The flow ends with this move: an end, or a block that stops.
    ends: bool,
    /// The step that ends the flow, if it's one of its own.
    end: Option<String>,
    course: Option<String>,
}

/// One way a move went: how the happening it met was met, the state it
/// left, and the targets it reached.
#[derive(Clone, Debug)]
struct Outcome {
    block: Option<(usize, Body)>,
    next: State,
    hits: Vec<usize>,
    halted: bool,
}

struct Explorer<'t> {
    task: &'t Task,
    /// Every target in the task.
    all: Vec<Target>,
    /// Moves already made, from a state, by the step's place in `steps`.
    moved: HashMap<(State, usize), Rc<Vec<Outcome>>>,
    /// Ends already tried, from a state, by the end's place in `ends`.
    ended: HashMap<(State, usize), Rc<Vec<usize>>>,
    whatif: Option<String>,
    base: Task,
    variants: HashMap<u64, Task>,
    steps: Vec<String>,
    ends: Vec<String>,
    bodies: Vec<Vec<Body>>,
    nodes: Vec<Node>,
    runs: usize,
}

/// A few words that reach no rule of these patterns.
fn neutral<'a>(patterns: impl Iterator<Item = &'a str> + Clone) -> &'static str {
    [
        "anything else?",
        "a quick question",
        "one more thing",
        "hmm",
    ]
    .into_iter()
    .find(|w| !patterns.clone().any(|p| pattern_fits(p, w)))
    .unwrap_or("anything else?")
}

/// The steps plans are made of: reading each file, running the tests, each
/// rule's first example (or a plain step for a rule with no words), and a
/// plain question for each person; and the ways a flow can end.
pub fn catalogue(t: &Task) -> (Vec<String>, Vec<String>) {
    let gives = |v: Verb| t.tools.contains(&v);
    let mut steps: Vec<String> = Vec::new();
    let mut ends: Vec<String> = vec!["say: Done.".to_string()];
    if gives(Verb::Read) {
        steps.extend(t.files.iter().map(|f| format!("read {}", f.name)));
    }
    if gives(Verb::Run) && t.tests.is_some() {
        steps.push("run the tests".to_string());
    }
    for (list, rules) in rule_lists(t) {
        for r in rules {
            let step = match r.examples.first() {
                Some(e) => e.clone(),
                None => match (list, &r.to, &r.file) {
                    ("asks", Some(to), _) => {
                        let pats = t
                            .asks
                            .iter()
                            .filter(|x| x.to.as_deref().is_none_or(|w| w == to))
                            .filter_map(|x| x.pattern.as_deref());
                        format!("ask {to}: {}", neutral(pats))
                    }
                    ("hands", Some(to), _) => format!("hand {to}: this"),
                    ("edits", _, Some(f)) => format!("edit {f}"),
                    _ => continue,
                },
            };
            if list == "says" {
                ends.push(step.clone());
            }
            steps.push(step);
        }
    }
    for p in &t.people {
        let (verb, list) = if p.helper {
            (Verb::Hand, &t.hands)
        } else {
            (Verb::Ask, &t.asks)
        };
        if !gives(verb) {
            continue;
        }
        let pats = list
            .iter()
            .filter(|x| x.to.as_deref().is_none_or(|w| w == p.name))
            .filter_map(|x| x.pattern.as_deref());
        steps.push(format!("{} {}: {}", verb.name(), p.name, neutral(pats)));
    }
    if gives(Verb::Plan) {
        steps.push("plan: read; then edit".to_string());
    }
    if gives(Verb::Say) {
        ends.push("stop".to_string());
    }
    let mut seen = HashSet::new();
    steps.retain(|s| seen.insert(s.clone()));
    let mut seen = HashSet::new();
    ends.retain(|s| seen.insert(s.clone()));
    (steps, ends)
}

fn block(when: &str, lines: &[String]) -> String {
    let mut s = format!("when {when}:");
    for l in lines {
        s.push_str("\n    ");
        s.push_str(l);
    }
    s
}

/// Whether a block ends the flow.
fn halts(b: &Option<(usize, Body)>) -> bool {
    matches!(b, Some((_, Body::Steps(lines))) if lines.iter().any(|l| l == "stop"))
}

/// What a run reached, of some targets: their places in the list.
fn reached(targets: &[Target], run: &Run, ended: bool) -> Vec<usize> {
    let shown: Vec<String> = sandbox::shown(&run.events)
        .into_iter()
        .map(kelve_core::flow::norm)
        .collect();
    let failed: Vec<&str> = run
        .events
        .iter()
        .filter_map(|e| match &e.what {
            What::Step {
                out, failed: true, ..
            } => out
                .iter()
                .find_map(|o| o.split_once(" failed: ").map(|(_, names)| names)),
            _ => None,
        })
        .flat_map(|names| names.split(", "))
        .collect();
    targets
        .iter()
        .enumerate()
        .filter(|(_, t)| match &t.kind {
            Kind::Ending(i) => ended && run.ending.as_ref().is_some_and(|e| e.index == *i),
            Kind::Happening(id) => run.met.contains(id),
            Kind::Rule(mark) => run.flags.contains(mark),
            Kind::Text(pieces) => shown
                .iter()
                .any(|s| pieces.iter().all(|p| s.contains(p.as_str()))),
            Kind::Test(name) => failed.contains(&name.as_str()),
        })
        .map(|(i, _)| i)
        .collect()
}

/// The flags a condition can come to depend on: its own, those of whatever
/// sets or clears them and when, the tests' when it turns on red or green,
/// and every happening's.
fn relevant(t: &Task, x: &Target) -> BTreeSet<String> {
    let mut r: BTreeSet<String> = std::iter::once(x.all.as_str())
        .chain(x.none.iter().map(String::as_str))
        .flat_map(literals)
        .map(|(_, f)| f.to_string())
        .collect();
    for e in &t.happens {
        r.extend(literals(&e.cond).map(|(_, f)| f.to_string()));
        if let Some(to) = &e.to {
            r.insert(format!("away.{to}"));
        }
    }
    let tests: Vec<String> = t
        .tests
        .iter()
        .flatten()
        .flat_map(|x| {
            [Some(&x.cond), x.red.as_ref(), x.off.as_ref()]
                .into_iter()
                .flatten()
                .flat_map(|c| literals(c).map(|(_, f)| f.to_string()))
                .collect::<Vec<_>>()
        })
        .collect();
    loop {
        let before = r.len();
        if r.contains("red") || r.contains("green") {
            r.extend(tests.iter().cloned());
            r.insert("ran".to_string());
        }
        let now: Vec<String> = r.iter().cloned().collect();
        for f in now {
            let touches = |s: &str| s.split(' ').any(|g| g == f);
            for (_, rules) in rule_lists(t) {
                for x in rules {
                    if touches(&x.gives) || touches(&x.takes) {
                        r.extend(literals(&x.cond).map(|(_, g)| g.to_string()));
                        if let Some(to) = &x.to {
                            r.insert(format!("away.{to}"));
                        }
                    }
                }
            }
            for e in &t.happens {
                if touches(&e.gives) {
                    r.extend(literals(&e.cond).map(|(_, g)| g.to_string()));
                }
            }
        }
        if r.len() == before {
            break;
        }
    }
    r
}

type Key = (Vec<String>, u64);
type Hits = HashMap<String, Found>;

impl<'t> Explorer<'t> {
    fn new(t: &'t Task, whatif: Option<String>) -> Explorer<'t> {
        let mut base = sandbox::marked(t);
        for w in &mut base.whatifs {
            // The what-if's flags are in the first state; a later state
            // mustn't have them again.
            w.sets.clear();
        }
        let (mut steps, ends) = catalogue(t);
        // A step that ends a flow wherever it is ("say: Done. …") can only
        // come last.
        steps.retain(|s| {
            let r = world::run(&base, &format!("{s}\nsay: and more"), &Course::default());
            r.events
                .iter()
                .any(|e| e.line == Some(2) && matches!(e.what, What::Step { .. }))
        });
        let says: Vec<&String> = ends.iter().filter(|e| e.starts_with("say")).collect();
        let bodies = t
            .happens
            .iter()
            .map(|e| {
                // Meeting it: Standard's way, the offered block, a note and
                // nothing more, stopping, or saying so and stopping. A block
                // of any other one step is that step taken next, which the
                // search already tries.
                let mut b = vec![
                    Body::Standard,
                    Body::Steps(t.offer(e).1),
                    Body::Steps(vec!["think: noted".to_string()]),
                    Body::Steps(vec!["stop".to_string()]),
                ];
                for s in &says {
                    b.push(Body::Steps(vec![(*s).clone(), "stop".to_string()]));
                }
                if e.inside.ask.is_some() {
                    let who = e.to.clone().unwrap_or_else(|| t.who.clone());
                    b.push(Body::Steps(vec![format!("ask {who}: what now?")]));
                }
                if e.inside.edit.is_some() {
                    b.push(Body::Steps(vec!["edit it".to_string()]));
                }
                if e.inside.say.is_some() {
                    let said = "say: I found something".to_string();
                    b.push(Body::Steps(vec![said.clone()]));
                    b.push(Body::Steps(vec![said, "stop".to_string()]));
                }
                let mut seen = HashSet::new();
                b.retain(|x| seen.insert(x.clone()));
                b
            })
            .collect();
        Explorer {
            task: t,
            all: targets(t),
            moved: HashMap::new(),
            ended: HashMap::new(),
            whatif,
            base,
            variants: HashMap::new(),
            steps,
            ends,
            bodies,
            nodes: Vec::new(),
            runs: 0,
        }
    }

    fn root(&self) -> State {
        let mut flags: BTreeSet<String> = self
            .task
            .starts
            .split(' ')
            .filter(|f| !f.is_empty())
            .map(str::to_string)
            .collect();
        if let Some(w) = self
            .whatif
            .as_ref()
            .and_then(|id| self.task.whatifs.iter().find(|w| &w.id == id))
        {
            flags.extend(
                w.sets
                    .split(' ')
                    .filter(|f| !f.is_empty())
                    .map(str::to_string),
            );
        }
        State {
            flags: flags.into_iter().collect(),
            fired: 0,
        }
    }

    /// Runs a flow from a state, in this course.
    fn run(&mut self, state: &State, text: &str, stop: bool) -> Run {
        let base = &self.base;
        let v = self.variants.entry(state.fired).or_insert_with(|| {
            let mut v = base.clone();
            for (i, e) in v.happens.iter_mut().enumerate() {
                if state.fired & (1 << i) != 0 {
                    // It has happened: it can't again.
                    e.cond = format!("{} {MARK}never", e.cond).trim().to_string();
                }
            }
            v
        });
        v.starts = state.flags.join(" ");
        self.runs += 1;
        world::run(
            v,
            text,
            &Course {
                whatif: self.whatif.clone(),
                stop,
                left: Vec::new(),
            },
        )
    }

    fn after(&self, state: &State, run: &Run) -> State {
        let mut fired = state.fired;
        for m in &run.met {
            if let Some(i) = self.task.happens.iter().position(|e| &e.id == m) {
                fired |= 1 << i;
            }
        }
        State {
            flags: sandbox::unmarked(&run.flags).cloned().collect(),
            fired,
        }
    }

    /// One step from a state: each way it can go.
    fn moves(&mut self, state: &State, step: &str) -> Vec<(Option<(usize, Body)>, Run)> {
        let first = self.run(state, step, true);
        let Some(h) = first
            .stop
            .as_ref()
            .and_then(|s| self.task.happens.iter().position(|e| e.id == s.happening))
        else {
            return vec![(None, first)];
        };
        let when = self.task.happens[h].when.clone();
        let bodies = self.bodies[h].clone();
        bodies
            .into_iter()
            .map(|b| {
                let run = match &b {
                    Body::Standard => self.run(state, step, false),
                    Body::Steps(lines) => {
                        let text = format!("{step}\n\n{}", block(&when, lines));
                        self.run(state, &text, false)
                    }
                };
                (Some((h, b)), run)
            })
            .collect()
    }

    /// The flow a target was reached by.
    fn witness(&self, f: &Found) -> Vec<String> {
        let mut moves: Vec<(String, Option<(usize, Body)>)> = Vec::new();
        if let Some(s) = &f.step {
            moves.push((s.clone(), f.block.clone()));
        }
        let mut at = f.from;
        while let Some(i) = at {
            let n = &self.nodes[i];
            if n.parent.is_some() {
                moves.push((n.step.clone(), n.block.clone()));
            }
            at = n.parent;
        }
        moves.reverse();
        let mut lines: Vec<String> = Vec::new();
        let mut blocks: Vec<String> = Vec::new();
        for (step, b) in &moves {
            lines.push(step.clone());
            if let Some((h, Body::Steps(body))) = b {
                blocks.push(block(&self.task.happens[*h].when, body));
            }
        }
        for b in blocks {
            lines.push(String::new());
            lines.extend(b.split('\n').map(str::to_string));
        }
        match (&f.end, f.ends) {
            (Some(e), _) => {
                lines.push(String::new());
                lines.push(e.clone());
            }
            (None, false) => {
                lines.push(String::new());
                lines.push("say: Done.".to_string());
            }
            (None, true) => {}
        }
        lines
    }

    fn record(&self, hits: &mut Hits, reached: &[usize], f: &Found) {
        for &i in reached {
            let t = &self.all[i];
            if t.course.is_some() && t.course != self.whatif {
                continue;
            }
            hits.entry(t.id.clone()).or_insert_with(|| f.clone());
        }
    }

    /// Each way a step from a state goes, made once.
    fn outcomes(&mut self, state: &State, si: usize) -> Rc<Vec<Outcome>> {
        let k = (state.clone(), si);
        if let Some(o) = self.moved.get(&k) {
            return o.clone();
        }
        let step = self.steps[si].clone();
        let out: Vec<Outcome> = self
            .moves(state, &step)
            .into_iter()
            .map(|(block, run)| {
                let halted = halts(&block);
                Outcome {
                    hits: reached(&self.all, &run, halted),
                    next: self.after(state, &run),
                    block,
                    halted,
                }
            })
            .collect();
        let out = Rc::new(out);
        self.moved.insert(k, out.clone());
        out
    }

    /// What ending a flow from a state reaches, tried once.
    fn end_hits(&mut self, state: &State, ei: usize) -> Rc<Vec<usize>> {
        let k = (state.clone(), ei);
        if let Some(h) = self.ended.get(&k) {
            return h.clone();
        }
        let end = self.ends[ei].clone();
        let run = self.run(state, &end, false);
        let h = Rc::new(reached(&self.all, &run, true));
        self.ended.insert(k, h.clone());
        h
    }

    /// Searches from the first state, keeping one state for each key and
    /// recording every target reached, until `want` is reached or there's
    /// nothing new within `depth` steps and `cap` states. Breadth first, so
    /// witnesses are short; or, given a target to head for, the state
    /// nearest it first.
    fn search(
        &mut self,
        hits: &mut Hits,
        key: &dyn Fn(&State) -> Key,
        depth: usize,
        cap: usize,
        want: Option<&Target>,
        budget: usize,
    ) {
        let start = self.nodes.len();
        self.nodes.push(Node {
            state: self.root(),
            parent: None,
            step: String::new(),
            block: None,
            depth: 0,
        });
        let mut seen: HashSet<Key> = HashSet::new();
        seen.insert(key(&self.nodes[start].state));
        let task = self.task;
        let eval = Eval::new(task);
        let order = |n: &Node| -> usize {
            match want {
                // Nearest first, and of those, the shortest.
                Some(w) => {
                    let flags: BTreeSet<String> = n.state.flags.iter().cloned().collect();
                    w.distance(&eval, &flags) * 4 + n.depth
                }
                None => n.depth,
            }
        };
        let mut queue: BinaryHeap<Reverse<(usize, usize)>> = BinaryHeap::new();
        queue.push(Reverse((0, start)));
        let course = self.whatif.clone();
        let done = |hits: &Hits| want.is_some_and(|w| hits.contains_key(&w.id));
        let budget = self.runs.saturating_add(budget);
        while let Some(Reverse((_, i))) = queue.pop() {
            if self.runs > budget {
                return;
            }
            let state = self.nodes[i].state.clone();
            let d = self.nodes[i].depth;
            for ei in 0..self.ends.len() {
                let h = self.end_hits(&state, ei);
                let f = Found {
                    from: Some(i),
                    step: None,
                    block: None,
                    ends: true,
                    end: Some(self.ends[ei].clone()),
                    course: course.clone(),
                };
                self.record(hits, &h, &f);
            }
            if done(hits) {
                return;
            }
            if d >= depth {
                continue;
            }
            for si in 0..self.steps.len() {
                let outcomes = self.outcomes(&state, si);
                for o in outcomes.iter() {
                    let f = Found {
                        from: Some(i),
                        step: Some(self.steps[si].clone()),
                        block: o.block.clone(),
                        ends: o.halted,
                        end: None,
                        course: course.clone(),
                    };
                    self.record(hits, &o.hits, &f);
                    if o.halted {
                        continue;
                    }
                    if seen.len() < cap && seen.insert(key(&o.next)) {
                        let node = Node {
                            state: o.next.clone(),
                            parent: Some(i),
                            step: self.steps[si].clone(),
                            block: o.block.clone(),
                            depth: d + 1,
                        };
                        let rank = order(&node);
                        self.nodes.push(node);
                        queue.push(Reverse((rank, self.nodes.len() - 1)));
                    }
                }
                if done(hits) {
                    return;
                }
            }
        }
    }
}

/// A witness made as short as it will go: each step or block it can do
/// without, taken out, so long as the flow still reaches the target.
fn shortest(marked: &Task, x: &Target, lines: &[String], course: &Course) -> (Vec<String>, usize) {
    // Pieces: a step, a block with its body, or a blank line.
    let mut pieces: Vec<Vec<String>> = Vec::new();
    for l in lines {
        if l.starts_with("    ")
            && let Some(last) = pieces.last_mut()
        {
            last.push(l.clone());
            continue;
        }
        pieces.push(vec![l.clone()]);
    }
    let text = |p: &[Vec<String>]| -> String {
        let mut out: Vec<&str> = Vec::new();
        for piece in p {
            if piece[0].is_empty() && out.last().is_none_or(|l| l.is_empty()) {
                continue;
            }
            out.extend(piece.iter().map(String::as_str));
        }
        out.join("\n").trim_end().to_string()
    };
    let mut runs = 0;
    let mut i = 0;
    while i + 1 < pieces.len() {
        if pieces[i][0].is_empty() {
            i += 1;
            continue;
        }
        let mut fewer = pieces.clone();
        fewer.remove(i);
        let run = world::run(marked, &text(&fewer), course);
        runs += 1;
        if reached(std::slice::from_ref(x), &run, true).len() == 1 {
            pieces = fewer;
        } else {
            i += 1;
        }
    }
    (
        text(&pieces).split('\n').map(str::to_string).collect(),
        runs,
    )
}

/// A target reached, as reported.
#[derive(Debug, Serialize)]
pub struct Reached {
    pub target: String,
    pub what: String,
    pub course: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub witness: Option<Vec<String>>,
}

/// A target not reached, and why.
#[derive(Debug, Serialize)]
pub struct Missed {
    pub target: String,
    pub what: String,
    pub needs: String,
    pub why: String,
}

/// A plan the real run didn't bear out.
#[derive(Debug, Serialize)]
pub struct Disagrees {
    pub target: String,
    pub what: String,
    pub course: String,
    pub witness: Vec<String>,
    pub ran_to: Option<String>,
}

/// What exploring a task found.
#[derive(Debug, Serialize)]
pub struct Explored {
    pub task: String,
    pub ok: bool,
    pub coverage: serde_json::Value,
    pub reached: Vec<Reached>,
    pub not_reached: Vec<Missed>,
    pub disagrees: Vec<Disagrees>,
    /// The last ending, when every flow lands on one before it: never
    /// heard, and only there so one always holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_unheard: Option<String>,
    pub runs: usize,
}

/// Explores a task, or one of its targets.
pub fn explore(t: &Task, only: Option<&str>, depth: usize, detail: bool) -> Explored {
    let targets: Vec<Target> = targets(t)
        .into_iter()
        .filter(|x| only.is_none_or(|o| x.id == o))
        .collect();
    let mut found: HashMap<String, (Found, Vec<String>)> = HashMap::new();
    let mut courses: Vec<Option<String>> = vec![None];
    courses.extend(t.whatifs.iter().map(|w| Some(w.id.clone())));
    let mut runs = 0;
    let u = uses(t);
    for course in courses {
        // Flags set only by another what-if (its flags, or what happens
        // only in it) can't be had in this course.
        let here = |at: &str| -> bool {
            let index = |pre: &str| {
                at.strip_prefix(pre)
                    .and_then(|r| r.split('/').next())
                    .and_then(|n| n.parse::<usize>().ok())
            };
            if let Some(i) = index("/whatifs/") {
                return t.whatifs.get(i).map(|w| &w.id) == course.as_ref();
            }
            if let Some(i) = index("/happens/") {
                return t
                    .happens
                    .get(i)
                    .is_none_or(|e| e.whatif.is_none() || e.whatif == course);
            }
            true
        };
        let others: BTreeSet<&str> = u
            .sets
            .iter()
            .filter(|(_, places)| !places.iter().any(|p| here(&p.at)))
            .map(|(f, _)| f.as_str())
            .collect();
        let left: Vec<Target> = targets
            .iter()
            .filter(|x| !found.contains_key(&x.id))
            .filter(|x| x.course.is_none() || x.course == course)
            // Nor what needs a flag nothing sets at all: there's no
            // searching for that.
            .filter(|x| {
                !literals(&x.all).any(|(yes, f)| yes && (others.contains(f) || !u.is_set(f)))
            })
            .cloned()
            .collect();
        if left.is_empty() {
            continue;
        }
        let mut ex = Explorer::new(t, course.clone());
        let mut hits = Hits::new();
        // What's near, once, in the main course; a what-if's few targets
        // of its own are each headed for directly.
        if course.is_none() {
            let full = |s: &State| (s.flags.clone(), s.fired);
            ex.search(
                &mut hits,
                &full,
                NEAR_DEPTH.min(depth),
                NEAR_STATES,
                None,
                usize::MAX,
            );
        }
        for x in &left {
            if hits.contains_key(&x.id) {
                continue;
            }
            let rel = relevant(t, x);
            let key = move |s: &State| -> Key {
                (
                    s.flags
                        .iter()
                        .filter(|f| rel.contains(*f))
                        .cloned()
                        .collect(),
                    s.fired,
                )
            };
            // In a what-if, a target that isn't its own gets a smaller
            // share: it's there only in case the main course can't.
            let budget = if course.is_some() && x.course.is_none() {
                FAR_RUNS / 3
            } else {
                FAR_RUNS
            };
            ex.search(&mut hits, &key, depth, FAR_STATES, Some(x), budget);
        }
        for (id, f) in hits {
            let w = ex.witness(&f);
            found.entry(id).or_insert((f, w));
        }
        runs += ex.runs;
    }
    // Each plan, run whole, as a flow.
    let marked = sandbox::marked(t);
    let mut reached_list = Vec::new();
    let mut disagrees = Vec::new();
    let mut not_reached = Vec::new();
    let mut fallback = None;
    for x in &targets {
        let Some((f, witness)) = found.get(&x.id) else {
            let unset: Vec<&str> = literals(&x.all)
                .filter(|(yes, f)| *yes && !u.is_set(f))
                .map(|(_, f)| f)
                .collect();
            if x.kind == Kind::Ending(t.endings.len().saturating_sub(1)) && unset.is_empty() {
                // The last ending holds always, so that one always does;
                // that every flow lands on one before it is fine.
                fallback = Some(x.what.clone());
                continue;
            }
            let why = if !unset.is_empty() {
                format!("It needs {}, which nothing sets.", unset.join(" and "))
            } else {
                format!(
                    "No flow of up to {depth} steps was found that reaches it. Look at its if, the endings or rules before it, and what sets their flags; run with --depth for a longer search."
                )
            };
            not_reached.push(Missed {
                target: x.id.clone(),
                what: x.what.clone(),
                needs: x.needs(),
                why,
            });
            continue;
        };
        let course = Course {
            whatif: f.course.clone(),
            stop: false,
            left: Vec::new(),
        };
        let (witness, tries) = shortest(&marked, x, witness, &course);
        runs += tries;
        let run = world::run(&marked, &witness.join("\n"), &course);
        runs += 1;
        let ok = reached(std::slice::from_ref(x), &run, true).len() == 1;
        let course_name = f.course.clone().unwrap_or_else(|| "main".to_string());
        if !ok {
            disagrees.push(Disagrees {
                target: x.id.clone(),
                what: x.what.clone(),
                course: course_name,
                witness,
                ran_to: run.ending.map(|e| e.line),
            });
            continue;
        }
        let show = detail || matches!(x.kind, Kind::Ending(_) | Kind::Happening(_));
        reached_list.push(Reached {
            target: x.id.clone(),
            what: x.what.clone(),
            course: course_name,
            witness: show.then_some(witness),
        });
    }
    let count = |pre: &str| {
        let of = targets.iter().filter(|x| x.id.starts_with(pre)).count();
        let got = reached_list
            .iter()
            .filter(|x| x.target.starts_with(pre))
            .count();
        serde_json::json!({ "reached": got, "of": of })
    };
    let coverage = serde_json::json!({
        "endings": count("ending:"),
        "happenings": count("happening:"),
        "rules": count("rule:"),
        "texts": count("text:"),
        "tests": count("test:"),
    });
    Explored {
        task: t.id.clone(),
        ok: not_reached.is_empty() && disagrees.is_empty(),
        coverage,
        reached: reached_list,
        not_reached,
        disagrees,
        fallback_unheard: fallback,
        runs,
    }
}

pub fn command(disk: &Disk, json: bool, a: Args) -> ExitCode {
    let content = match check::content(disk) {
        Ok(c) => c,
        Err(e) => {
            misuse(json, &e);
            return ExitCode::from(2);
        }
    };
    let Some(t) = content.task(&a.task) else {
        let made: Vec<&str> = content.tasks.iter().map(|t| t.id.as_str()).collect();
        misuse(
            json,
            &format!(
                "There's no task called {}. Made ones: {}.",
                a.task,
                made.join(", ")
            ),
        );
        return ExitCode::from(2);
    };
    if t.mode == Mode::Keys {
        misuse(
            json,
            &format!("{} is a file of prompts: it has no world to explore.", t.id),
        );
        return ExitCode::from(2);
    }
    if let Some(target) = &a.target
        && !targets(t).iter().any(|x| &x.id == target)
    {
        let ids: Vec<String> = targets(t).into_iter().map(|x| x.id).collect();
        misuse(
            json,
            &format!(
                "{} has no target {target}. Its targets: {}.",
                t.id,
                ids.join(", ")
            ),
        );
        return ExitCode::from(2);
    }
    let e = explore(t, a.target.as_deref(), a.depth, a.detail);
    emit(json, &e, || {
        let mut out = vec![format!("{}: {}", e.task, e.coverage)];
        for r in &e.reached {
            if let Some(w) = &r.witness {
                out.push(format!(
                    "reached {} ({}), in {}:\n    {}",
                    r.target,
                    r.what,
                    r.course,
                    w.join("\n    ")
                ));
            }
        }
        if let Some(f) = &e.fallback_unheard {
            out.push(format!(
                "The last ending (\"{f}\") is never heard: every flow lands on one before it."
            ));
        }
        for m in &e.not_reached {
            out.push(format!("not reached: {} ({}). {}", m.target, m.what, m.why));
        }
        for d in &e.disagrees {
            out.push(format!(
                "planned, but the run disagrees: {} ({}), in {}; it ran to {}\n    {}",
                d.target,
                d.what,
                d.course,
                d.ran_to.as_deref().unwrap_or("no ending"),
                d.witness.join("\n    ")
            ));
        }
        out.join("\n\n")
    });
    if e.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
