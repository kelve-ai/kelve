//! `kelve-author run`: a flow run in a task's world, as `core::world::run`
//! gives it, with the flags after each step: as JSON, or as the sandbox's
//! output pane shows it.

use crate::check;
use crate::disk::Disk;
use crate::report::{emit, misuse};
use kelve_core::flow::{Node, parse};
use kelve_core::task::{Mode, Task};
use kelve_core::world::{self, By, Course, How, Run, What};
use serde::Serialize;
use std::collections::BTreeSet;
use std::io::Read;
use std::process::ExitCode;

#[derive(clap::Args, Debug)]
pub struct Args {
    /// The task to run it in.
    pub task: String,
    /// A file with the flow, or - to read it from stdin. Standard's flow
    /// when not given.
    pub flow: Option<String>,
    /// One of the task's what-ifs, rather than the main course.
    #[arg(long)]
    pub whatif: Option<String>,
    /// Stop where something happens that the flow has nothing for, as the
    /// sandbox does, rather than doing what Standard's agent does.
    #[arg(long)]
    pub stop: bool,
    /// Happenings left to Standard's way, with --stop: id,id.
    #[arg(long, value_delimiter = ',')]
    pub left: Vec<String>,
}

/// The flags after a top-level step of a flow.
#[derive(Debug, Serialize)]
pub struct After {
    pub line: u32,
    pub step: String,
    pub flags: Vec<String>,
    /// Set by this step (and what it led to), and taken.
    pub set: Vec<String>,
    pub taken: Vec<String>,
}

/// The flags after each top-level step: the flow run with the steps after
/// it left out.
pub fn flags_after(t: &Task, text: &str, course: &Course) -> Vec<After> {
    let flow = parse(text, &t.names());
    let steps: Vec<u32> = flow
        .tree
        .iter()
        .filter_map(|n| match n {
            Node::Step(s) => Some(s.line),
            Node::Block(_) => None,
        })
        .collect();
    let lines: Vec<&str> = text.split('\n').collect();
    let mut before: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    for &n in &steps {
        let cut: Vec<&str> = lines
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let ln = i as u32 + 1;
                if ln > n && steps.contains(&ln) { "" } else { l }
            })
            .collect();
        let r = world::run(t, &cut.join("\n"), course);
        let now: BTreeSet<String> = r.flags.into_iter().collect();
        out.push(After {
            line: n,
            step: lines
                .get(n as usize - 1)
                .map_or(String::new(), |l| l.trim().to_string()),
            set: now.difference(&before).cloned().collect(),
            taken: before.difference(&now).cloned().collect(),
            flags: now.iter().cloned().collect(),
        });
        before = now;
    }
    out
}

/// A run as the sandbox's output pane shows it.
pub fn pane(t: &Task, r: &Run) -> String {
    let mut out = Vec::new();
    for e in &r.events {
        let pad = "    ".repeat(e.depth as usize);
        let line = e.line.map_or("   ".to_string(), |n| format!("{n:>3}"));
        match &e.what {
            What::Step {
                by,
                text,
                out: said,
                missed,
                rule,
                ..
            } => {
                let whose = if *by == By::Standard {
                    "  (Standard's way)"
                } else {
                    ""
                };
                let note = match (missed, rule) {
                    (true, _) => "  [named nothing]".to_string(),
                    (false, Some(r)) => format!("  [{r}]"),
                    _ => String::new(),
                };
                out.push(format!("{line}  {pad}{text}{whose}{note}"));
                for s in said {
                    out.push(format!("     {pad}  → {s}"));
                }
            }
            What::Happening {
                title, says, how, ..
            } => {
                let how = match how {
                    How::Flow => "your block runs",
                    How::Stop => "the flow has nothing for it: the run stops here",
                    How::Standard => "left to Standard's way",
                };
                out.push(format!("{line}  {pad}* {title}: {says} ({how})"));
            }
            What::Hook { text, holds, .. } => {
                let h = match holds {
                    Some(true) => " (holds)",
                    Some(false) => " (doesn't hold)",
                    None => "",
                };
                out.push(format!("{line}  {pad}{text}{h}"));
            }
            What::Reply { who, text } => out.push(format!("\n     {who}: “{text}”")),
        }
    }
    if let Some(s) = &r.stop {
        out.push(format!(
            "\n     Stopped. Offered, after line {}:\n       {}\n{}",
            s.after,
            s.head,
            s.body
                .iter()
                .map(|b| format!("           {b}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    } else if !r.done {
        out.push(format!(
            "\n     The flow didn't finish: it needs a last say, to {}.",
            t.who
        ));
    }
    if let Some(e) = &r.ending {
        out.push(format!("     (ending {})", e.index));
    }
    out.join("\n")
}

/// A flow from a file, from stdin (`-`), or Standard's.
pub fn read_flow(t: &Task, given: Option<&str>) -> Result<String, String> {
    match given {
        None => Ok(t.standard.clone()),
        Some("-") => {
            let mut s = String::new();
            std::io::stdin()
                .read_to_string(&mut s)
                .map_err(|e| format!("Couldn't read the flow from stdin: {e}."))?;
            Ok(s)
        }
        Some(path) => std::fs::read_to_string(path)
            .map_err(|e| format!("Couldn't read {path}: {e}. Give a flow file, or - for stdin.")),
    }
}

pub fn run(disk: &Disk, json: bool, a: Args) -> ExitCode {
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
            &format!("{} is a file of prompts: nothing in it runs.", t.id),
        );
        return ExitCode::from(2);
    }
    if let Some(w) = &a.whatif
        && !t.whatifs.iter().any(|x| &x.id == w)
    {
        let ids: Vec<&str> = t.whatifs.iter().map(|x| x.id.as_str()).collect();
        misuse(
            json,
            &format!(
                "{} has no what-if {w}. Its what-ifs: {}.",
                t.id,
                if ids.is_empty() {
                    "none".to_string()
                } else {
                    ids.join(", ")
                }
            ),
        );
        return ExitCode::from(2);
    }
    let text = match read_flow(t, a.flow.as_deref()) {
        Ok(s) => s,
        Err(e) => {
            misuse(json, &e);
            return ExitCode::from(2);
        }
    };
    let course = Course {
        whatif: a.whatif.clone(),
        stop: a.stop,
        left: a.left.clone(),
    };
    let r = world::run(t, &text, &course);
    let after = flags_after(t, &text, &course);
    let whatifs = a.whatif.is_none().then(|| world::whatifs(t, &text));
    let value = serde_json::json!({
        "task": t.id,
        "course": course,
        "flow": text.split('\n').collect::<Vec<_>>(),
        "run": r,
        "after": after,
        "whatifs": whatifs,
    });
    emit(json, &value, || {
        let mut s = pane(t, &r);
        if let Some(w) = &whatifs
            && !w.is_empty()
        {
            s.push_str("\n\nWhat else could happen:");
            for x in w {
                let how = match x.how {
                    Some(How::Flow) => format!("your block, line {}", x.line.unwrap_or(0)),
                    Some(How::Standard) => "left to Standard's way".to_string(),
                    _ => "not met".to_string(),
                };
                s.push_str(&format!("\n  {} ({}): {how}", x.title, x.id));
            }
        }
        s
    });
    ExitCode::SUCCESS
}
