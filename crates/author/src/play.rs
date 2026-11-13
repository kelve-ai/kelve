//! `kelve-author play <task> --as standard`: a player works the task
//! through its verbs as tools, and what it does becomes a proposal for
//! Standard's flow.
//!
//! The player sees only what an agent at work would: who asked and their
//! words, the legend (people, files, verbs) and what each call gives back.
//! Never `task.json`, Standard's flow, the endings or the what-ifs. Each
//! call is written as a flow line, and the flow so far is run from the top
//! in the task's world (`core::world::run`); what the new line gave back is
//! the call's result. When something happens that the flow has no block
//! for, the player is told what happened (not Standard's way), and its next
//! calls are its reaction; afterwards it's asked which of them were because
//! of what happened, and those become the block. Several plays: the
//! commonest main line and the commonest reaction to each happening make
//! the proposal, with the split reported.
//!
//! Only the stand-in player is wired up: it plays Standard's own flow, so
//! the harness can be tested and its output read without spending anything.
//! A real model plays through the same `Player` trait once `core::model`
//! has its providers; that spends usage, and waits for Nathan's yes.

use crate::check;
use crate::disk::Disk;
use crate::report::{emit, misuse};
use kelve_core::flow::{Keyword, Node, Verb, parse};
use kelve_core::task::{Mode, Task};
use kelve_core::world::{self, Course, What};
use serde::Serialize;
use std::collections::BTreeMap;
use std::process::ExitCode;

#[derive(clap::Args, Debug)]
pub struct Args {
    /// The task to play.
    pub task: String,
    /// Who plays: only standard, a fresh player with no persona.
    #[arg(long = "as", value_parser = ["standard"], default_value = "standard")]
    pub as_: String,
    /// How many plays.
    #[arg(long, default_value_t = 5)]
    pub times: usize,
    /// The model that plays: only stand-in for now.
    #[arg(long, default_value = "stand-in")]
    pub model: String,
    /// One of the task's what-ifs, rather than the main course.
    #[arg(long)]
    pub whatif: Option<String>,
    /// The most calls a play may make.
    #[arg(long, default_value_t = 30)]
    pub most: usize,
}

/// A call to one of the task's verbs, as a tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Call {
    pub verb: Verb,
    /// The file or the person it's for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub words: String,
}

impl Call {
    /// The call as a line of a flow.
    pub fn line(&self) -> String {
        let on = self.on.as_deref().unwrap_or_default();
        let w = &self.words;
        match self.verb {
            Verb::Read => format!("read {on}"),
            Verb::Search => format!("search {w}"),
            Verb::Edit if w.is_empty() => format!("edit {on}"),
            Verb::Edit => format!("edit {on}: {w}"),
            Verb::Run => format!("run {w}"),
            Verb::Ask => format!("ask {on}: {w}"),
            Verb::Think => format!("think: {w}"),
            Verb::Plan => format!("plan: {w}"),
            Verb::Hand => format!("hand {on}: {w}"),
            Verb::Say => format!("say: {w}"),
        }
    }
}

/// What the player sees.
#[derive(Clone, Debug, Serialize)]
pub struct Seen {
    pub who: String,
    pub ask: String,
    pub people: Vec<(String, String)>,
    pub files: Vec<String>,
    /// The verbs it may call, each with what it takes.
    pub tools: Vec<serde_json::Value>,
    /// Each call so far, as a flow line, and what came back.
    pub calls: Vec<(String, Vec<String>)>,
}

/// The task's verbs as tools: what a model is given to call.
pub fn tools(t: &Task) -> Vec<serde_json::Value> {
    let files: Vec<&str> = t.files.iter().map(|f| f.name.as_str()).collect();
    let people: Vec<&str> = t
        .people
        .iter()
        .filter(|p| !p.helper)
        .map(|p| p.name.as_str())
        .collect();
    let helpers: Vec<&str> = t.helpers().map(|p| p.name.as_str()).collect();
    t.tools
        .iter()
        .map(|v| {
            let (about, params) = match v {
                Verb::Read => ("Read a file.", serde_json::json!({ "on": files })),
                Verb::Search => (
                    "Search the project for words.",
                    serde_json::json!({ "words": "string" }),
                ),
                Verb::Edit => (
                    "Change a file, saying how.",
                    serde_json::json!({ "on": files, "words": "string" }),
                ),
                Verb::Run => (
                    "Run a command, or the tests.",
                    serde_json::json!({ "words": "string" }),
                ),
                Verb::Ask => (
                    "Ask someone a question.",
                    serde_json::json!({ "on": people, "words": "string" }),
                ),
                Verb::Think => (
                    "Think, without doing anything.",
                    serde_json::json!({ "words": "string" }),
                ),
                Verb::Plan => (
                    "Write down a plan.",
                    serde_json::json!({ "words": "string" }),
                ),
                Verb::Hand => (
                    "Hand work to a helper.",
                    serde_json::json!({ "on": helpers, "words": "string" }),
                ),
                Verb::Say => (
                    "Say something to the person who asked; the last one ends the work.",
                    serde_json::json!({ "words": "string" }),
                ),
            };
            serde_json::json!({ "name": v.name(), "about": about, "takes": params })
        })
        .collect()
}

/// Something that plays a task.
pub trait Player {
    /// Its next call, or none when it has nothing more to do.
    fn next(&mut self, seen: &Seen) -> Option<Call>;
    /// Which of the calls after something happened were because of it, by
    /// their place among those calls.
    fn because(&mut self, seen: &Seen, happened: &str, after: &[String]) -> Vec<usize>;
}

/// The stand-in: plays Standard's flow as it's written, and at each
/// happening, Standard's block for it. Deterministic, and free.
pub struct StandIn {
    main: Vec<String>,
    blocks: BTreeMap<String, Vec<String>>,
    task: Task,
    queued: Vec<String>,
    reacted: BTreeMap<String, Vec<String>>,
    at: usize,
}

impl StandIn {
    pub fn new(t: &Task) -> StandIn {
        let flow = parse(&t.standard, &t.names());
        let mut main = Vec::new();
        let mut blocks = BTreeMap::new();
        let line = |n: u32| {
            flow.line(n)
                .map(|l| kelve_core::flow::norm(&l.raw))
                .unwrap_or_default()
        };
        for n in &flow.tree {
            match n {
                Node::Step(s) => main.push(line(s.line)),
                Node::Block(b) if b.keyword == Keyword::When => {
                    if let Some(e) = t.happening_for(&b.condition) {
                        let body: Vec<String> = b
                            .body
                            .iter()
                            .filter_map(|x| match x {
                                Node::Step(s) => Some(line(s.line)),
                                Node::Block(_) => None,
                            })
                            .collect();
                        blocks.insert(e.id.clone(), body);
                    }
                }
                Node::Block(_) => {}
            }
        }
        StandIn {
            main,
            blocks,
            task: t.clone(),
            queued: Vec::new(),
            reacted: BTreeMap::new(),
            at: 0,
        }
    }

    fn call_of(&self, line: &str) -> Call {
        let (l, _) = kelve_core::flow::read(line, Some(1), &self.task.names());
        Call {
            verb: l.verb.unwrap_or(Verb::Think),
            on: l.file.clone().or(l.who.clone()),
            words: if l.file.is_some() || l.who.is_some() {
                l.words.clone()
            } else {
                l.rest.clone()
            },
        }
    }
}

impl Player for StandIn {
    fn next(&mut self, seen: &Seen) -> Option<Call> {
        // What came back last: did something happen?
        if let Some((_, back)) = seen.calls.last() {
            for e in &self.task.happens {
                let said = back.iter().any(|b| {
                    e.says.iter().any(|s| {
                        let text = match s {
                            kelve_core::task::Text::Plain(x) => x,
                            kelve_core::task::Text::If { text, .. } => text,
                        };
                        let start: String = text.chars().take(24).collect();
                        b.contains(start.split('{').next().unwrap_or_default())
                    })
                });
                if said && !self.reacted.contains_key(&e.id) {
                    let body = self
                        .blocks
                        .get(&e.id)
                        .cloned()
                        .unwrap_or_else(|| self.task.offer(e).1);
                    self.reacted.insert(e.id.clone(), body.clone());
                    self.queued.extend(body);
                }
            }
        }
        if !self.queued.is_empty() {
            let l = self.queued.remove(0);
            return Some(self.call_of(&l));
        }
        let l = self.main.get(self.at)?.clone();
        self.at += 1;
        Some(self.call_of(&l))
    }

    fn because(&mut self, _seen: &Seen, happened: &str, after: &[String]) -> Vec<usize> {
        let Some(body) = self
            .task
            .happens
            .iter()
            .find(|e| e.title == happened)
            .and_then(|e| self.reacted.get(&e.id))
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut from = 0;
        for b in body {
            if let Some(i) = after[from..].iter().position(|a| a == b) {
                out.push(from + i);
                from += i + 1;
            }
        }
        out
    }
}

/// One play: its calls, what happened, and how it ended.
#[derive(Debug, Serialize)]
pub struct Play {
    pub calls: Vec<(String, Vec<String>)>,
    /// Each happening met, the call it came on, and the calls it led to.
    pub happened: Vec<(String, usize, Vec<String>)>,
    pub main: Vec<String>,
    pub ending: Option<String>,
}

fn text_of(main: &[String], met: &[(String, String)]) -> String {
    let mut s = main.join("\n");
    for (_, when) in met {
        s.push_str(&format!("\n\nwhen {when}:\n    # left to the player"));
    }
    s
}

/// Plays a task once.
pub fn play_once(t: &Task, p: &mut dyn Player, whatif: Option<String>, most: usize) -> Play {
    let mut seen = Seen {
        who: t.who.clone(),
        ask: t.ask.clone(),
        people: t
            .people
            .iter()
            .map(|x| (x.name.clone(), x.about.clone()))
            .collect(),
        files: t.files.iter().map(|f| f.name.clone()).collect(),
        tools: tools(t),
        calls: Vec::new(),
    };
    let mut lines: Vec<String> = Vec::new();
    let mut met: Vec<(String, String)> = Vec::new();
    let mut at: Vec<(String, usize)> = Vec::new();
    let mut ending = None;
    for _ in 0..most {
        let Some(call) = p.next(&seen) else { break };
        lines.push(call.line());
        let n = lines.len() as u32;
        let course = Course {
            whatif: whatif.clone(),
            stop: true,
            left: Vec::new(),
        };
        let r = world::run(t, &text_of(&lines, &met), &course);
        let mut back: Vec<String> = r
            .events
            .iter()
            .filter(|e| e.line == Some(n))
            .filter_map(|e| match &e.what {
                What::Step { out, .. } => Some(out.clone()),
                _ => None,
            })
            .flatten()
            .collect();
        if let Some(stop) = &r.stop
            && stop.line == Some(n)
            && let Some(e) = t.happens.iter().find(|e| e.id == stop.happening)
        {
            let says = r
                .events
                .iter()
                .rev()
                .find_map(|ev| match &ev.what {
                    What::Happening { id, says, .. } if *id == e.id => Some(says.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            back.push(says);
            met.push((e.title.clone(), e.when.clone()));
            at.push((e.title.clone(), lines.len()));
        }
        seen.calls.push((call.line(), back));
        if call.verb == Verb::Say && r.done {
            ending = r.ending.map(|e| e.line);
            break;
        }
    }
    let mut happened = Vec::new();
    let mut theirs: Vec<usize> = Vec::new();
    for (title, k) in &at {
        let after: Vec<String> = lines[*k..].to_vec();
        let picked = p.because(&seen, title, &after);
        let body: Vec<String> = picked
            .iter()
            .filter_map(|i| after.get(*i).cloned())
            .collect();
        theirs.extend(picked.iter().map(|i| k + i));
        happened.push((title.clone(), *k - 1, body));
    }
    let main = lines
        .iter()
        .enumerate()
        .filter(|(i, _)| !theirs.contains(i))
        .map(|(_, l)| l.clone())
        .collect();
    Play {
        calls: seen.calls,
        happened,
        main,
        ending,
    }
}

/// The commonest of some things, and how many had it.
fn commonest<T: Ord + Clone>(all: &[T]) -> Option<(T, usize)> {
    let mut counts: BTreeMap<T, usize> = BTreeMap::new();
    for x in all {
        *counts.entry(x.clone()).or_default() += 1;
    }
    counts.into_iter().max_by_key(|(_, n)| *n)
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
    if t.mode == Mode::Keys || t.standard.trim().is_empty() {
        misuse(json, &format!("{} has no world to play in.", t.id));
        return ExitCode::from(2);
    }
    if a.model != "stand-in" {
        misuse(
            json,
            "Only the stand-in model is wired up. Playing with a real model spends usage, so it waits for Nathan's yes and for core::model's providers; use --model stand-in.",
        );
        return ExitCode::from(2);
    }
    let plays: Vec<Play> = (0..a.times.max(1))
        .map(|_| {
            let mut p = StandIn::new(t);
            play_once(t, &mut p, a.whatif.clone(), a.most)
        })
        .collect();
    let n = plays.len();
    let mains: Vec<Vec<String>> = plays.iter().map(|p| p.main.clone()).collect();
    let (main, main_n) = commonest(&mains).unwrap_or_default();
    let mut splits = Vec::new();
    let mut blocks = Vec::new();
    for e in &t.happens {
        let bodies: Vec<Vec<String>> = plays
            .iter()
            .filter_map(|p| {
                p.happened
                    .iter()
                    .find(|(title, _, _)| *title == e.title)
                    .map(|(_, _, b)| b.clone())
            })
            .collect();
        if let Some((body, k)) = commonest(&bodies) {
            splits.push(serde_json::json!({
                "happening": e.id, "met": bodies.len(), "of": n,
                "chosen": body, "plays": k,
            }));
            blocks.push(format!(
                "when {}:\n{}",
                e.when,
                body.iter()
                    .map(|l| format!("    {l}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            ));
        }
    }
    let (last, steps) = match main.split_last() {
        Some((l, rest)) if l.starts_with("say") => (Some(l.clone()), rest.to_vec()),
        _ => (None, main.clone()),
    };
    let mut proposal = steps.join("\n");
    for b in &blocks {
        proposal.push_str("\n\n");
        proposal.push_str(b);
    }
    if let Some(l) = last {
        proposal.push_str("\n\n");
        proposal.push_str(&l);
    }
    let strip = |s: &str| -> Vec<String> {
        s.lines()
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
            .map(str::to_string)
            .collect()
    };
    let now = strip(&t.standard);
    let then = strip(&proposal);
    let mut diff: Vec<String> = now
        .iter()
        .filter(|l| !then.contains(l))
        .map(|l| format!("- {l}"))
        .collect();
    diff.extend(
        then.iter()
            .filter(|l| !now.contains(l))
            .map(|l| format!("+ {l}")),
    );
    let value = serde_json::json!({
        "task": t.id,
        "as": a.as_,
        "model": a.model,
        "plays": plays,
        "main": { "steps": main, "plays": main_n, "of": n },
        "splits": splits,
        "proposal": proposal.split('\n').collect::<Vec<_>>(),
        "diff": diff,
        "writes": [],
    });
    emit(json, &value, || {
        let mut out = vec![format!(
            "{}: {n} plays by the stand-in. The main line in {main_n} of {n}.",
            t.id
        )];
        for s in &splits {
            out.push(format!(
                "{}: met in {} of {n}; the commonest reaction in {}.",
                s["happening"].as_str().unwrap_or_default(),
                s["met"],
                s["plays"]
            ));
        }
        out.push(format!("Proposed Standard's flow:\n\n{proposal}"));
        out.push(if diff.is_empty() {
            "The same as standard.flow.".to_string()
        } else {
            format!("Against standard.flow:\n{}", diff.join("\n"))
        });
        out.join("\n\n")
    });
    ExitCode::SUCCESS
}
