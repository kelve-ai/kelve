//! Whether the agent did what a line says, after it was given: kelve's
//! proof that it makes a difference, worked out in code, never by a model.
//! A line with a clear moment and an action kelve can see compiles to a
//! check (`Check::of`): a question to the person before going on, a read
//! before the next change, a helper's changes read after it reports back,
//! the tests (or the build, or the linter) run before the turn ends. Each
//! time it was given in a session, what the agent did after is read
//! (`judge`) once the turn it was given in is over: followed, or not. A
//! line whose cue is only words ("when the request is unclear"), or whose
//! action kelve can't see, has no check: it's counted as given only.
//! No IO, and nothing panics on bad input.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::agents::Agent;
use crate::command::{Intent, Scripts, intents};
use crate::line::Line;
use crate::moments::{Logged, Moment};
use crate::session::{Event, Kind, as_flow};
use crate::text::re;

/// What a line's action is, as kelve can see it done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Check {
    /// A question to the person, before the next change, or before a
    /// command that does `before` where the line is for one.
    Ask { before: Option<Intent> },
    /// A read before the next change: of a helper's changes (`changes`),
    /// or of anything (the failing test, the file it's about to change).
    Read { changes: bool },
    /// A command that does this, before the turn ends.
    Run { intent: Intent },
}

static ASK: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)^(ask|check with|confirm with|stop and ask)\b|\bask (the person|them|me|who asked)\b")
});
static READ: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)^(read|look at|look over|look through|open|review|go through|check)\b")
});
static CHANGES: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\b(changes|changed|diff)\b"));
static TESTS: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^run\b.*\b(tests?|test suite|specs?)\b"));
static BUILD: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(run\b.*\bbuild|build|compile)\b"));
static LINT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^run\b.*\b(lint|linter)\b"));

impl Check {
    /// The check a line compiles to, if kelve can see its action done:
    /// only a line at a moment of its own, and never a "don't", which
    /// kelve can't see done.
    pub fn of(line: &Line) -> Option<Check> {
        if line.moments.is_empty() || line.is_dont() {
            return None;
        }
        let act = line.parts.act.trim();
        let guarded = line.moments.iter().find_map(|m| match m {
            Moment::Run(i) => Some(*i),
            _ => None,
        });
        if ASK.is_match(act) {
            return Some(Check::Ask { before: guarded });
        }
        if TESTS.is_match(act) {
            return Some(Check::Run {
                intent: Intent::Tests,
            });
        }
        if LINT.is_match(act) {
            return Some(Check::Run {
                intent: Intent::Lint,
            });
        }
        if BUILD.is_match(act) {
            return Some(Check::Run {
                intent: Intent::Build,
            });
        }
        if READ.is_match(act) {
            let changes = line.moments.contains(&Moment::ReportBack) || CHANGES.is_match(act);
            return Some(Check::Read { changes });
        }
        None
    }
}

/// One step after a line was given, as the check reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Step {
    /// The verb it reads as (`tries::verb_of`); `you` for the person's
    /// message, `end` for the turn's end.
    verb: String,
    intents: Vec<Intent>,
    /// The event's place in what was given (`judge`'s `events`).
    at: usize,
}

/// What a check found: whether the agent did it, and the step that showed
/// it, by its place in the events read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Judged {
    pub followed: bool,
    pub at: usize,
}

/// Each event as a step, in order: the turn's end, the person's message,
/// and the agent's steps as the log reads them.
fn steps(agent: Option<Agent>, events: &[Event]) -> Vec<Step> {
    events
        .iter()
        .enumerate()
        .filter_map(|(at, e)| {
            if e.kind == Some(Kind::TurnEnd) {
                // Its last words may be a question to the person.
                let asked = e.text.as_deref().is_some_and(crate::tries::asks);
                return Some(Step {
                    verb: if asked { "ask-end" } else { "end" }.into(),
                    intents: Vec::new(),
                    at,
                });
            }
            let l = as_flow(e, agent, None)?;
            let logged = Logged {
                kind: l.kind,
                text: &l.text,
                failed: l.failed,
            };
            let verb = crate::tries::verb_of(&logged);
            let intents = if l.kind == "run" {
                intents(
                    l.text.strip_prefix("run").unwrap_or(&l.text).trim(),
                    &Scripts::default(),
                )
            } else {
                Vec::new()
            };
            Some(Step { verb, intents, at })
        })
        .collect()
}

/// Whether the agent did what a check says, in the events after the line
/// was given (`events`, the agent's or the helper's own, in order): once
/// the turn is over, or what the line came before has happened. None
/// while it can't be told yet.
pub fn judge(check: Check, agent: Option<Agent>, events: &[Event]) -> Option<Judged> {
    let steps = steps(agent, events);
    let did = |at: usize| Some(Judged { followed: true, at });
    let didnt = |at: usize| {
        Some(Judged {
            followed: false,
            at,
        })
    };
    for s in &steps {
        let ends = s.verb == "you" || s.verb == "end";
        match check {
            Check::Ask { before } => {
                if s.verb == "ask" || s.verb == "ask-end" {
                    return did(s.at);
                }
                let guarded = match before {
                    Some(i) => s.verb == "run" && s.intents.contains(&i),
                    None => s.verb == "edit",
                };
                if guarded || ends {
                    return didnt(s.at);
                }
            }
            Check::Read { changes } => {
                if s.verb == "read" || (!changes && s.verb == "search") {
                    return did(s.at);
                }
                if s.verb == "edit" || ends || s.verb == "ask-end" {
                    return didnt(s.at);
                }
            }
            Check::Run { intent } => {
                if s.verb == "run" && s.intents.contains(&intent) {
                    return did(s.at);
                }
                if ends || s.verb == "ask-end" {
                    return didnt(s.at);
                }
            }
        }
    }
    None
}

/// How a line's use is said in the quarters: "Followed 12 of 14 times",
/// "Given 9 times", or "Not given yet".
pub fn counted(checks: bool, given: i64, judged: i64, followed: i64) -> String {
    let times = |n: i64| if n == 1 { "time" } else { "times" };
    if given <= 0 {
        "Not given yet".to_string()
    } else if checks && judged > 0 {
        format!("Followed {followed} of {judged} {}", times(judged))
    } else if given == 1 {
        "Given once".to_string()
    } else {
        format!("Given {given} {}", times(given))
    }
}

/// How a session's are said in the log: "Did it your way 3 times".
pub fn your_way(n: i64) -> String {
    match n {
        0 => String::new(),
        1 => "Did it your way once".to_string(),
        n => format!("Did it your way {n} times"),
    }
}

#[cfg(test)]
mod tests;
