//! `kelve-author check`: everything that isn't sound or isn't in the house
//! style, each with a code, where it is and how to fix it. The hard checks
//! are kelve's own (`core::task::issues`), so `cargo test` fails on the same
//! content; this adds a static pass over flags, Standard's flow read
//! closely, and the house style.

use crate::disk::Disk;
use crate::flags::{Eval, WORLD, nearest, uses};
use crate::lint::{self, Lint};
use crate::report::{Finding, Severity};
use kelve_core::flow::{Keyword, Node, Verb, norm, parse};
use kelve_core::task::{Content, Episode, Mode, Problem, Task, rule_lists};
use kelve_core::world::{self, Course, What};
use std::collections::BTreeSet;

/// Every finding about the content, or about the tasks and episodes named.
pub fn check(disk: &Disk, ids: &[String]) -> Vec<Finding> {
    let content = match disk.content() {
        Ok(c) => c,
        Err(e) => {
            let line = e
                .why
                .split(" at line ")
                .nth(1)
                .and_then(|r| r.split_whitespace().next())
                .and_then(|n| n.parse().ok());
            return vec![Finding {
                severity: Severity::Error,
                code: "unreadable",
                file: disk.shown(&e.path),
                at: String::new(),
                line,
                says: format!("It can't be read: {}.", e.why.trim_end_matches('.')),
                fix: "Make it valid JSON with only the fields docs/tasks.md lists; the message says where.".to_string(),
            }];
        }
    };
    let mut all: Vec<Finding> = content
        .issues()
        .into_iter()
        .map(|p| Finding::of(disk, Severity::Error, p))
        .collect();
    for t in &content.tasks {
        all.extend(task(disk, t));
    }
    for e in &content.episodes {
        all.extend(episode(disk, e));
    }
    if ids.is_empty() {
        return all;
    }
    all.into_iter()
        .filter(|f| {
            ids.iter()
                .any(|id| f.file.contains(&format!("/{id}/")) || f.says.contains(id.as_str()))
        })
        .collect()
}

fn lints(disk: &Disk, file: &str, list: Vec<Lint>) -> Vec<Finding> {
    list.into_iter()
        .map(|l| {
            Finding::of(
                disk,
                l.severity,
                Problem {
                    code: l.code,
                    file: file.to_string(),
                    at: l.at,
                    says: l.says,
                    fix: l.fix,
                },
            )
        })
        .collect()
}

fn found(
    disk: &Disk,
    severity: Severity,
    file: &str,
    code: &'static str,
    at: impl Into<String>,
    says: impl Into<String>,
    fix: impl Into<String>,
) -> Finding {
    Finding::of(
        disk,
        severity,
        Problem {
            code,
            file: file.to_string(),
            at: at.into(),
            says: says.into(),
            fix: fix.into(),
        },
    )
}

/// What kelve-author adds for one task.
pub fn task(disk: &Disk, t: &Task) -> Vec<Finding> {
    let json = t.path("task.json");
    let mut out = lints(
        disk,
        &json,
        lint::texts_lint(&lint::task_texts(t), &lint::task_names(t), false),
    );
    out.extend(lints(disk, &json, lint::task_lint(t)));
    if t.mode == Mode::Keys {
        return out;
    }
    out.extend(flag_pass(disk, t));
    out.extend(examples_present(disk, t));
    if !t.standard.trim().is_empty() {
        out.extend(standard(disk, t));
    }
    out
}

/// Flags read and never set (a typo, or a branch that can't happen), and
/// set and never read (half an idea).
fn flag_pass(disk: &Disk, t: &Task) -> Vec<Finding> {
    let json = t.path("task.json");
    let u = uses(t);
    let mut out = Vec::new();
    let set: Vec<String> = u.sets.keys().cloned().collect();
    for (flag, places) in &u.reads {
        if u.is_set(flag) {
            continue;
        }
        let p = &places[0];
        let near = nearest(flag, &set)
            .map(|n| format!("Did you mean {n}? "))
            .unwrap_or_default();
        out.push(found(
            disk,
            Severity::Error,
            &json,
            "flag-never-set",
            p.at.clone(),
            format!("{} turns on {flag}, which nothing sets.", capital(&p.what)),
            format!(
                "{near}Set it in a rule's gives, a file's gives, a happening's gives, starts or a what-if's sets. Flags set in this task: {}.",
                set.join(", ")
            ),
        ));
    }
    let world: BTreeSet<&str> = WORLD.iter().map(|(f, _)| *f).collect();
    for (flag, places) in &u.sets {
        if u.reads.contains_key(flag)
            || flag.starts_with("k.")
            || flag.starts_with("r.")
            || world.contains(flag.as_str())
        {
            continue;
        }
        let p = &places[0];
        out.push(found(
            disk,
            Severity::Warning,
            &json,
            "flag-never-read",
            p.at.clone(),
            format!("{} sets {flag}, which nothing reads.", capital(&p.what)),
            "Read it in an ending, a rule's if or a text's if; or take it out. (Flags starting k., what the agent found out, may go unread.)",
        ));
    }
    out
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Rules with words and no examples of people's own.
fn examples_present(disk: &Disk, t: &Task) -> Vec<Finding> {
    let json = t.path("task.json");
    let mut out = Vec::new();
    for (list, rules) in rule_lists(t) {
        for (i, r) in rules.iter().enumerate() {
            if r.pattern.is_some() && r.examples.is_empty() {
                out.push(found(
                    disk,
                    Severity::Warning,
                    &json,
                    "rule-no-examples",
                    format!("/{list}/{i}"),
                    format!(
                        "{} has words to match and no examples of how people say them.",
                        crate::flags::rule_name(list, i, r)
                    ),
                    "Add \"examples\": two to five steps as people would write them, each of which must reach this rule. Then run kelve-author words.",
                ));
            }
        }
    }
    out
}

/// Standard's flow read closely: a block for each happening of the main
/// course, every step understood, offers in order, and an ending that
/// isn't a straw man's.
fn standard(disk: &Disk, t: &Task) -> Vec<Finding> {
    let json = t.path("task.json");
    let flowfile = t.path("standard.flow");
    let mut out = Vec::new();
    let names = t.names();
    let flow = parse(&t.standard, &names);
    let blocks: Vec<&str> = flow
        .tree
        .iter()
        .filter_map(|n| match n {
            Node::Block(b) if b.keyword == Keyword::When => {
                t.happening_for(&b.condition).map(|e| e.id.as_str())
            }
            _ => None,
        })
        .collect();
    for (i, e) in t.happens.iter().enumerate() {
        if e.whatif.is_none() && !blocks.contains(&e.id.as_str()) {
            out.push(found(
                disk,
                Severity::Error,
                &flowfile,
                "standard-no-block",
                "",
                format!(
                    "Standard's flow has no block for {}, which happens in the main course.",
                    e.id
                ),
                format!(
                    "Add \"when {}:\" with Standard's steps for it (happens/{i}/standard).",
                    e.when
                ),
            ));
        }
    }
    let main = world::run(t, &t.standard, &Course::default());
    for ev in &main.events {
        let What::Step {
            by,
            verb,
            text,
            out: said,
            rule,
            missed,
            ..
        } = &ev.what
        else {
            continue;
        };
        if *by != world::By::You {
            continue;
        }
        let why = if *missed {
            Some("names nothing the task has".to_string())
        } else if matches!(verb, Verb::Ask | Verb::Hand) && rule.is_none() {
            Some(format!(
                "falls to the plain answer: {}",
                said.first().map_or("", String::as_str)
            ))
        } else if *verb == Verb::Edit && said.iter().any(|s| s.contains("seems to want that")) {
            Some("matches no edit".to_string())
        } else {
            None
        };
        if let Some(why) = why {
            let f = found(
                disk,
                Severity::Warning,
                &flowfile,
                "standard-not-understood",
                "",
                format!("Standard's step \"{text}\" {why}."),
                "If Standard's own words aren't understood, nobody's are: widen the rule it means, or reword the step.",
            );
            out.push(match ev.line {
                Some(n) => f.at_line(n),
                None => f,
            });
        }
    }
    // Each offer's `if` holds where Standard's run reaches it.
    let eval = Eval::new(t);
    for (i, o) in t.offers.next.iter().enumerate() {
        if o.cond.is_empty() {
            continue;
        }
        let Some(line) = flow
            .lines
            .iter()
            .find(|l| norm(&l.raw) == norm(&o.step))
            .and_then(|l| l.number)
        else {
            continue;
        };
        let before = before_line(t, line);
        let flags: BTreeSet<String> = before.into_iter().collect();
        if !eval.holds(&flags, &o.cond) {
            out.push(found(
                disk,
                Severity::Warning,
                &json,
                "offer-out-of-order",
                format!("/offers/next/{i}/if"),
                format!(
                    "The offer \"{}\" needs \"{}\", which doesn't hold where Standard's flow reaches it.",
                    o.step, o.cond
                ),
                "Make its if hold just before that line of standard.flow, or the editor offers it out of order.",
            ));
        }
    }
    // Standard's ending, and doing nothing.
    let undone: Vec<usize> = t
        .endings
        .iter()
        .enumerate()
        .filter(|(_, e)| e.undone)
        .map(|(i, _)| i)
        .collect();
    if let Some(e) = &main.ending
        && undone.contains(&e.index)
    {
        out.push(found(
            disk,
            Severity::Warning,
            &json,
            "standard-undone",
            format!("/endings/{}", e.index),
            format!(
                "Standard's flow ends on \"{}\", which is marked as the job not done.",
                e.line
            ),
            "Standard is sensible, not foolish: give it the flow a standard agent would write, or check with kelve-author play --as standard.",
        ));
    }
    if undone.is_empty() {
        out.push(found(
            disk,
            Severity::Warning,
            &json,
            "no-undone-ending",
            "/endings",
            "No ending is marked as the job not done.",
            "Add \"undone\": true to the endings where the job plainly isn't done, so the check can tell doing nothing from doing the job.",
        ));
    } else {
        let idle = world::run(t, "say: Done.", &Course::default());
        if let Some(e) = idle.ending
            && !undone.contains(&e.index)
        {
            out.push(found(
                disk,
                Severity::Warning,
                &json,
                "doing-nothing-passes",
                format!("/endings/{}", e.index),
                format!("A flow of only \"say: Done.\" ends on \"{}\".", e.line),
                "Doing nothing must land on an ending marked undone: put one first that holds when nothing was done.",
            ));
        }
    }
    for (i, w) in t.whatifs.iter().enumerate() {
        let r = world::run(
            t,
            &t.standard,
            &Course {
                whatif: Some(w.id.clone()),
                ..Course::default()
            },
        );
        let own = t
            .happens
            .iter()
            .any(|e| e.whatif.as_deref() == Some(w.id.as_str()) && r.met.contains(&e.id));
        if !own {
            out.push(found(
                disk,
                Severity::Warning,
                &json,
                "whatif-unmet-by-standard",
                format!("/whatifs/{i}"),
                format!(
                    "Standard's flow never meets what happens in the what-if {}.",
                    w.id
                ),
                "Make its happening come on a step Standard's flow takes, or the what-if shows nothing for Standard.",
            ));
        }
    }
    out
}

/// The flags just before a line of Standard's flow, as someone writing it
/// a line at a time would have them: its steps above that line, without
/// its blocks, run as the sandbox runs them (stopping where the flow has
/// nothing for what happened).
pub fn before_line(t: &Task, line: u32) -> Vec<String> {
    let names = t.names();
    let flow = parse(&t.standard, &names);
    let mut cut: BTreeSet<u32> = BTreeSet::new();
    for n in &flow.tree {
        match n {
            Node::Step(s) if s.line >= line => {
                cut.insert(s.line);
            }
            Node::Block(b) => cut.extend(b.line..=n.last_line()),
            _ => {}
        }
    }
    let text: Vec<&str> = t
        .standard
        .split('\n')
        .enumerate()
        .map(|(i, l)| if cut.contains(&(i as u32 + 1)) { "" } else { l })
        .collect();
    world::run(t, &text.join("\n"), &Course::main()).flags
}

/// What kelve-author adds for one episode.
pub fn episode(disk: &Disk, e: &Episode) -> Vec<Finding> {
    let file = format!("episodes/{}/episode.json", e.id);
    lints(
        disk,
        &file,
        lint::texts_lint(&lint::episode_texts(e), &BTreeSet::new(), true),
    )
}

/// The content, read, or the reason it can't be.
pub fn content(disk: &Disk) -> Result<Content, String> {
    disk.content().map_err(|e| {
        format!(
            "{} can't be read: {}. Run kelve-author check to see where.",
            disk.shown(&e.path),
            e.why
        )
    })
}
