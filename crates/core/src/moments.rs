//! kelve's vocabulary of moments: the one closed list of moments in an
//! agent's work that a line can be given at, shared by the sandbox and the
//! hook. Each is recognised by the hook without a model, from the agent's
//! event, the command it's about to run (`command::intents`) and what the
//! session has done so far (`State`). A line compiles to the moments it's
//! for; one whose cue none of them can tell (an unclear request, "keep it
//! small") is matched on the words of what's said instead (`matching`).
//! Five moments carry words, which are matched too: the person's message,
//! a plan, a question, a helper's brief and the agent's words between
//! steps.
//!
//! Not to be confused with `agents::Moment`, the agent's own event as its
//! adapter reads it, nor `hook::Moment`, an event as the hook takes it:
//! those are what happened; these are what it means for the lines. No IO,
//! and nothing panics on bad input.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::agents::{self, Agent, Lands};
use crate::command::{self, Intent, Scripts};
use crate::flow::Verb;
use crate::session::{Ended, Event, Kind};

mod written;

pub use written::{Logged, Placed, in_flow, in_session, of_cue};

/// A moment a line can be given at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Moment {
    /// A session starts, or starts again after it compacted.
    SessionStart,
    /// The person sends a message. Its words are matched.
    Message,
    /// The agent is about to change its first file of the turn.
    BeforeFirstChange,
    /// The agent is about to run its first command of the session.
    BeforeFirstRun,
    /// The agent is about to run a command that does this.
    Run(Intent),
    /// A test run failed; `not_mine` when the agent changed no test file
    /// the failure is in (or none at all, when it names none) this
    /// session. A line for any failing test is given at both.
    TestFails { not_mine: bool },
    /// The same command failed with the same error again in a turn.
    SameError,
    /// The agent is about to say it's done: its turn ends having changed
    /// files, or a helper finishes its own work.
    AboutToFinish,
    /// The agent puts a plan to the person. Its words are matched.
    Plan,
    /// The agent asks the person a question. Its words are matched.
    Question,
    /// The agent hands a helper work, and the helper starts. Its brief is
    /// matched.
    HandOff,
    /// A helper reports back, and the agent reads what it said.
    ReportBack,
    /// Between the agent's steps: its latest words or reasoning. They're
    /// matched.
    BetweenSteps,
}

use Moment::*;

impl Moment {
    /// Every moment, each intent and qualifier its own, in order.
    pub fn all() -> Vec<Moment> {
        let mut out = vec![SessionStart, Message, BeforeFirstChange, BeforeFirstRun];
        out.extend(Intent::ALL.map(Run));
        out.extend([
            TestFails { not_mine: false },
            TestFails { not_mine: true },
            SameError,
            AboutToFinish,
            Plan,
            Question,
            HandOff,
            ReportBack,
            BetweenSteps,
        ]);
        out
    }

    /// As kelve writes it: `session_start`, `run/tests`,
    /// `test_fails/not_mine`.
    pub fn name(self) -> String {
        match self {
            Run(intent) => format!("run/{}", intent.name()),
            TestFails { not_mine: true } => "test_fails/not_mine".into(),
            other => other.base().into(),
        }
    }

    /// Its name without an intent or qualifier.
    fn base(self) -> &'static str {
        match self {
            SessionStart => "session_start",
            Message => "message",
            BeforeFirstChange => "before_first_change",
            BeforeFirstRun => "before_first_run",
            Run(_) => "run",
            TestFails { .. } => "test_fails",
            SameError => "same_error",
            AboutToFinish => "about_to_finish",
            Plan => "plan",
            Question => "question",
            HandOff => "hand_off",
            ReportBack => "report_back",
            BetweenSteps => "between_steps",
        }
    }

    /// The moment a name means, as `name` writes it. `run` needs its
    /// intent; nothing else takes one.
    pub fn parse(name: &str) -> Option<Moment> {
        let name = name.trim().to_lowercase();
        let (base, rest) = match name.split_once('/') {
            Some((b, r)) => (b.trim(), Some(r.trim())),
            None => (name.as_str(), None),
        };
        match (base, rest) {
            ("run", Some(intent)) => Intent::parse(intent).map(Run),
            ("test_fails", Some("not_mine")) => Some(TestFails { not_mine: true }),
            (_, Some(_)) | ("run", None) => None,
            (base, None) => Moment::all().into_iter().find(|m| m.base() == base),
        }
    }

    /// In plain words, as people read it beside a line: "before running the
    /// tests", "when a test I didn't write fails".
    pub fn shown(self) -> String {
        match self {
            SessionStart => "as a session starts".into(),
            Message => "when I send a message".into(),
            BeforeFirstChange => "before the first change".into(),
            BeforeFirstRun => "before the first command".into(),
            Run(intent) => format!("before {}", intent.shown()),
            TestFails { not_mine: false } => "when a test fails".into(),
            TestFails { not_mine: true } => "when a test I didn't write fails".into(),
            SameError => "when the same error comes back".into(),
            AboutToFinish => "before saying done".into(),
            Plan => "before putting a plan to me".into(),
            Question => "before asking me a question".into(),
            HandOff => "when you hand work off".into(),
            ReportBack => "when a helper reports back".into(),
            BetweenSteps => "between steps".into(),
        }
    }

    /// Whether what's said there is matched to lines by its words: the
    /// person's message, a plan, a question, a helper's brief, the agent's
    /// words between steps.
    pub fn has_words(self) -> bool {
        matches!(self, Message | Plan | Question | HandOff | BetweenSteps)
    }

    /// Whether a line compiled to this moment is a candidate at `now`: the
    /// same moment, with the same intent; a line for any failing test at
    /// one the agent didn't write too.
    pub fn covers(self, now: Moment) -> bool {
        match (self, now) {
            (TestFails { not_mine: false }, TestFails { .. }) => true,
            (a, b) => a == b,
        }
    }

    /// How specific it is, for putting the lines that hold most closely
    /// first: a qualifier or an intent other than `other` beats none.
    pub fn specificity(self) -> u8 {
        match self {
            TestFails { not_mine: true } | SameError => 3,
            Run(Intent::Other) => 1,
            Run(_) => 3,
            Message | BetweenSteps | SessionStart => 1,
            _ => 2,
        }
    }

    /// The agent's events this moment can come with (`agents::Moment`):
    /// what each adapter is asked for, so what each agent can be given is
    /// read from what its hooks can say (`reaches`). A moment before a tool
    /// comes just after it where the agent takes nothing before one.
    pub fn events(self) -> &'static [agents::Moment] {
        use agents::Moment as E;
        match self {
            SessionStart => &[E::Start, E::Compacted],
            Message => &[E::Prompt],
            BeforeFirstChange | BeforeFirstRun | Run(_) => &[E::BeforeTool, E::AfterTool],
            TestFails { .. } | SameError | ReportBack => &[E::AfterTool],
            AboutToFinish => &[E::TurnEnd, E::SubagentEnd, E::TaskDone],
            Plan => &[E::Plan],
            Question => &[E::Question],
            HandOff => &[E::SubagentStart, E::BeforeTool],
            BetweenSteps => &[E::Batch],
        }
    }
}

impl fmt::Display for Moment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name())
    }
}

impl Serialize for Moment {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.name())
    }
}

impl<'de> Deserialize<'de> for Moment {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Moment, D::Error> {
        let name = String::deserialize(d)?;
        Moment::parse(&name)
            .ok_or_else(|| serde::de::Error::custom(format!("no moment is called {name:?}")))
    }
}

impl Agent {
    /// Whether kelve's hook can give this agent text at a moment: at one of
    /// its events for it, as words the agent's model reads, or, for a plan
    /// or a question, as the reason the call is refused; or kept for the
    /// agent's next request, where that's all it takes after a tool
    /// (Antigravity).
    pub fn reaches(self, moment: Moment) -> bool {
        let refusal = matches!(moment, Plan | Question);
        moment.events().iter().any(|&e| {
            self.ways(e)
                .iter()
                .any(|(_, w)| w.lands != Lands::Refusal || refusal)
                || (e == agents::Moment::AfterTool
                    && self
                        .ways(agents::Moment::Batch)
                        .iter()
                        .any(|(_, w)| w.lands == Lands::NextRequest)
                    && self.hook_on(agents::Moment::AfterTool))
        })
    }

    /// Whether the agent's hook runs on any of its events for this one.
    fn hook_on(self, event: agents::Moment) -> bool {
        self.adapter()
            .hooks
            .is_some_and(|h| h.events.iter().any(|e| e.moments.contains(&event)))
    }
}

// ---------------------------------------------------------------- the session's state

/// A command that failed, and the first lines of what it said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Failure {
    /// The command, as kelve knows it again (`hook::command_key`).
    pub command: String,
    pub error: String,
}

/// What an agent (or one of its helpers) has done so far in a session,
/// from the session log, before the event at hand: what the moments that
/// depend on it are read from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The files it changed this session, in the order it first did.
    pub changed: Vec<String>,
    /// The files it changed this turn.
    pub changed_in_turn: Vec<String>,
    /// The test files the session changed, by the agent or any helper: a
    /// test failing in one of them isn't someone else's.
    pub tests_changed: Vec<String>,
    /// It has run a command that does something this session.
    pub ran: bool,
    /// The tests or a build ran since it last changed a file.
    pub checked: bool,
    /// The commands that failed this turn, oldest first.
    pub failed: Vec<Failure>,
    /// How many tool calls it has made this turn.
    pub calls: usize,
}

impl State {
    /// The state of the agent itself (`by` None) or of one helper, from a
    /// session's events in order, everyone's: its turn began with the
    /// person's last message, or, for a helper, its last start. A command's
    /// intents are read with the project's `scripts`.
    pub fn read(agent: Agent, events: &[Event], by: Option<&str>, scripts: &Scripts) -> State {
        let mut s = State::default();
        let own = |e: &&Event| e.by.as_deref() == by;
        let begins = match by {
            None => Kind::Prompt,
            Some(_) => Kind::Subagent,
        };
        let turn = events
            .iter()
            .rposition(|e| own(&e) && e.kind == Some(begins))
            .unwrap_or(0);
        for (i, e) in events.iter().enumerate() {
            if e.kind != Some(Kind::Tool) {
                continue;
            }
            let input: Value = e
                .input
                .as_deref()
                .and_then(|i| serde_json::from_str(i).ok())
                .unwrap_or_default();
            let verb = agent.verb(e.tool.as_deref().unwrap_or_default());
            let ok = e.ended != Some(Ended::Failed);
            if verb == Some(Verb::Edit)
                && ok
                && let Some(f) = crate::hook::file_in(&input)
                    .filter(|f| crate::persona::is_test_file(f) && !s.tests_changed.contains(f))
            {
                s.tests_changed.push(f);
            }
            if !own(&e) {
                continue;
            }
            let this_turn = i >= turn;
            if this_turn {
                s.calls += 1;
            }
            match verb {
                Some(Verb::Edit) if ok => {
                    let Some(file) = crate::hook::file_in(&input) else {
                        continue;
                    };
                    s.checked = false;
                    if !s.changed.contains(&file) {
                        s.changed.push(file.clone());
                    }
                    if this_turn && !s.changed_in_turn.contains(&file) {
                        s.changed_in_turn.push(file);
                    }
                }
                Some(Verb::Run) => {
                    let Some(line) = crate::hook::command_line(&input) else {
                        continue;
                    };
                    let intents = command::intents(&line, scripts);
                    if intents.is_empty() {
                        continue;
                    }
                    s.ran = true;
                    if ok
                        && intents
                            .iter()
                            .any(|i| matches!(i, Intent::Tests | Intent::Build))
                    {
                        s.checked = true;
                    }
                    if !ok && this_turn {
                        s.failed.push(Failure {
                            command: crate::hook::command_key(&line),
                            error: e.error.clone().unwrap_or_default(),
                        });
                    }
                }
                _ => {}
            }
        }
        s
    }
}

/// Whether two errors are the same, but for numbers, times and spacing:
/// `finished in 0.31s` and `finished in 0.29s` are.
pub fn same_error(a: &str, b: &str) -> bool {
    fn plain(t: &str) -> String {
        let t: String = t
            .chars()
            .map(|c| {
                if c.is_ascii_digit() {
                    '#'
                } else {
                    c.to_ascii_lowercase()
                }
            })
            .collect();
        t.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    let (a, b) = (plain(a), plain(b));
    !a.is_empty() && a == b
}

/// Whether a failing test isn't the agent's: none of the test files its
/// error names were changed this session, or, when it names none, no test
/// file was.
fn not_mine(error: &str, tests_changed: &[String]) -> bool {
    let named: Vec<&str> = crate::persona::command_paths(error)
        .into_iter()
        .filter(|p| crate::persona::is_test_file(p))
        .collect();
    if named.is_empty() {
        return tests_changed.is_empty();
    }
    !named.iter().any(|n| {
        tests_changed
            .iter()
            .any(|c| c.ends_with(n.trim_start_matches("./")) || n.ends_with(c.as_str()))
    })
}

// ---------------------------------------------------------------- an event's moments

/// The moments an event of the agent's work is, most specific first: from
/// the agent's event as its hook took it (`hook::Moment`), the intents of
/// the command it's about to run or ran (`command::intents`, none when it
/// ran none or one that only reads), and the state of the session before
/// it (`State`). None for an event that's no moment for a line.
pub fn at(agent: Agent, m: &crate::hook::Moment, state: &State, intents: &[Intent]) -> Vec<Moment> {
    use agents::Moment as E;
    let verb = m.tool.as_deref().and_then(|t| agent.verb(t));
    let before_tools = agent.speaks_at(E::BeforeTool);
    let mut out = Vec::new();
    let runs = |out: &mut Vec<Moment>| {
        if !intents.is_empty() {
            if !state.ran {
                out.push(BeforeFirstRun);
            }
            out.extend(intents.iter().map(|i| Run(*i)));
        }
    };
    match m.at {
        E::Start | E::Compacted => out.push(SessionStart),
        E::Prompt => out.push(Message),
        E::Batch
            if m.step
                .as_ref()
                .is_some_and(|s| s.kind == Kind::Prompt.name()) =>
        {
            out.push(Message)
        }
        E::Batch | E::Said => out.push(BetweenSteps),
        E::Plan => out.push(Plan),
        E::Question => out.push(Question),
        E::SubagentStart => out.push(HandOff),
        E::BeforeTool => match verb {
            Some(Verb::Edit) if state.changed_in_turn.is_empty() => out.push(BeforeFirstChange),
            Some(Verb::Run) => runs(&mut out),
            Some(Verb::Hand) => out.push(HandOff),
            _ => {}
        },
        E::AfterTool if m.what == "failed" => {
            let error = m.text.as_deref().unwrap_or_default();
            if intents.contains(&Intent::Tests) {
                out.push(TestFails {
                    not_mine: not_mine(error, &state.tests_changed),
                });
            }
            let command = m.command.as_deref().unwrap_or_default();
            if !command.is_empty()
                && state
                    .failed
                    .iter()
                    .any(|f| f.command == command && same_error(&f.error, error))
            {
                out.push(SameError);
            }
        }
        E::AfterTool => match verb {
            // Where the agent takes nothing before a tool, the moment
            // before it comes just after: handing work off too.
            Some(Verb::Hand) => {
                out.push(ReportBack);
                if !before_tools {
                    out.push(HandOff);
                }
            }
            Some(Verb::Edit) if !before_tools && state.changed_in_turn.is_empty() => {
                out.push(BeforeFirstChange)
            }
            Some(Verb::Run) if !before_tools && m.what == "ran" => runs(&mut out),
            _ => {}
        },
        E::SubagentEnd if !m.again => out.push(AboutToFinish),
        E::TurnEnd | E::TaskDone if !m.again && !state.changed_in_turn.is_empty() => {
            out.push(AboutToFinish)
        }
        _ => {}
    }
    out.sort_by_key(|m| std::cmp::Reverse(m.specificity()));
    out
}

#[cfg(test)]
mod tests;
