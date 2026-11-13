//! `kelve-author words`: people's own wording, checked like unit tests.
//!
//! Each rule may carry `examples`, steps as people would write them, and
//! `not`, near misses. Each is run as a flow of its own in the task's real
//! world (`core::world::run`), starting from flags that make the rule's own
//! `if` hold, with nothing happening; the marked copy of the task says which
//! rule the step reached. An example must reach its rule; a near miss must
//! not. A rule whose examples are taken by an earlier rule is shadowed.

use crate::check;
use crate::disk::Disk;
use crate::flags::{Eval, rule_name};
use crate::report::{Finding, Findings, Severity, emit, misuse, text_of};
use crate::sandbox;
use kelve_core::flow::Verb;
use kelve_core::task::{Mode, Problem, Rule, Task, rule_lists};
use kelve_core::world::{self, Course, What};
use serde::Serialize;
use std::process::ExitCode;

#[derive(clap::Args, Debug)]
pub struct Args {
    /// Tasks to check, by id; every task with a world when none.
    pub tasks: Vec<String>,
    /// List every example and what it reached, not only those that miss.
    #[arg(long)]
    pub detail: bool,
}

/// The verb a list of rules is for.
pub fn verb_of(list: &str) -> Option<Verb> {
    Some(match list {
        "searches" => Verb::Search,
        "asks" => Verb::Ask,
        "hands" => Verb::Hand,
        "says" => Verb::Say,
        "thinks" => Verb::Think,
        "edits" => Verb::Edit,
        "runs" => Verb::Run,
        _ => return None,
    })
}

/// What one example did.
#[derive(Clone, Debug, Serialize)]
pub struct Tried {
    pub text: String,
    /// The rules it reached, by name.
    pub reached: Vec<String>,
    /// What came back.
    pub out: Vec<String>,
    pub verb: Option<Verb>,
    pub ok: bool,
}

/// One rule's examples and near misses, tried.
#[derive(Debug, Serialize)]
pub struct RuleWords {
    pub rule: String,
    pub at: String,
    pub examples: Vec<Tried>,
    pub not: Vec<Tried>,
}

/// A task's words, tried.
#[derive(Debug, Serialize)]
pub struct TaskWords {
    pub task: String,
    pub examples: usize,
    pub understood: usize,
    pub near_misses: usize,
    pub rules: Vec<RuleWords>,
}

/// A copy of the task for trying words: every rule marked, nothing
/// happening, no what-ifs.
pub fn quiet(t: &Task) -> Task {
    let mut q = sandbox::marked(t);
    q.happens.clear();
    q.whatifs.clear();
    q
}

/// Every rule's marker and name, in the task's order.
pub fn mark_names(t: &Task) -> Vec<(String, String)> {
    sandbox::rules(t)
        .into_iter()
        .map(|r| (r.mark, r.name))
        .collect()
}

/// Runs one step in the quiet copy, from these flags, and says which rules
/// it reached.
pub fn try_step(q: &mut Task, names: &[(String, String)], starts: &str, step: &str) -> Tried {
    q.starts = starts.to_string();
    let run = world::run(q, step, &Course::default());
    let reached: Vec<String> = names
        .iter()
        .filter(|(mark, _)| run.flags.contains(mark))
        .map(|(_, n)| n.clone())
        .collect();
    let first = run.events.iter().find_map(|e| match &e.what {
        What::Step { verb, out, .. } if e.line == Some(1) => Some((*verb, out.clone())),
        _ => None,
    });
    Tried {
        text: step.to_string(),
        reached,
        out: first.as_ref().map(|(_, o)| o.clone()).unwrap_or_default(),
        verb: first.map(|(v, _)| v),
        ok: false,
    }
}

/// A task's words, tried, and what's wrong with them.
pub fn task_words(t: &Task) -> (TaskWords, Vec<Problem>) {
    let file = t.path("task.json");
    let mut q = quiet(t);
    let names = mark_names(t);
    let order: Vec<String> = names.iter().map(|(_, n)| n.clone()).collect();
    let eval = Eval::new(t);
    let mut problems = Vec::new();
    let mut rules = Vec::new();
    let (mut examples, mut understood, mut near) = (0, 0, 0);
    let mut push = |code: &'static str, at: String, says: String, fix: String| {
        problems.push(Problem {
            code,
            file: file.clone(),
            at,
            says,
            fix,
        });
    };
    for (list, list_rules) in rule_lists(t) {
        for (i, r) in list_rules.iter().enumerate() {
            if r.examples.is_empty() && r.not.is_empty() {
                continue;
            }
            let name = rule_name(list, i, r);
            let at = format!("/{list}/{i}");
            let Some(state) = eval.satisfy(&r.cond) else {
                push(
                    "example-state-impossible",
                    format!("{at}/if"),
                    format!(
                        "{name}'s if (\"{}\") can't be made to hold, so its examples can't be tried.",
                        r.cond
                    ),
                    "Make its if possible: a flag and its ! can't both be needed.".to_string(),
                );
                continue;
            };
            let starts = state.into_iter().collect::<Vec<_>>().join(" ");
            let mut tried = RuleWords {
                rule: name.clone(),
                at: at.clone(),
                examples: Vec::new(),
                not: Vec::new(),
            };
            for (j, ex) in r.examples.iter().enumerate() {
                examples += 1;
                let mut x = try_step(&mut q, &names, &starts, ex);
                x.ok = x.reached.contains(&name);
                if x.ok {
                    understood += 1;
                } else {
                    let (code, says, fix) = why_missed(&order, list, r, &name, &x);
                    push(code, format!("{at}/examples/{j}"), says, fix);
                }
                tried.examples.push(x);
            }
            for (j, ex) in r.not.iter().enumerate() {
                near += 1;
                let mut x = try_step(&mut q, &names, &starts, ex);
                x.ok = !x.reached.contains(&name);
                if !x.ok {
                    push(
                        "near-miss-reached",
                        format!("{at}/not/{j}"),
                        format!("\"{ex}\" reaches {name}, and is meant not to."),
                        format!(
                            "Narrow {name}'s match so it leaves this out, or take it out of not."
                        ),
                    );
                }
                tried.not.push(x);
            }
            rules.push(tried);
        }
    }
    (
        TaskWords {
            task: t.id.clone(),
            examples,
            understood,
            near_misses: near,
            rules,
        },
        problems,
    )
}

/// Why an example didn't reach its rule, and what to do.
fn why_missed(
    order: &[String],
    list: &str,
    r: &Rule,
    name: &str,
    x: &Tried,
) -> (&'static str, String, String) {
    let ex = &x.text;
    if let (Some(w), Some(v)) = (verb_of(list), x.verb)
        && w != v
    {
        return (
            "example-wrong-verb",
            format!(
                "\"{ex}\" is read as {} {}, not {} {}.",
                article(v.name()),
                v.name(),
                article(w.name()),
                w.name()
            ),
            format!(
                "Start it with {}, or a word that plainly means it; or move it to the {} rules.",
                w.name(),
                verb_of_name(v)
            ),
        );
    }
    let came = x
        .out
        .first()
        .map(|o| format!(" It got: {o}"))
        .unwrap_or_default();
    if let Some(other) = x.reached.first() {
        let pos = |n: &str| order.iter().position(|o| o == n);
        let earlier = matches!((pos(other), pos(name)), (Some(a), Some(b)) if a < b);
        let first_wins = matches!(list, "asks" | "hands" | "runs" | "searches" | "thinks");
        if first_wins && earlier {
            return (
                "example-shadowed",
                format!("\"{ex}\" is taken by {other}, which comes first.{came}"),
                format!(
                    "Narrow {other}'s match (or its if) so this falls through to {name}, or move {name} above it."
                ),
            );
        }
        return (
            "example-missed",
            format!(
                "\"{ex}\" reaches {}, not {name}.{came}",
                x.reached.join(" and ")
            ),
            format!("Widen {name}'s match to take it, or move the example to the rule it reaches."),
        );
    }
    let fix = match &r.pattern {
        Some(p) => format!(
            "Widen {name}'s match (now \"{p}\") so it takes this wording, or move the example to not."
        ),
        None => format!(
            "{name} has no words of its own: name the person or file it's for in the example."
        ),
    };
    (
        "example-missed",
        format!("\"{ex}\" reaches no rule.{came}"),
        fix,
    )
}

fn verb_of_name(v: Verb) -> &'static str {
    match v {
        Verb::Search => "searches",
        Verb::Ask => "asks",
        Verb::Hand => "hands",
        Verb::Say => "says",
        Verb::Think => "thinks",
        Verb::Edit => "edits",
        Verb::Run => "runs",
        Verb::Read => "file's (read)",
        Verb::Plan => "plan",
    }
}

fn article(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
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
    for id in &a.tasks {
        if content.task(id).is_none() {
            let made: Vec<&str> = content.tasks.iter().map(|t| t.id.as_str()).collect();
            misuse(
                json,
                &format!(
                    "There's no task called {id}. Made ones: {}.",
                    made.join(", ")
                ),
            );
            return ExitCode::from(2);
        }
    }
    let mut findings = Vec::new();
    let mut tasks = Vec::new();
    for t in &content.tasks {
        if t.mode == Mode::Keys || (!a.tasks.is_empty() && !a.tasks.contains(&t.id)) {
            continue;
        }
        let (mut w, problems) = task_words(t);
        findings.extend(
            problems
                .into_iter()
                .map(|p| Finding::of(disk, Severity::Error, p)),
        );
        for (list, rules) in rule_lists(t) {
            for (i, r) in rules.iter().enumerate() {
                if r.pattern.is_some() && r.examples.is_empty() {
                    findings.push(Finding::of(
                        disk,
                        Severity::Warning,
                        Problem {
                            code: "rule-no-examples",
                            file: t.path("task.json"),
                            at: format!("/{list}/{i}"),
                            says: format!(
                                "{} has words to match and no examples.",
                                rule_name(list, i, r)
                            ),
                            fix: "Add \"examples\": two to five steps as people would write them."
                                .to_string(),
                        },
                    ));
                }
            }
        }
        if !a.detail {
            for r in &mut w.rules {
                r.examples.retain(|x| !x.ok);
                r.not.retain(|x| !x.ok);
            }
            w.rules
                .retain(|r| !r.examples.is_empty() || !r.not.is_empty());
        }
        tasks.push(w);
    }
    let f = Findings::split(findings);
    let ok = f.errors.is_empty();
    let total: usize = tasks.iter().map(|t| t.examples).sum();
    let understood: usize = tasks.iter().map(|t| t.understood).sum();
    emit(
        json,
        &serde_json::json!({
            "ok": ok,
            "examples": total,
            "understood": understood,
            "tasks": tasks,
            "errors": f.errors,
            "warnings": f.warnings,
        }),
        || {
            let mut out: Vec<String> = tasks
                .iter()
                .map(|t| {
                    format!(
                        "{}: {} of {} examples understood, {} near misses",
                        t.task, t.understood, t.examples, t.near_misses
                    )
                })
                .collect();
            out.extend(f.errors.iter().chain(&f.warnings).map(text_of));
            out.push(format!("{understood} of {total} examples understood"));
            out.join("\n\n")
        },
    );
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
