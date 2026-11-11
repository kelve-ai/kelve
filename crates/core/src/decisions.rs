//! What the person's agent decided in a piece of work, found from what it
//! did and what it says it did, and laid out as a log: for each of the
//! person's requests, the stages of what it did, and the decisions as points
//! among them (persona-loop-design.md, sections 2 and 3).
//!
//! Neither source is trusted alone. The agent's account (`account@3`),
//! written as it hands over while it remembers, is the only place a reason
//! never said aloud can come from; the trace (`core::trace`) is what it
//! actually did. kelve's own model reads the reduced trace a request at a
//! time with the account beside it (`decisions@2`), and kelve checks its
//! answer here, in code, before anything is kept: every event it cites is
//! one it was given, every line is in the change, and what the agent said
//! it ran or read is matched against its tool calls. A mismatch is kept as
//! its own plain sentence. A subagent's work is read in a call of its own,
//! for at most three decisions, each hanging under the decision that
//! started it. What it did for each decision is built here from the events
//! it cites, with no model. What one hand-over may cost is bounded
//! (`plan`): a long trace's older requests are laid out as stages, in code.
//! From a finished log, `questions_from_log@2` writes at most three short,
//! open questions, never about a decision the person already corrected. No
//! IO.

use std::collections::BTreeSet;
use std::ops::Range as Within;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use crate::debrief::{Changed, Lines, Origin, Range};
use crate::text::re;
use crate::trace::{Kind, Numbered, Reduced};

/// The most decisions the agent's account may hold.
pub const MOST_ACCOUNT: usize = 8;
/// The most decisions kelve's model may find in one request of the
/// session's own work.
pub const MOST_PER_REQUEST: usize = 5;
/// The most it may find in one subagent's work.
pub const MOST_PER_SUBAGENT: usize = 3;
/// The most decisions a log keeps for one request, its subagents' with
/// the session's own.
pub const MOST_IN_REQUEST: usize = 7;
/// The most pieces of the session's own work kelve's model reads for one
/// hand-over; older requests are laid out as stages, in code.
pub const MOST_PIECES: usize = 2;
/// The most subagents whose work kelve's model reads for one hand-over;
/// the rest are laid out as stages, in code.
pub const MOST_SUBAGENTS: usize = 4;
/// The fewest tool calls a subagent's work needs for kelve's model to read
/// it: less is laid out as stages.
pub const SUBAGENT_CALLS: usize = 3;
/// The most steps of what it did a decision shows.
pub const MOST_DID: usize = 5;
/// The most paths not taken a decision names.
pub const MOST_OVER: usize = 4;
/// The most questions written from one log.
pub const MOST_QUESTIONS: usize = 3;
/// The longest sentence kelve keeps from a model or the agent: a choice, a
/// path not taken, a stage's summary.
pub const LINE: usize = 200;
/// The longest reason.
pub const WHY: usize = 600;
/// The longest question, in characters and in words.
pub const QUESTION: usize = 120;
pub const QUESTION_WORDS: usize = 15;

// ---------------------------------------------------------------- kinds

/// What the agent was doing in a stretch of its work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum StageKind {
    /// Read files to understand.
    Looked,
    /// Searched the code or the web.
    Searched,
    /// Wrote or ran something to see if it works.
    Tried,
    /// A run of failures.
    Failed,
    /// Made the change.
    Changed,
    /// Ran tests, builds or checks.
    Checked,
}

impl StageKind {
    pub const ALL: [StageKind; 6] = [
        StageKind::Looked,
        StageKind::Searched,
        StageKind::Tried,
        StageKind::Failed,
        StageKind::Changed,
        StageKind::Checked,
    ];

    pub fn name(self) -> &'static str {
        match self {
            StageKind::Looked => "looked",
            StageKind::Searched => "searched",
            StageKind::Tried => "tried",
            StageKind::Failed => "failed",
            StageKind::Changed => "changed",
            StageKind::Checked => "checked",
        }
    }

    pub fn parse(name: &str) -> Option<StageKind> {
        StageKind::ALL.into_iter().find(|k| k.name() == name)
    }
}

/// What a decision was about. A guess the person can correct, never a gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DecisionKind {
    /// How to do it.
    Approach,
    /// A library, service or tool added or chosen.
    Dependency,
    /// What it left out, or added beyond what was asked.
    Scope,
    /// What it took to be so without checking.
    Assumption,
    /// What it ran, or skipped, to see it works.
    Check,
    /// It went against an instruction, the person's or the project's.
    Against,
}

impl DecisionKind {
    pub const ALL: [DecisionKind; 6] = [
        DecisionKind::Approach,
        DecisionKind::Dependency,
        DecisionKind::Scope,
        DecisionKind::Assumption,
        DecisionKind::Check,
        DecisionKind::Against,
    ];

    pub fn name(self) -> &'static str {
        match self {
            DecisionKind::Approach => "approach",
            DecisionKind::Dependency => "dependency",
            DecisionKind::Scope => "scope",
            DecisionKind::Assumption => "assumption",
            DecisionKind::Check => "check",
            DecisionKind::Against => "against",
        }
    }

    pub fn parse(name: &str) -> Option<DecisionKind> {
        DecisionKind::ALL.into_iter().find(|k| k.name() == name)
    }
}

/// Where a decision's reason comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WhySource {
    /// Its words or reasoning at the time, quoted by event.
    Trace,
    /// Said afterwards, in its account.
    Account,
    /// Never said.
    None,
}

impl WhySource {
    pub fn name(self) -> &'static str {
        match self {
            WhySource::Trace => "trace",
            WhySource::Account => "account",
            WhySource::None => "none",
        }
    }

    pub fn parse(name: &str) -> Option<WhySource> {
        [WhySource::Trace, WhySource::Account, WhySource::None]
            .into_iter()
            .find(|k| k.name() == name)
    }
}

/// Whether the agent's account and the trace agree on a decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Checked {
    /// Its account names it, and the trace shows it.
    Agree,
    /// Only its account names it: the trace doesn't show it, or there's no
    /// trace.
    AccountOnly,
    /// The trace shows it; its account leaves it out.
    TraceOnly,
    /// The trace shows otherwise than it said.
    Contradicted,
}

impl Checked {
    pub fn name(self) -> &'static str {
        match self {
            Checked::Agree => "agree",
            Checked::AccountOnly => "account_only",
            Checked::TraceOnly => "trace_only",
            Checked::Contradicted => "contradicted",
        }
    }

    pub fn parse(name: &str) -> Option<Checked> {
        [
            Checked::Agree,
            Checked::AccountOnly,
            Checked::TraceOnly,
            Checked::Contradicted,
        ]
        .into_iter()
        .find(|k| k.name() == name)
    }

    /// From whether its account names it, whether the trace shows it, and
    /// whether anything it said is contradicted.
    pub fn of(in_account: bool, in_trace: bool, contradicted: bool) -> Checked {
        match (contradicted, in_account, in_trace) {
            (true, _, _) => Checked::Contradicted,
            (false, true, true) => Checked::Agree,
            (false, true, false) => Checked::AccountOnly,
            (false, false, _) => Checked::TraceOnly,
        }
    }
}

/// Why a question is worth asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Worth {
    /// The person already corrected it while the agent worked.
    Corrected,
    /// It could as easily have gone the other way.
    EitherWay,
    /// It recurs across their work.
    Recurs,
    /// The repository doesn't already say.
    Unsaid,
}

impl Worth {
    pub fn name(self) -> &'static str {
        match self {
            Worth::Corrected => "corrected",
            Worth::EitherWay => "either_way",
            Worth::Recurs => "recurs",
            Worth::Unsaid => "unsaid",
        }
    }

    pub fn parse(name: &str) -> Option<Worth> {
        [
            Worth::Corrected,
            Worth::EitherWay,
            Worth::Recurs,
            Worth::Unsaid,
        ]
        .into_iter()
        .find(|k| k.name() == name)
    }
}

/// Whether the trace supports something the agent said.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Support {
    Supported,
    Unsupported,
    Contradicted,
}

/// Whose call a decision was, as kelve's model says: the agent's own, or
/// what the person told it in the trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Whose {
    Own,
    Person,
}

impl Whose {
    pub fn origin(self) -> Origin {
        match self {
            Whose::Own => Origin::Own,
            Whose::Person => Origin::Said,
        }
    }
}

fn names<T: Copy>(all: &[T], name: fn(T) -> &'static str) -> Value {
    Value::Array(all.iter().map(|k| json!(name(*k))).collect())
}

// ---------------------------------------------------------------- the account

/// One decision in the agent's account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountDecision {
    pub chose: String,
    #[serde(default)]
    pub over: Vec<String>,
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub kind: Option<DecisionKind>,
}

/// The agent's account of a piece of work, as it hands it over: the
/// decisions it made, what else was open and why, and what it ran to check.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    #[serde(default)]
    pub decisions: Vec<AccountDecision>,
    #[serde(default)]
    pub checks: String,
}

/// The shape of the agent's account.
pub fn account_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "decisions": {
                "type": "array",
                "maxItems": MOST_ACCOUNT,
                "items": {
                    "type": "object",
                    "properties": {
                        "chose": { "type": "string" },
                        "over": { "type": "array", "items": { "type": "string" } },
                        "why": { "type": "string" },
                        "kind": { "type": "string", "enum": names(&DecisionKind::ALL, DecisionKind::name) },
                    },
                    "required": ["chose", "over", "why", "kind"],
                },
            },
            "checks": { "type": "string" },
        },
        "required": ["decisions", "checks"],
    })
}

/// The agent's account, read and checked: or what to fix, in a sentence it
/// can act on.
pub fn read_account(value: &Value) -> Result<Account, String> {
    let account: Account = serde_json::from_value(value.clone()).map_err(|e| {
        format!(
            "The account isn't in the shape the job gives: {e}. Answer with decisions and checks."
        )
    })?;
    let mut problems = Vec::new();
    if account.decisions.len() > MOST_ACCOUNT {
        problems.push(format!(
            "It names {} decisions: give the {MOST_ACCOUNT} that mattered most.",
            account.decisions.len()
        ));
    }
    for (i, d) in account.decisions.iter().enumerate() {
        let n = i + 1;
        if d.chose.trim().is_empty() {
            problems.push(format!("Decision {n} has no chose: say what you did."));
        }
        if d.chose.chars().count() > LINE {
            problems.push(format!(
                "Decision {n}'s chose is longer than {LINE} characters: say it in a sentence."
            ));
        }
        if d.over.len() > MOST_OVER {
            problems.push(format!(
                "Decision {n} names {} other ways: give the {MOST_OVER} likeliest.",
                d.over.len()
            ));
        }
        if d.why.chars().count() > WHY {
            problems.push(format!(
                "Decision {n}'s why is longer than {WHY} characters: say it in a sentence or two."
            ));
        }
    }
    if problems.is_empty() {
        Ok(account)
    } else {
        Err(format!("Fix the account: {}", problems.join(" ")))
    }
}

/// The account as kelve's model reads it: each decision numbered.
pub fn account_text(account: &Account) -> String {
    let mut out = Vec::new();
    for (i, d) in account.decisions.iter().enumerate() {
        let mut item = format!("{}. Chose: {}", i + 1, one_line(&d.chose));
        if !d.over.is_empty() {
            let over: Vec<String> = d.over.iter().map(|o| one_line(o)).collect();
            item.push_str(&format!("\n   Over: {}", over.join("; ")));
        }
        if !d.why.trim().is_empty() {
            item.push_str(&format!("\n   Why: {}", one_line(&d.why)));
        }
        if let Some(k) = d.kind {
            item.push_str(&format!("\n   Kind: {}", k.name()));
        }
        out.push(item);
    }
    if out.is_empty() {
        out.push("It names no decisions.".into());
    }
    if !account.checks.trim().is_empty() {
        out.push(format!(
            "What it ran to check: {}",
            one_line(&account.checks)
        ));
    }
    out.join("\n")
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------- the trace, in parts

/// Part of a reduced trace: some of one request's events, as indices into
/// `Reduced::events`, from and to (not including).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub segment: usize,
    pub from: usize,
    pub to: usize,
}

fn line_size(e: &Numbered) -> usize {
    if e.in_subagent() { 0 } else { e.line.len() + 8 }
}

/// A reduced trace in pieces a model reads at once, each at most `most`
/// characters where it can be: whole requests together while they fit, and
/// a request too long for one piece split into parts of its own, in order.
/// Only the session's own events count: a subagent's are read apart.
pub fn pieces(reduced: &Reduced, most: usize) -> Vec<Vec<Part>> {
    pieces_in(reduced, 0..reduced.segments.len(), most)
}

/// `pieces`, of some of the requests.
pub fn pieces_in(reduced: &Reduced, segments: Within<usize>, most: usize) -> Vec<Vec<Part>> {
    let most = most.max(1);
    let mut parts: Vec<(Part, usize)> = Vec::new();
    for segment in segments {
        let Some(s) = reduced.segments.get(segment) else {
            continue;
        };
        let events = reduced.events.get(s.from..s.to).unwrap_or_default();
        let mut from = s.from;
        let mut size = 0;
        for (i, e) in events.iter().enumerate() {
            let at = s.from + i;
            if size > 0 && size + line_size(e) > most {
                parts.push((
                    Part {
                        segment,
                        from,
                        to: at,
                    },
                    size,
                ));
                from = at;
                size = 0;
            }
            size += line_size(e);
        }
        if s.to > from {
            parts.push((
                Part {
                    segment,
                    from,
                    to: s.to,
                },
                size,
            ));
        }
    }
    let mut out: Vec<Vec<Part>> = Vec::new();
    let mut size = 0;
    for (part, n) in parts {
        match out.last_mut() {
            Some(last) if size + n <= most => last.push(part),
            _ => {
                out.push(vec![part]);
                size = 0;
            }
        }
        size += n;
    }
    out
}

/// What a model reads of a part: each of the session's own events
/// numbered `[12]`.
pub fn part_text(reduced: &Reduced, part: &Part) -> String {
    reduced
        .events
        .get(part.from..part.to)
        .unwrap_or_default()
        .iter()
        .filter(|e| !e.in_subagent())
        .map(|e| format!("[{}] {}", e.n, e.line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// When each segment's request was made, in ms, in the order of
/// `Reduced::segments`: None for what came before the first request, or
/// one with no time.
pub fn request_times(reduced: &Reduced) -> Vec<Option<i64>> {
    reduced.segments.iter().map(|s| s.at).collect()
}

// ---------------------------------------------------------------- what one hand-over costs

/// Some of a subagent's stretch, as indices into `Reduced::events`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubPart {
    pub stretch: usize,
    pub from: usize,
    pub to: usize,
}

/// What kelve's model reads of a hand-over's trace, and what kelve lays out
/// in code alone, so one hand-over costs at most `MOST_PIECES` calls for
/// the session's own work and `MOST_SUBAGENTS` for its subagents'.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// The pieces of the session's own work for kelve's model, in order.
    pub pieces: Vec<Vec<Part>>,
    /// The subagents' work for kelve's model, a call each.
    pub subagents: Vec<SubPart>,
    /// The session's own work laid out as stages only.
    pub in_code: Vec<Part>,
    /// Subagents' work laid out as stages only.
    pub subagents_in_code: Vec<SubPart>,
    /// How many of the person's requests are laid out as stages only, the
    /// oldest, because the trace was too long to read whole.
    pub older: usize,
}

/// What kelve's model reads of some of a trace's requests, and what's laid
/// out in code: the newest `MOST_PIECES` pieces of the session's own work,
/// each at most `most` characters, the older laid out as stages; and the
/// newest `MOST_SUBAGENTS` subagents with at least `SUBAGENT_CALLS` tool
/// calls, started in a request it reads, each the newest of its work that
/// fits one piece; the rest laid out as stages.
pub fn plan(reduced: &Reduced, segments: Within<usize>, most: usize) -> Plan {
    let mut all = pieces_in(reduced, segments.clone(), most);
    let keep = all.len().saturating_sub(MOST_PIECES);
    let older: Vec<Vec<Part>> = all.drain(..keep).collect();
    let in_code: Vec<Part> = older.into_iter().flatten().collect();
    let read: BTreeSet<usize> = all.iter().flatten().map(|p| p.segment).collect();
    let coded: BTreeSet<usize> = in_code.iter().map(|p| p.segment).collect();
    let mut plan = Plan {
        older: coded.difference(&read).count(),
        pieces: all,
        in_code,
        ..Plan::default()
    };
    let mut chosen = 0;
    for (i, st) in reduced.stretches.iter().enumerate().rev() {
        if !segments.contains(&st.segment) {
            continue;
        }
        let own: Vec<usize> = (st.from..st.to)
            .filter(|j| reduced.events.get(*j).is_some_and(|e| e.by == Some(i)))
            .collect();
        let calls = own
            .iter()
            .filter(|j| reduced.events[**j].kind == Kind::Tool)
            .count();
        let whole = SubPart {
            stretch: i,
            from: st.from,
            to: st.to,
        };
        if chosen >= MOST_SUBAGENTS || calls < SUBAGENT_CALLS || !read.contains(&st.segment) {
            plan.subagents_in_code.push(whole);
            continue;
        }
        chosen += 1;
        // The newest of its work that fits one piece.
        let mut size = 0;
        let mut from = st.to;
        for j in own.iter().rev() {
            let n = reduced.events[*j].line.len() + 8;
            if size > 0 && size + n > most {
                break;
            }
            size += n;
            from = *j;
        }
        if from > st.from {
            plan.subagents_in_code.push(SubPart {
                stretch: i,
                from: st.from,
                to: from,
            });
        }
        plan.subagents.push(SubPart {
            stretch: i,
            from,
            to: st.to,
        });
    }
    plan.subagents.reverse();
    plan.subagents_in_code.reverse();
    plan
}

/// What a model reads of some of a subagent's work: its own events,
/// numbered as in the whole trace.
pub fn sub_text(reduced: &Reduced, part: &SubPart) -> String {
    reduced
        .events
        .get(part.from..part.to)
        .unwrap_or_default()
        .iter()
        .filter(|e| e.by == Some(part.stretch))
        .map(|e| format!("[{}] {}", e.n, e.line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What kind of doing a tool call is, as a stage.
fn stage_kind_of(c: &Call<'_>) -> StageKind {
    if c.failed {
        return StageKind::Failed;
    }
    let tool = tool_name(c.tool);
    match tool.as_str() {
        "read" | "view" | "ls" | "notebookread" | "read_file" | "list_directory" => {
            StageKind::Looked
        }
        "grep"
        | "glob"
        | "search"
        | "websearch"
        | "webfetch"
        | "toolsearch"
        | "find"
        | "search_file_content"
        | "web_search" => StageKind::Searched,
        "edit" | "write" | "multiedit" | "notebookedit" | "apply_patch" | "str_replace"
        | "create" | "write_file" | "replace" => StageKind::Changed,
        _ if is_test(c) || BUILD_COMMAND.is_match(c.input) => StageKind::Checked,
        _ => StageKind::Tried,
    }
}

/// A tool's name as a plain word: `mcp__kelve__open` is `open`.
fn tool_name(tool: &str) -> String {
    tool.rsplit("__").next().unwrap_or(tool).to_lowercase()
}

/// Stages laid out in code alone, with no model: each run of tool calls of
/// one kind of doing, with what they did as its summary. `span` (indices
/// into `Reduced::events`) and `by` say which events: the session's own (None) or a subagent's
/// stretch.
pub fn code_stages(
    reduced: &Reduced,
    span: (usize, usize),
    by: Option<usize>,
    root: &str,
) -> Vec<Stage> {
    let (from, to) = span;
    let events: Vec<&Numbered> = reduced
        .events
        .get(from..to)
        .unwrap_or_default()
        .iter()
        .filter(|e| e.by == by)
        .collect();
    let segment = reduced
        .segments
        .iter()
        .position(|s| s.from <= from && from < s.to.max(s.from + 1))
        .unwrap_or(0);
    let description = by
        .and_then(|i| reduced.stretches.get(i))
        .map(|s| s.description.clone());
    let mut runs: Vec<(StageKind, Vec<&Numbered>)> = Vec::new();
    for e in events {
        let Some(c) = call_of(e) else {
            continue;
        };
        let kind = stage_kind_of(&c);
        match runs.last_mut() {
            Some((k, items)) if *k == kind => items.push(e),
            _ => runs.push((kind, vec![e])),
        }
    }
    runs.into_iter()
        .map(|(kind, items)| {
            let ns: Vec<usize> = items.iter().map(|e| e.n).collect();
            let did = did_of(reduced, &ns, root);
            let summary = did
                .iter()
                .take(3)
                .map(|d| d.what.clone())
                .collect::<Vec<_>>()
                .join("; ");
            let failed = items
                .iter()
                .filter(|e| call_of(e).is_some_and(|c| c.failed))
                .count();
            Stage {
                segment,
                kind,
                summary: clean(&summary, LINE),
                from: ns.first().copied().unwrap_or(0),
                to: ns.last().copied().unwrap_or(0),
                calls: u32::try_from(items.len()).unwrap_or(u32::MAX),
                failed: u32::try_from(failed).unwrap_or(u32::MAX),
                by: description.clone(),
            }
        })
        .collect()
}

// ---------------------------------------------------------------- what it did, for each decision

/// One plain step of what the agent did, built in code from a tool call:
/// "Ran `cargo test --all`", "Edited `src/lib.rs`", "Read 3 files".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Did {
    pub what: String,
    /// Whether it failed.
    pub failed: bool,
}

/// A path as a person reads it: inside the folder handed over, from its
/// root; else its last two parts.
fn short_path(path: &str, root: &str) -> String {
    let path = path.trim();
    let root = root.trim_end_matches('/');
    if !root.is_empty()
        && let Some(rest) = path.strip_prefix(root).and_then(|r| r.strip_prefix('/'))
    {
        return rest.to_string();
    }
    let parts: Vec<&str> = path.trim_end_matches('/').rsplit('/').take(2).collect();
    parts.into_iter().rev().collect::<Vec<_>>().join("/")
}

/// What a call was given, as a person would name it: a command, a path or
/// a pattern, clipped.
fn subject(input: &str) -> String {
    let main = input.split(" (").next().unwrap_or(input).trim();
    crate::text::clip(main, 80)
}

/// One call as a plain step, and what it's about, to join like steps.
fn step_of(c: &Call<'_>, root: &str) -> (String, String) {
    let tool = tool_name(c.tool);
    let what = subject(c.input);
    let path = short_path(&what, root);
    let quoted = |t: &str| format!("`{}`", t.replace('`', "'"));
    let line = match tool.as_str() {
        "read" | "view" | "notebookread" | "read_file" => format!("Read {}", quoted(&path)),
        "edit" | "multiedit" | "notebookedit" | "str_replace" | "replace" => {
            format!("Edited {}", quoted(&path))
        }
        "write" | "create" | "write_file" => format!("Wrote {}", quoted(&path)),
        "apply_patch" => "Applied a patch".to_string(),
        "bash" | "shell" | "exec_command" | "run_shell_command" | "local_shell" => {
            if what.is_empty() {
                "Ran a command".to_string()
            } else {
                format!("Ran {}", quoted(&what))
            }
        }
        "grep" | "search_file_content" => format!("Searched for {}", quoted(&what)),
        "glob" | "ls" | "list_directory" | "find" => format!("Looked for {}", quoted(&path)),
        "websearch" | "web_search" => format!("Searched the web for {}", quoted(&what)),
        "webfetch" => format!("Read {}", quoted(&what)),
        "agent" | "task" => format!("Gave a subagent {}", quoted(&what)),
        "todowrite" => "Updated its to-do list".to_string(),
        _ => format!("Used {}", quoted(&tool)),
    };
    (line, tool)
}

/// What the agent did in some events, as up to `MOST_DID` plain steps, in
/// order, built in code with no model: like reads together ("Read 3
/// files"), each with whether it failed.
pub fn did_of(reduced: &Reduced, events: &[usize], root: &str) -> Vec<Did> {
    let mut ns: Vec<usize> = events.to_vec();
    ns.sort_unstable();
    ns.dedup();
    let mut out: Vec<(String, String, usize, bool)> = Vec::new();
    for n in ns {
        let Some(c) = reduced.event(n).and_then(call_of) else {
            continue;
        };
        let (line, tool) = step_of(&c, root);
        let reading = matches!(
            tool.as_str(),
            "read" | "view" | "read_file" | "notebookread"
        );
        match out.last_mut() {
            Some((_, t, count, failed)) if reading && *t == tool => {
                *count += 1;
                *failed |= c.failed;
            }
            Some((l, t, _, failed)) if *l == line && *t == tool => *failed |= c.failed,
            _ => out.push((line, tool, 1, c.failed)),
        }
    }
    out.into_iter()
        .take(MOST_DID)
        .map(|(line, _, count, failed)| Did {
            what: if count > 1 {
                format!("Read {count} files")
            } else {
                line
            },
            failed,
        })
        .collect()
}

// ---------------------------------------------------------------- tool calls, read mechanically

/// A tool call as its numbered line says it: the tool, what it was given,
/// and whether it failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call<'a> {
    pub n: usize,
    pub tool: &'a str,
    pub input: &'a str,
    pub failed: bool,
}

/// The tool call an event is, read from its line (`Tool Bash: cargo test →
/// failed, ...`); None for any other event.
pub fn call_of(e: &Numbered) -> Option<Call<'_>> {
    if e.kind != Kind::Tool {
        return None;
    }
    let rest = e.line.strip_prefix("Tool ")?;
    let (call, result) = rest.rsplit_once(" → ").unwrap_or((rest, ""));
    let (tool, input) = call.split_once(": ").unwrap_or((call, ""));
    Some(Call {
        n: e.n,
        tool: tool.trim(),
        input: input.trim(),
        failed: result.starts_with("failed"),
    })
}

static TEST_COMMAND: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\b(cargo\s+(\+\S+\s+)?(nextest|test)|(npm|yarn|pnpm|bun)\s+(run\s+)?(test|e2e)|bunx?\s+(vitest|jest|playwright)|pytest|py\.test|go\s+test|jest|vitest|mocha|rspec|phpunit|mvn\b[^|;&]*\btest|gradlew?\s+test|make\s+(test|check)|dotnet\s+test|deno\s+test|mix\s+test|ctest|playwright\s+test|tox)\b",
    )
});

static BUILD_COMMAND: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\b(cargo\s+(build|check|clippy)|(npm|yarn|pnpm|bun)\s+(run\s+)?(build|typecheck)|tsc|go\s+(build|vet)|gradlew?\s+build|mvn\s+(compile|package))\b",
    )
});

/// The command a call ran, when it ran one that runs tests.
fn is_test(c: &Call<'_>) -> bool {
    TEST_COMMAND.is_match(c.input)
}

fn build_of(c: &Call<'_>) -> Option<String> {
    BUILD_COMMAND
        .find(c.input)
        .map(|m| one_line(m.as_str()).to_lowercase())
}

/// Words that make a sentence say the agent didn't do something.
static NOT: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)\b(no|not|didn't|did not|don't|never|without|couldn't|wasn't|skipped|n't)\b")
});
static SAID_RAN_TESTS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(\b(ran|run|running|re-?ran|re-?run)\b[^.;]{0,40}\btests?\b|\btests?\b[^.;]{0,30}\b(pass|passes|passed|passing|green|ran)\b|\btested\b|\ball green\b)",
    )
});
static SAID_PASS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)(\btests?\b[^.;]{0,30}\b(pass|passes|passed|passing|green)\b|\ball green\b)")
});
static SAID_READ: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\b(read|reading|looked at|opened|went through|checked)\s+(the\s+)?`?([A-Za-z0-9_./-]*[A-Za-z0-9_-]\.[A-Za-z0-9]{1,8})`?",
    )
});
static SAID_RAN: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\b(ran|run|running)\s+`([^`]{2,120})`"));

/// The sentences of a text.
fn sentences(text: &str) -> Vec<&str> {
    text.split(['\n', '.', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// What the agent said it ran or read, against its tool calls: one plain
/// sentence for each claim the trace doesn't bear out. `calls` is every
/// tool call in the trace.
pub fn mismatches(said: &str, calls: &[Call<'_>]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |s: String| {
        if !out.contains(&s) {
            out.push(s);
        }
    };
    let tests: Vec<&Call<'_>> = calls.iter().filter(|c| is_test(c)).collect();
    for s in sentences(said) {
        let negated = NOT.is_match(s);
        // A sentence with a filename read as one: `export.rs` would stop at
        // its full stop otherwise.
        if !negated && SAID_RAN_TESTS.is_match(s) {
            match tests.last() {
                None => {
                    let built: BTreeSet<String> = calls.iter().filter_map(build_of).collect();
                    let only = built
                        .iter()
                        .next()
                        .map_or(String::new(), |b| format!(": only `{b}`"));
                    add(format!(
                        "It said it ran the tests. The trace shows no test command{only}."
                    ));
                }
                Some(last) if last.failed && SAID_PASS.is_match(s) => {
                    add(
                        "It said the tests pass. The last test command in the trace failed.".into(),
                    );
                }
                Some(_) => {}
            }
        }
        if negated {
            continue;
        }
        if let Some(c) = SAID_RAN.captures(s) {
            let command = one_line(c.get(2).map_or("", |m| m.as_str()));
            let words: Vec<&str> = command.split_whitespace().take(2).collect();
            let key = words.join(" ").to_lowercase();
            let ran = !key.is_empty()
                && calls
                    .iter()
                    .any(|c| one_line(c.input).to_lowercase().contains(&key));
            if !ran {
                add(format!(
                    "It said it ran `{command}`. The trace shows no such command."
                ));
            }
        }
    }
    // Filenames have full stops of their own: read them from the whole text.
    for c in SAID_READ.captures_iter(said) {
        let Some(path) = c.get(3).map(|m| m.as_str().trim_matches('/')) else {
            continue;
        };
        let before = &said[..c.get(0).map_or(0, |m| m.start())];
        let sentence_start = before.rfind(['\n', ';']).map_or(0, |i| i + 1);
        if NOT.is_match(&said[sentence_start..c.get(0).map_or(0, |m| m.end())]) {
            continue;
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        if name.is_empty() || !name.contains('.') {
            continue;
        }
        let read = calls.iter().any(|c| c.input.contains(name));
        if !read {
            add(format!(
                "It said it read `{path}`. The trace shows nothing that read it."
            ));
        }
    }
    out
}

// ---------------------------------------------------------------- decisions@2

/// What the trace shows a decision rests on: what it had seen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub text: String,
    #[serde(default)]
    pub events: Vec<usize>,
}

/// Lines in the change, both ends included, as the file is now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineRef {
    pub path: String,
    pub from: u32,
    pub to: u32,
}

/// What came of a decision: the events that carried it out, and its lines.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Followed {
    #[serde(default)]
    pub events: Vec<usize>,
    #[serde(default)]
    pub lines: Vec<LineRef>,
}

/// Something the agent said it did, and whether the trace bears it out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub said: String,
    pub support: Support,
    #[serde(default)]
    pub shows: String,
    #[serde(default)]
    pub events: Vec<usize>,
}

/// One stage, as kelve's model finds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundStage {
    pub kind: StageKind,
    pub summary: String,
    pub from: usize,
    pub to: usize,
}

/// One decision, as kelve's model finds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundDecision {
    pub chose: String,
    #[serde(default)]
    pub over: Vec<String>,
    #[serde(default)]
    pub why: String,
    pub why_source: WhySource,
    #[serde(default)]
    pub why_events: Vec<usize>,
    pub kind: DecisionKind,
    pub whose: Whose,
    #[serde(default)]
    pub events: Vec<usize>,
    #[serde(default)]
    pub seen: Vec<Seen>,
    #[serde(default)]
    pub after: Option<usize>,
    #[serde(default)]
    pub followed: Followed,
    #[serde(default)]
    pub account: Option<usize>,
    #[serde(default)]
    pub claims: Vec<Claim>,
    #[serde(default)]
    pub record: Option<i64>,
}

/// What kelve's model found in one request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundRequest {
    pub request: usize,
    #[serde(default)]
    pub stages: Vec<FoundStage>,
    #[serde(default)]
    pub decisions: Vec<FoundDecision>,
}

/// kelve's model's answer to `decisions@2`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    #[serde(default)]
    pub requests: Vec<FoundRequest>,
}

/// The shape of `decisions@2`'s answer, with at most `most` decisions a
/// request.
pub fn found_schema(most: usize) -> Value {
    let events = json!({ "type": "array", "items": { "type": "integer" } });
    let stage = json!({
        "type": "object",
        "properties": {
            "kind": { "type": "string", "enum": names(&StageKind::ALL, StageKind::name) },
            "summary": { "type": "string" },
            "from": { "type": "integer" },
            "to": { "type": "integer" },
        },
        "required": ["kind", "summary", "from", "to"],
    });
    let seen = json!({
        "type": "object",
        "properties": { "text": { "type": "string" }, "events": events },
        "required": ["text", "events"],
    });
    let line = json!({
        "type": "object",
        "properties": {
            "path": { "type": "string" },
            "from": { "type": "integer" },
            "to": { "type": "integer" },
        },
        "required": ["path", "from", "to"],
    });
    let followed = json!({
        "type": "object",
        "properties": { "events": events, "lines": { "type": "array", "items": line } },
        "required": ["events", "lines"],
    });
    let claim = json!({
        "type": "object",
        "properties": {
            "said": { "type": "string" },
            "support": { "type": "string", "enum": ["supported", "unsupported", "contradicted"] },
            "shows": { "type": "string" },
            "events": events,
        },
        "required": ["said", "support", "shows", "events"],
    });
    let decision = json!({
        "type": "object",
        "properties": {
            "chose": { "type": "string" },
            "over": { "type": "array", "items": { "type": "string" } },
            "why": { "type": "string" },
            "whySource": { "type": "string", "enum": ["trace", "account", "none"] },
            "whyEvents": events,
            "kind": { "type": "string", "enum": names(&DecisionKind::ALL, DecisionKind::name) },
            "whose": { "type": "string", "enum": ["own", "person"] },
            "events": events,
            "seen": { "type": "array", "items": seen },
            "after": { "type": "integer" },
            "followed": followed,
            "account": { "type": "integer" },
            "claims": { "type": "array", "items": claim },
            "record": { "type": "integer" },
        },
        "required": ["chose", "over", "why", "whySource", "whyEvents", "kind", "whose", "events", "seen", "followed", "account", "claims"],
    });
    let request = json!({
        "type": "object",
        "properties": {
            "request": { "type": "integer" },
            "stages": { "type": "array", "items": stage },
            "decisions": { "type": "array", "maxItems": most, "items": decision },
        },
        "required": ["request", "stages", "decisions"],
    });
    json!({
        "type": "object",
        "properties": { "requests": { "type": "array", "items": request } },
        "required": ["requests"],
    })
}

/// What a `decisions@2` answer is checked against: what its job gave.
#[derive(Clone, Debug, Default)]
pub struct Given<'a> {
    /// The most decisions a request may have: `MOST_PER_REQUEST`, or
    /// `MOST_PER_SUBAGENT` for a subagent's work.
    pub most: usize,
    /// The requests given, by their number.
    pub requests: &'a [usize],
    /// The events given, numbered.
    pub events: &'a [Numbered],
    /// The change's files, with the lines each added.
    pub changed: &'a [Changed],
    /// How many decisions the agent's account holds; None with no account.
    pub account: Option<usize>,
    /// The records the agent was given, by id.
    pub records: &'a [i64],
}

impl Given<'_> {
    fn has(&self, n: usize) -> bool {
        self.events.iter().any(|e| e.n == n)
    }

    /// An event a reason can be quoted from: the agent's words, its
    /// reasoning, its last message, or the person's message.
    fn says(&self, n: usize) -> bool {
        self.events.iter().any(|e| {
            e.n == n
                && matches!(
                    e.kind,
                    Kind::Words | Kind::Reasoning | Kind::TurnEnd | Kind::Prompt
                )
        })
    }
}

/// kelve's model's answer, read and checked against what it was given:
/// or what to fix, in a sentence it can act on, which goes back to it once.
pub fn read_found(value: &Value, given: &Given<'_>) -> Result<Found, String> {
    let found: Found = serde_json::from_value(value.clone()).map_err(|e| {
        format!("The answer isn't in the shape the job gives: {e}. Answer with requests, each with its stages and decisions.")
    })?;
    let mut problems: Vec<String> = Vec::new();
    let missing = |what: &str, ns: &[usize], problems: &mut Vec<String>| {
        let gone: Vec<String> = ns
            .iter()
            .filter(|n| !given.has(**n))
            .map(|n| n.to_string())
            .collect();
        if !gone.is_empty() {
            problems.push(format!(
                "{what} cites event {}, which isn't in the trace you were given: cite only the numbered events given.",
                gone.join(", ")
            ));
        }
    };
    let mut number = 0;
    let mut accounted: BTreeSet<usize> = BTreeSet::new();
    for r in &found.requests {
        if !given.requests.contains(&r.request) {
            problems.push(format!(
                "Request {} isn't one you were given: answer for requests {} only.",
                r.request,
                given
                    .requests
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        for (i, s) in r.stages.iter().enumerate() {
            let name = format!("Request {}'s stage {}", r.request, i + 1);
            if s.summary.trim().is_empty() || s.summary.chars().count() > LINE {
                problems.push(format!(
                    "{name} needs a summary of one sentence, at most {LINE} characters."
                ));
            }
            if s.from > s.to {
                problems.push(format!(
                    "{name} runs from event {} to {}: give the first, then the last.",
                    s.from, s.to
                ));
            }
            missing(&name, &[s.from, s.to], &mut problems);
        }
        let most = if given.most == 0 {
            MOST_PER_REQUEST
        } else {
            given.most
        };
        if r.decisions.len() > most {
            problems.push(format!(
                "Request {} has {} decisions: give at most {most}, those a person would most want to look at.",
                r.request,
                r.decisions.len()
            ));
        }
        for d in &r.decisions {
            number += 1;
            let name = format!("Decision {number}");
            if d.chose.trim().is_empty() || d.chose.chars().count() > LINE {
                problems.push(format!(
                    "{name} needs chose: what it did, as a sentence, at most {LINE} characters."
                ));
            }
            if d.over.len() > MOST_OVER || d.over.iter().any(|o| o.chars().count() > LINE) {
                problems.push(format!(
                    "{name} names too many other ways, or too long a one: at most {MOST_OVER}, a few words each."
                ));
            }
            if d.why.chars().count() > WHY {
                problems.push(format!(
                    "{name}'s why is longer than {WHY} characters: say it as the agent did, in a sentence or two."
                ));
            }
            match d.why_source {
                WhySource::Trace => {
                    if d.why.trim().is_empty() || d.why_events.is_empty() {
                        problems.push(format!(
                            "{name} says its reason is in the trace: give the reason, and cite the events it was said in, in whyEvents."
                        ));
                    }
                    let unsaid: Vec<String> = d
                        .why_events
                        .iter()
                        .filter(|n| given.has(**n) && !given.says(**n))
                        .map(usize::to_string)
                        .collect();
                    if !unsaid.is_empty() {
                        problems.push(format!(
                            "{name} quotes its reason from event {}, which is a tool call: a reason is quoted from the agent's words, its reasoning or a message.",
                            unsaid.join(", ")
                        ));
                    }
                }
                WhySource::Account => {
                    if given.account.is_none() {
                        problems.push(format!(
                            "{name} says its reason is in the agent's account, but there's no account: say `trace` with the events it was said in, or `none`."
                        ));
                    } else if d.why.trim().is_empty() {
                        problems.push(format!(
                            "{name} says its reason is in the agent's account: give it, as the account says it."
                        ));
                    }
                }
                WhySource::None => {
                    if !d.why.trim().is_empty() {
                        problems.push(format!(
                            "{name} gives a reason the agent never said: leave why empty when whySource is `none`. Never give a reason of your own."
                        ));
                    }
                }
            }
            missing(&format!("{name}'s whyEvents"), &d.why_events, &mut problems);
            if d.events.is_empty() && d.account.is_none_or(|k| k == 0) {
                problems.push(format!(
                    "{name} cites no events: cite the events that show it, or match it to its account's decision when only the account names it."
                ));
            }
            missing(&name, &d.events, &mut problems);
            for s in &d.seen {
                if s.text.trim().is_empty() {
                    problems.push(format!(
                        "{name} has something seen with nothing said of it."
                    ));
                }
                missing(&format!("{name}'s seen"), &s.events, &mut problems);
            }
            if let Some(after) = d.after
                && (after == 0 || after >= number)
            {
                problems.push(format!(
                    "{name} rests on decision {after}: after names an earlier decision in your answer, counting from 1, or is left out."
                ));
            }
            missing(
                &format!("{name}'s followed"),
                &d.followed.events,
                &mut problems,
            );
            for l in &d.followed.lines {
                let lines = Lines {
                    path: l.path.trim_start_matches("./").to_string(),
                    ranges: vec![Range::new(l.from, l.to)],
                };
                problems.extend(crate::debrief::in_change(&lines, &name, given.changed));
            }
            match (d.account.filter(|k| *k > 0), given.account) {
                (Some(k), Some(of)) if k > of => problems.push(format!(
                    "{name} is its account's decision {k}, but the account has {of}: give its number, from 1, or 0 when the account doesn't name it."
                )),
                (Some(_), None) => problems.push(format!(
                    "{name} names a decision in the agent's account, but there's no account: give 0."
                )),
                (Some(k), Some(_)) if !accounted.insert(k) => problems.push(format!(
                    "Two decisions are its account's decision {k}: match each of the account's decisions once."
                )),
                _ => {}
            }
            for c in &d.claims {
                if c.said.trim().is_empty() {
                    problems.push(format!("{name} has a claim that says nothing."));
                }
                if c.support != Support::Supported && c.shows.trim().is_empty() {
                    problems.push(format!(
                        "{name} has a claim the trace doesn't support: say in shows what the trace shows instead."
                    ));
                }
                missing(&format!("{name}'s claim"), &c.events, &mut problems);
            }
            if let Some(r) = d.record
                && !given.records.contains(&r)
            {
                problems.push(format!(
                    "{name} followed record {r}, which isn't one the agent was given: leave record out."
                ));
            }
        }
    }
    problems.dedup();
    if problems.is_empty() {
        Ok(found)
    } else {
        problems.truncate(8);
        Err(format!("Fix the decisions: {}", problems.join(" ")))
    }
}

// ---------------------------------------------------------------- the log, settled

/// A stage, as kelve keeps it: its counts are kelve's, from the trace.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stage {
    pub segment: usize,
    pub kind: StageKind,
    pub summary: String,
    pub from: usize,
    pub to: usize,
    pub calls: u32,
    pub failed: u32,
    /// The subagent whose work it was, in a few words; None for the
    /// session's own.
    #[serde(default)]
    pub by: Option<String>,
}

/// A decision, as kelve keeps it: numbered across the log, checked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    pub number: usize,
    /// The request it's in; None when it's from the account alone.
    pub segment: Option<usize>,
    pub chose: String,
    pub over: Vec<String>,
    pub why: String,
    pub why_source: WhySource,
    pub why_events: Vec<usize>,
    pub kind: DecisionKind,
    pub origin: Origin,
    pub events: Vec<usize>,
    pub seen: Vec<Seen>,
    /// The number of the earlier decision it rests on: for a subagent's,
    /// the decision that started it, where there is one.
    pub after: Option<usize>,
    pub followed: Vec<usize>,
    pub lines: Vec<LineRef>,
    pub checked: Checked,
    pub mismatches: Vec<String>,
    pub record: Option<i64>,
    /// The subagent that made it, in a few words; None for the session's
    /// own.
    #[serde(default)]
    pub by: Option<String>,
    /// What it did, a few plain steps from the events it cites.
    #[serde(default)]
    pub did: Vec<Did>,
}

impl Decision {
    /// Where it sits in its request: its first event.
    pub fn place(&self) -> usize {
        self.events.iter().min().copied().unwrap_or(usize::MAX)
    }
}

/// A piece of work's decision log, settled.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Log {
    pub stages: Vec<Stage>,
    pub decisions: Vec<Decision>,
    /// What it said that the trace doesn't bear out and that's about no one
    /// decision.
    pub mismatches: Vec<String>,
}

fn clean(text: &str, most: usize) -> String {
    crate::text::clip(&crate::redact::redact(one_line(text).trim()), most)
}

fn sorted(mut ns: Vec<usize>) -> Vec<usize> {
    ns.sort_unstable();
    ns.dedup();
    ns
}

/// The rule a decision followed, where the model didn't say one: a rule
/// that held after a tool call among the decision's events (`persona::outcomes`).
/// `calls` is each numbered event's call id (`trace::call_ids`); `held`,
/// each call a rule held after, with the rule.
pub fn follows_held(log: &mut Log, calls: &[Option<String>], held: &[(String, i64)]) {
    for d in log.decisions.iter_mut().filter(|d| d.record.is_none()) {
        d.record = d.events.iter().find_map(|n| {
            let call = calls.get(n.checked_sub(1)?)?.as_deref()?;
            held.iter().find(|(c, _)| c == call).map(|(_, r)| *r)
        });
    }
}

/// A claim kelve's model found unsupported, as one sentence.
fn claim_line(c: &Claim) -> String {
    let said = one_line(c.said.trim().trim_end_matches('.'));
    let said = said
        .strip_prefix("It ")
        .map(|r| format!("it {r}"))
        .unwrap_or(said);
    let shows = one_line(c.shows.trim());
    let shows = if shows.ends_with('.') {
        shows
    } else {
        format!("{shows}.")
    };
    format!("It said {said}. {shows}")
}

/// One answer of kelve's model, and whose work it read: the session's own
/// (None), or a subagent's stretch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    pub found: Found,
    pub by: Option<usize>,
}

/// What kelve's model found in what one hand-over took, with the account
/// the agent gave as it handed that over.
#[derive(Clone, Debug, Default)]
pub struct Taken<'a> {
    pub answers: Vec<Answered>,
    pub account: Option<&'a Account>,
    /// Its requests, by their place in `Reduced::segments`.
    pub segments: Within<usize>,
    /// What's laid out in code alone (`plan`).
    pub in_code: Vec<Part>,
    pub subagents_in_code: Vec<SubPart>,
}

/// The words of a sentence that say what it's about: lowercase, without
/// the small ones.
fn words(text: &str) -> BTreeSet<String> {
    const SMALL: [&str; 24] = [
        "the", "a", "an", "and", "or", "of", "to", "in", "on", "for", "with", "it", "its", "as",
        "by", "at", "from", "into", "than", "that", "this", "is", "be", "not",
    ];
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .map(str::to_lowercase)
        .filter(|w| w.len() > 1 && !SMALL.contains(&w.as_str()))
        .collect()
}

/// How alike two sentences are, by the words they share: 0 to 1.
fn likeness(a: &str, b: &str) -> f64 {
    let (a, b) = (words(a), words(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let shared = a.intersection(&b).count();
    #[allow(clippy::cast_precision_loss)]
    let ratio = shared as f64 / a.len().min(b.len()) as f64;
    ratio
}

/// How alike a decision of the account must be to one found in the trace
/// for kelve to take them as one, where the model didn't say.
const ALIKE: f64 = 0.6;

/// The log from the answers of kelve's model, each checked as it came, and
/// the agent's accounts: for each hand-over's take, in order, the session's
/// own decisions, then its subagents', each hanging under the decision
/// that started it; decisions numbered across the log, `after` made the
/// log's numbers, at most `MOST_IN_REQUEST` a request; each stage's tool
/// calls and failures counted from the trace, and what's laid out in code
/// added as stages; each decision's steps built from its events; a
/// decision the account names given the account's reason when the trace
/// has none, and one the model didn't match to the account matched by its
/// words; every decision of an account left over kept as the account's
/// alone; and what the agent said it ran or read matched against its tool
/// calls. `root` is the folder handed over, to name files from.
pub fn settle(taken: &[Taken<'_>], reduced: &Reduced, root: &str) -> Log {
    let calls: Vec<Call<'_>> = reduced.events.iter().filter_map(call_of).collect();
    let mut log = Log::default();
    for t in taken {
        let account = t.account;
        let mut placed: BTreeSet<usize> = BTreeSet::new();
        let first = log.decisions.len();
        let mut last_segment = t.segments.end.saturating_sub(1).max(t.segments.start);
        // The session's own first, so a subagent's can hang under the
        // decision that started it.
        let mut order: Vec<&Answered> = t.answers.iter().filter(|a| a.by.is_none()).collect();
        order.extend(t.answers.iter().filter(|a| a.by.is_some()));
        for answer in order {
            let stretch = answer.by.and_then(|i| reduced.stretches.get(i));
            let by = stretch.map(|s| {
                if s.description.is_empty() {
                    "A subagent".to_string()
                } else {
                    s.description.clone()
                }
            });
            let base = log.decisions.len();
            // The number each of this answer's decisions was kept as.
            let mut kept_as: Vec<Option<usize>> = Vec::new();
            for r in &answer.found.requests {
                let segment = stretch.map_or(r.request, |s| s.segment);
                last_segment = last_segment.max(segment);
                for st in &r.stages {
                    let within = calls.iter().filter(|c| {
                        c.n >= st.from
                            && c.n <= st.to
                            && reduced.event(c.n).is_some_and(|e| e.by == answer.by)
                    });
                    let (n, failed) =
                        within.fold((0u32, 0u32), |(n, f), c| (n + 1, f + u32::from(c.failed)));
                    log.stages.push(Stage {
                        segment,
                        kind: st.kind,
                        summary: clean(&st.summary, LINE),
                        from: st.from,
                        to: st.to,
                        calls: n,
                        failed,
                        by: by.clone(),
                    });
                }
                for d in &r.decisions {
                    let in_request = log
                        .decisions
                        .iter()
                        .filter(|x| x.segment == Some(segment))
                        .count();
                    if in_request >= MOST_IN_REQUEST {
                        kept_as.push(None);
                        continue;
                    }
                    let k = d.account.filter(|k| *k > 0 && answer.by.is_none());
                    let item = k.and_then(|k| account.and_then(|a| a.decisions.get(k - 1)));
                    if let (Some(k), Some(_)) = (k, item) {
                        placed.insert(k);
                    }
                    let events = sorted(d.events.clone());
                    let followed = sorted(d.followed.events.clone());
                    let mut cited = events.clone();
                    cited.extend(&followed);
                    let after = match d.after {
                        Some(a) => kept_as.get(a.wrapping_sub(1)).copied().flatten(),
                        None => stretch.and_then(|s| {
                            let call = s.call?;
                            log.decisions[first..base]
                                .iter()
                                .filter(|x| x.by.is_none())
                                .find(|x| x.events.contains(&call) || x.followed.contains(&call))
                                .map(|x| x.number)
                        }),
                    };
                    let number = log.decisions.len() + 1;
                    kept_as.push(Some(number));
                    let mut decision = Decision {
                        number,
                        segment: Some(segment),
                        chose: clean(&d.chose, LINE),
                        over: d.over.iter().map(|o| clean(o, LINE)).collect(),
                        why: clean(&d.why, WHY),
                        why_source: d.why_source,
                        why_events: sorted(d.why_events.clone()),
                        kind: d.kind,
                        origin: d.whose.origin(),
                        did: did_of(reduced, &cited, root),
                        events,
                        seen: d
                            .seen
                            .iter()
                            .map(|s| Seen {
                                text: clean(&s.text, LINE),
                                events: sorted(s.events.clone()),
                            })
                            .collect(),
                        after,
                        followed,
                        lines: d.followed.lines.clone(),
                        checked: Checked::TraceOnly,
                        mismatches: d
                            .claims
                            .iter()
                            .filter(|c| c.support == Support::Contradicted)
                            .map(claim_line)
                            .collect(),
                        record: d.record,
                        by: by.clone(),
                    };
                    let said: Vec<String> = d.claims.iter().map(|c| c.said.clone()).collect();
                    for s in &said {
                        add_mismatches(&mut decision, s, &calls);
                    }
                    match item {
                        Some(i) => attach(&mut decision, i, &calls),
                        None => recheck(&mut decision, false),
                    }
                    log.decisions.push(decision);
                }
            }
        }
        if let Some(account) = account {
            // What the model didn't match to the account, matched by its
            // words, the most alike first.
            for (i, item) in account.decisions.iter().enumerate() {
                if placed.contains(&(i + 1)) {
                    continue;
                }
                let best = log.decisions[first..]
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| d.by.is_none() && d.checked == Checked::TraceOnly)
                    .map(|(j, d)| (j, likeness(&d.chose, &item.chose)))
                    .filter(|(_, l)| *l >= ALIKE)
                    .max_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((j, _)) = best {
                    attach(&mut log.decisions[first + j], item, &calls);
                    placed.insert(i + 1);
                }
            }
            for (i, item) in account.decisions.iter().enumerate() {
                if placed.contains(&(i + 1)) {
                    continue;
                }
                let number = log.decisions.len() + 1;
                let mut d = from_account_item(item, number);
                d.segment = Some(last_segment);
                d.mismatches = mismatches(&item.why, &calls);
                if !d.mismatches.is_empty() {
                    d.checked = Checked::Contradicted;
                }
                log.decisions.push(d);
            }
            // What it said it ran to check: on its decisions about checking,
            // when it has any; else on the log.
            let wrong = mismatches(&account.checks, &calls);
            if !wrong.is_empty() {
                let mut on_checks = false;
                for d in log.decisions[first..]
                    .iter_mut()
                    .filter(|d| d.kind == DecisionKind::Check && d.by.is_none())
                {
                    on_checks = true;
                    for m in &wrong {
                        if !d.mismatches.contains(m) {
                            d.mismatches.push(m.clone());
                        }
                    }
                    d.checked = Checked::Contradicted;
                }
                if !on_checks {
                    for m in wrong {
                        if !log.mismatches.contains(&m) {
                            log.mismatches.push(m);
                        }
                    }
                }
            }
        }
        // What's laid out in code alone.
        for p in &t.in_code {
            log.stages
                .extend(code_stages(reduced, (p.from, p.to), None, root));
        }
        for p in &t.subagents_in_code {
            log.stages
                .extend(code_stages(reduced, (p.from, p.to), Some(p.stretch), root));
        }
    }
    log
}

/// What the agent said, matched against its tool calls, added to a
/// decision's mismatches.
fn add_mismatches(d: &mut Decision, said: &str, calls: &[Call<'_>]) {
    for m in mismatches(said, calls) {
        if !d.mismatches.contains(&m) {
            d.mismatches.push(m);
        }
    }
}

/// Whether the account and the trace agree on a decision, from what it
/// holds.
fn recheck(d: &mut Decision, in_account: bool) {
    d.checked = Checked::of(in_account, !d.events.is_empty(), !d.mismatches.is_empty());
}

/// A decision the account names: the account's reason when the trace gave
/// none, what it said matched against its tool calls, and checked as both.
fn attach(d: &mut Decision, item: &AccountDecision, calls: &[Call<'_>]) {
    let why = clean(&item.why, WHY);
    if (d.why.is_empty() || d.why_source == WhySource::None) && !why.is_empty() {
        d.why = why;
        d.why_source = WhySource::Account;
        d.why_events = Vec::new();
    }
    for o in &item.over {
        let o = clean(o, LINE);
        if d.over.len() < MOST_OVER && !o.is_empty() && !d.over.contains(&o) {
            d.over.push(o);
        }
    }
    add_mismatches(d, &item.why, calls);
    recheck(d, true);
}

/// One of the person's requests, as a log keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub segment: usize,
    pub said: Option<String>,
    pub at: Option<i64>,
}

/// What a log keeps of the work beside its stages and decisions: its
/// requests, what the agent said that the trace doesn't bear out about no
/// one decision, its tool calls and failures, how long it took, whether it
/// was read from a trace, and how many of its oldest requests were laid
/// out as stages only.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Facts {
    pub requests: Vec<Request>,
    pub mismatches: Vec<String>,
    pub calls: u32,
    pub failed: u32,
    pub took: i64,
    pub traced: bool,
    pub older: usize,
}

impl Facts {
    /// A reduced trace's facts: its requests, its calls, how long it took
    /// (`times`, the trace's first and last event).
    pub fn of(reduced: &Reduced, times: Option<(i64, i64)>) -> Facts {
        let times_of = request_times(reduced);
        let calls: Vec<Call<'_>> = reduced.events.iter().filter_map(call_of).collect();
        Facts {
            requests: reduced
                .segments
                .iter()
                .enumerate()
                .map(|(i, s)| Request {
                    segment: i,
                    said: s.request.clone(),
                    at: times_of.get(i).copied().flatten(),
                })
                .collect(),
            mismatches: Vec::new(),
            calls: u32::try_from(calls.len()).unwrap_or(u32::MAX),
            failed: u32::try_from(calls.iter().filter(|c| c.failed).count()).unwrap_or(u32::MAX),
            took: times.map_or(0, |(a, b)| b - a),
            traced: !reduced.events.is_empty(),
            older: 0,
        }
    }
}

/// The first and last time among a trace's events.
pub fn span_of(events: &[crate::trace::Event]) -> Option<(i64, i64)> {
    let at: Vec<i64> = events.iter().filter_map(|e| e.at).collect();
    Some((*at.iter().min()?, *at.iter().max()?))
}

fn from_account_item(item: &AccountDecision, number: usize) -> Decision {
    let why = clean(&item.why, WHY);
    Decision {
        number,
        segment: None,
        chose: clean(&item.chose, LINE),
        over: item.over.iter().map(|o| clean(o, LINE)).collect(),
        why_source: if why.is_empty() {
            WhySource::None
        } else {
            WhySource::Account
        },
        why,
        why_events: Vec::new(),
        kind: item.kind.unwrap_or(DecisionKind::Approach),
        origin: Origin::Own,
        events: Vec::new(),
        seen: Vec::new(),
        after: None,
        followed: Vec::new(),
        lines: Vec::new(),
        checked: Checked::AccountOnly,
        mismatches: Vec::new(),
        record: None,
        by: None,
        did: Vec::new(),
    }
}

/// The log when there's no trace at all, no log and no transcript: the
/// account alone, every decision `account_only`, nothing checked against
/// what isn't there.
pub fn from_account(account: &Account) -> Log {
    Log {
        stages: Vec::new(),
        decisions: account
            .decisions
            .iter()
            .enumerate()
            .map(|(i, item)| from_account_item(item, i + 1))
            .collect(),
        mismatches: Vec::new(),
    }
}

// ---------------------------------------------------------------- questions_from_log@2

/// One question written from a log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub decision: usize,
    pub question: String,
    pub worth: Worth,
}

/// `questions_from_log@2`'s answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Questions {
    #[serde(default)]
    pub questions: Vec<Asked>,
}

/// The shape of `questions_from_log@2`'s answer.
pub fn questions_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "questions": {
                "type": "array",
                "maxItems": MOST_QUESTIONS,
                "items": {
                    "type": "object",
                    "properties": {
                        "decision": { "type": "integer" },
                        "question": { "type": "string" },
                        "worth": { "type": "string", "enum": ["corrected", "either_way", "recurs", "unsaid"] },
                    },
                    "required": ["decision", "question", "worth"],
                },
            },
        },
        "required": ["questions"],
    })
}

/// A decision as the questions are checked against it: its number, and
/// whether the person already corrected it on the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Askable {
    pub number: usize,
    pub corrected: bool,
}

/// The questions, read and checked against the log: or what to fix.
pub fn read_questions(value: &Value, decisions: &[Askable]) -> Result<Questions, String> {
    let q: Questions = serde_json::from_value(value.clone()).map_err(|e| {
        format!("The answer isn't in the shape the job gives: {e}. Answer with questions.")
    })?;
    let mut problems = Vec::new();
    if q.questions.len() > MOST_QUESTIONS {
        problems.push(format!(
            "There are {} questions: give at most {MOST_QUESTIONS}, the most worth asking first.",
            q.questions.len()
        ));
    }
    let mut about: BTreeSet<usize> = BTreeSet::new();
    for (i, a) in q.questions.iter().enumerate() {
        let name = format!("Question {}", i + 1);
        match decisions.iter().find(|d| d.number == a.decision) {
            None => problems.push(format!(
                "{name} is about decision {}, which isn't in the log: name one of its decisions by its number.",
                a.decision
            )),
            Some(d) if d.corrected => problems.push(format!(
                "{name} is about decision {}, which the person already corrected on the log: never ask about one they corrected.",
                a.decision
            )),
            Some(_) => {}
        }
        if !about.insert(a.decision) {
            problems.push(format!(
                "Two questions are about decision {}: ask about each decision once.",
                a.decision
            ));
        }
        let text = a.question.trim();
        let count = text.split_whitespace().count();
        if text.is_empty() || !text.ends_with('?') || text.matches('?').count() > 1 {
            problems.push(format!(
                "{name} must be one question, ending with a question mark."
            ));
        }
        if count > QUESTION_WORDS || text.chars().count() > QUESTION {
            problems.push(format!(
                "{name} has {count} words: ask it in at most {QUESTION_WORDS}, with no preamble and without saying the decision again, as the page shows it."
            ));
        }
    }
    if problems.is_empty() {
        Ok(q)
    } else {
        Err(format!("Fix the questions: {}", problems.join(" ")))
    }
}

/// A log as kelve's model reads it, to write questions from: each request,
/// its stages, and its decisions, numbered, with the person's call.
pub fn log_text(
    requests: &[(usize, Option<String>)],
    log: &Log,
    calls: &[(usize, Option<&str>)],
) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut segments: Vec<Option<usize>> = requests.iter().map(|(s, _)| Some(*s)).collect();
    if log.decisions.iter().any(|d| d.segment.is_none()) {
        segments.push(None);
    }
    for segment in segments {
        match segment {
            Some(s) => {
                let said = requests
                    .iter()
                    .find(|(n, _)| *n == s)
                    .and_then(|(_, r)| r.as_deref())
                    .unwrap_or("(what came before the person's first request)");
                out.push(format!("Request {s}: “{}”", one_line(said)));
            }
            None => out.push("From its account alone, with no trace:".into()),
        }
        for st in log.stages.iter().filter(|st| Some(st.segment) == segment) {
            out.push(format!(
                "  Stage, {}: {} ({} tool calls, {} failed)",
                st.kind.name(),
                st.summary,
                st.calls,
                st.failed
            ));
        }
        for d in log.decisions.iter().filter(|d| d.segment == segment) {
            let mut item = format!(
                "  Decision {}: {} (kind: {}; whose: {})",
                d.number,
                d.chose,
                d.kind.name(),
                match d.origin {
                    Origin::Own => "its own call",
                    Origin::Said => "the person told it",
                    Origin::Edit => "the person's edit",
                }
            );
            if let Some(by) = &d.by {
                item.push_str(&format!("\n    Made by a subagent: {by}"));
            }
            if !d.over.is_empty() {
                item.push_str(&format!("\n    Over: {}", d.over.join("; ")));
            }
            if !d.did.is_empty() {
                let did: Vec<String> = d
                    .did
                    .iter()
                    .map(|x| {
                        if x.failed {
                            format!("{} (failed)", x.what)
                        } else {
                            x.what.clone()
                        }
                    })
                    .collect();
                item.push_str(&format!("\n    What it did: {}", did.join("; ")));
            }
            item.push_str(&match d.why_source {
                WhySource::Trace => format!("\n    Why, said at the time: {}", d.why),
                WhySource::Account => format!("\n    Why, said afterwards: {}", d.why),
                WhySource::None => "\n    Why: never said.".to_string(),
            });
            for s in &d.seen {
                item.push_str(&format!("\n    It had seen: {}", s.text));
            }
            if let Some(a) = d.after {
                item.push_str(&format!("\n    Rests on decision {a}."));
            }
            item.push_str(&format!("\n    Its account: {}", d.checked.name()));
            for m in &d.mismatches {
                item.push_str(&format!("\n    {m}"));
            }
            if let Some((_, call)) = calls.iter().find(|(n, _)| *n == d.number) {
                item.push_str(&match call {
                    Some(words) => format!("\n    The person corrected it: “{}”", one_line(words)),
                    None => "\n    The person said it was right.".to_string(),
                });
            }
            out.push(item);
        }
    }
    for m in &log.mismatches {
        out.push(m.clone());
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::{Ended, Event, Trace};

    #[test]
    fn a_rule_that_held_is_the_one_a_decision_followed_when_the_model_didnt_say() {
        let item = AccountDecision {
            chose: "Return the parse error".into(),
            over: Vec::new(),
            why: String::new(),
            kind: None,
        };
        let mut a = from_account_item(&item, 1);
        a.events = vec![2, 3];
        let mut b = from_account_item(&item, 2);
        b.events = vec![4];
        b.record = Some(7);
        let mut c = from_account_item(&item, 3);
        c.events = vec![5];
        let mut log = Log {
            decisions: vec![a, b, c],
            ..Log::default()
        };
        let trace = Trace {
            subagents: Vec::new(),
            events: vec![
                Event::said(Kind::Prompt, None, "Parse the amount"),
                Event {
                    kind: Some(Kind::Tool),
                    call: Some("t1".into()),
                    tool: Some("Read".into()),
                    ..Event::default()
                },
                Event {
                    kind: Some(Kind::Tool),
                    call: Some("t2".into()),
                    tool: Some("Edit".into()),
                    ..Event::default()
                },
                Event {
                    kind: Some(Kind::Tool),
                    call: Some("t3".into()),
                    tool: Some("Edit".into()),
                    ..Event::default()
                },
                Event {
                    kind: Some(Kind::Tool),
                    call: Some("t4".into()),
                    tool: Some("Edit".into()),
                    ..Event::default()
                },
            ],
        };
        let calls = crate::trace::call_ids(&crate::trace::reduce(&trace));
        assert_eq!(calls[0], None);
        assert_eq!(calls[2].as_deref(), Some("t2"));
        follows_held(&mut log, &calls, &[("t2".into(), 9), ("t3".into(), 11)]);
        // Its event's call held rule 9; the model's own say stands; one
        // whose calls held nothing follows nothing.
        let records: Vec<Option<i64>> = log.decisions.iter().map(|d| d.record).collect();
        assert_eq!(records, [Some(9), Some(7), None]);
    }

    fn n(n: usize, kind: Kind, line: &str) -> Numbered {
        Numbered::new(n, kind, line)
    }

    /// Numbered events as one request's reduced trace.
    fn reduced_of(events: Vec<Numbered>) -> Reduced {
        Reduced {
            segments: vec![
                crate::trace::Segment {
                    request: None,
                    at: None,
                    from: 0,
                    to: 0,
                    group: 0,
                },
                crate::trace::Segment {
                    request: Some("Add a CSV export".into()),
                    at: None,
                    from: 0,
                    to: events.len(),
                    group: 0,
                },
            ],
            events,
            stretches: Vec::new(),
        }
    }

    /// The session's own answers, with an account, for request 1.
    fn taken(found: Vec<Found>, account: Option<&Account>) -> Taken<'_> {
        Taken {
            answers: found
                .into_iter()
                .map(|found| Answered { found, by: None })
                .collect(),
            account,
            segments: 0..2,
            in_code: Vec::new(),
            subagents_in_code: Vec::new(),
        }
    }

    fn events() -> Vec<Numbered> {
        vec![
            n(1, Kind::Prompt, "Person: Add a CSV export"),
            n(
                2,
                Kind::Tool,
                "Tool Read: /w/src/routes.rs → ok, 1,200 characters",
            ),
            n(
                3,
                Kind::Words,
                "Agent: The list is paged, so the export belongs on the server.",
            ),
            n(4, Kind::Tool, "Tool Edit: /w/src/export.rs → ok"),
            n(
                5,
                Kind::Tool,
                "Tool Bash: cargo build → failed, 2,000 characters: error",
            ),
            n(6, Kind::Tool, "Tool Bash: cargo build → ok, 10 characters"),
            n(7, Kind::TurnEnd, "Turn ends. Agent's last message: Done."),
        ]
    }

    fn changed() -> Vec<Changed> {
        vec![Changed {
            path: "src/export.rs".into(),
            ranges: vec![Range::new(1, 104)],
        }]
    }

    fn decision() -> Value {
        json!({
            "chose": "Built the CSV on the server, in Rust",
            "over": ["Built it in the browser"],
            "why": "The list is paged, so the export belongs on the server.",
            "whySource": "trace",
            "whyEvents": [3],
            "kind": "approach",
            "whose": "own",
            "events": [3, 4],
            "seen": [{ "text": "The routes, where the list is paged", "events": [2] }],
            "followed": { "events": [4], "lines": [{ "path": "src/export.rs", "from": 1, "to": 30 }] },
            "claims": [],
        })
    }

    fn answer(decisions: Vec<Value>) -> Value {
        json!({ "requests": [{
            "request": 1,
            "stages": [
                { "kind": "looked", "summary": "Read the routes", "from": 1, "to": 3 },
                { "kind": "tried", "summary": "Wrote `export.rs`; `cargo build` failed once, then passed", "from": 4, "to": 6 },
            ],
            "decisions": decisions,
        }]})
    }

    fn given<'a>(events: &'a [Numbered], changed: &'a [Changed]) -> Given<'a> {
        Given {
            most: MOST_PER_REQUEST,
            requests: &[1],
            events,
            changed,
            account: Some(2),
            records: &[],
        }
    }

    #[test]
    fn a_found_answer_citing_only_what_was_given_is_taken() {
        let (e, c) = (events(), changed());
        let found = read_found(&answer(vec![decision()]), &given(&e, &c)).unwrap();
        assert_eq!(found.requests[0].decisions.len(), 1);
    }

    #[test]
    fn a_cited_event_that_doesnt_exist_goes_back() {
        let (e, c) = (events(), changed());
        let mut d = decision();
        d["events"] = json!([3, 40]);
        let why = read_found(&answer(vec![d]), &given(&e, &c)).unwrap_err();
        assert!(
            why.contains("Decision 1 cites event 40, which isn't in the trace"),
            "{why}"
        );
        let mut d = decision();
        d["seen"][0]["events"] = json!([99]);
        let why = read_found(&answer(vec![d]), &given(&e, &c)).unwrap_err();
        assert!(why.contains("Decision 1's seen cites event 99"), "{why}");
    }

    #[test]
    fn a_line_not_in_the_change_goes_back() {
        let (e, c) = (events(), changed());
        let mut d = decision();
        d["followed"]["lines"] = json!([{ "path": "src/other.rs", "from": 1, "to": 2 }]);
        let why = read_found(&answer(vec![d]), &given(&e, &c)).unwrap_err();
        assert!(
            why.contains("src/other.rs, which this change didn't touch"),
            "{why}"
        );
        let mut d = decision();
        d["followed"]["lines"] = json!([{ "path": "src/export.rs", "from": 300, "to": 310 }]);
        let why = read_found(&answer(vec![d]), &given(&e, &c)).unwrap_err();
        assert!(
            why.contains("which this change didn't add or change"),
            "{why}"
        );
    }

    #[test]
    fn a_reason_is_never_made_up_and_is_quoted_from_what_was_said() {
        let (e, c) = (events(), changed());
        let mut d = decision();
        d["whySource"] = json!("none");
        let why = read_found(&answer(vec![d]), &given(&e, &c)).unwrap_err();
        assert!(why.contains("a reason the agent never said"), "{why}");
        let mut d = decision();
        d["whyEvents"] = json!([4]);
        let why = read_found(&answer(vec![d]), &given(&e, &c)).unwrap_err();
        assert!(why.contains("which is a tool call"), "{why}");
        let mut d = decision();
        d["whySource"] = json!("account");
        let none = Given {
            account: None,
            ..given(&e, &c)
        };
        let why = read_found(&answer(vec![d]), &none).unwrap_err();
        assert!(why.contains("there's no account"), "{why}");
    }

    #[test]
    fn too_many_decisions_and_requests_not_given_go_back() {
        let (e, c) = (events(), changed());
        let why = read_found(&answer(vec![decision(); 6]), &given(&e, &c)).unwrap_err();
        assert!(why.contains("give at most 5"), "{why}");
        let mut a = answer(vec![decision()]);
        a["requests"][0]["request"] = json!(4);
        let why = read_found(&a, &given(&e, &c)).unwrap_err();
        assert!(why.contains("Request 4 isn't one you were given"), "{why}");
    }

    #[test]
    fn claimed_tests_with_none_in_the_trace_are_a_mismatch() {
        let e = events();
        let calls: Vec<Call<'_>> = e.iter().filter_map(call_of).collect();
        assert_eq!(
            mismatches("I wrote two tests and ran the tests.", &calls),
            vec!["It said it ran the tests. The trace shows no test command: only `cargo build`."]
        );
        assert!(mismatches("I didn't run the tests.", &calls).is_empty());
        assert_eq!(
            mismatches("I ran `cargo fmt` and read `src/routes.rs`.", &calls),
            vec!["It said it ran `cargo fmt`. The trace shows no such command."]
        );
        assert_eq!(
            mismatches("I read store.rs first.", &calls),
            vec!["It said it read `store.rs`. The trace shows nothing that read it."]
        );
        let with_tests = [n(
            1,
            Kind::Tool,
            "Tool Bash: cargo test -p server → failed, 9 characters",
        )];
        let calls: Vec<Call<'_>> = with_tests.iter().filter_map(call_of).collect();
        assert_eq!(
            mismatches("The tests pass.", &calls),
            vec!["It said the tests pass. The last test command in the trace failed."]
        );
        let passing = [n(1, Kind::Tool, "Tool Bash: bun run test → ok")];
        let calls: Vec<Call<'_>> = passing.iter().filter_map(call_of).collect();
        assert!(mismatches("Ran the tests; all pass.", &calls).is_empty());
    }

    #[test]
    fn each_checked_value_comes_from_the_account_and_the_trace() {
        assert_eq!(Checked::of(true, true, false), Checked::Agree);
        assert_eq!(Checked::of(true, false, false), Checked::AccountOnly);
        assert_eq!(Checked::of(false, true, false), Checked::TraceOnly);
        assert_eq!(Checked::of(true, true, true), Checked::Contradicted);
        for c in [
            Checked::Agree,
            Checked::AccountOnly,
            Checked::TraceOnly,
            Checked::Contradicted,
        ] {
            assert_eq!(Checked::parse(c.name()), Some(c));
        }

        let e = events();
        let account = Account {
            decisions: vec![
                AccountDecision {
                    chose: "Built it on the server".into(),
                    over: vec![],
                    why: "Pages of 50.".into(),
                    kind: Some(DecisionKind::Approach),
                },
                AccountDecision {
                    chose: "Tested the export in Rust".into(),
                    over: vec![],
                    why: "The button is only a link.".into(),
                    kind: Some(DecisionKind::Check),
                },
            ],
            checks: "I ran the tests.".into(),
        };
        let mut agreed = decision();
        agreed["account"] = json!(1);
        let traced = json!({
            "chose": "Kept amounts in pence", "over": [], "why": "", "whySource": "none", "whyEvents": [],
            "kind": "assumption", "whose": "own", "events": [4], "seen": [], "followed": { "events": [], "lines": [] },
            "claims": [{ "said": "It kept pence", "support": "contradicted", "shows": "The trace shows it divided by 100", "events": [4] }],
        });
        let found: Found = serde_json::from_value(answer(vec![agreed, traced])).unwrap();
        let reduced = reduced_of(e);
        let log = settle(&[taken(vec![found], Some(&account))], &reduced, "/w");
        let checked: Vec<Checked> = log.decisions.iter().map(|d| d.checked).collect();
        assert_eq!(
            checked,
            vec![Checked::Agree, Checked::Contradicted, Checked::Contradicted]
        );
        assert_eq!(
            log.decisions[1].mismatches,
            vec!["It said it kept pence. The trace shows it divided by 100."]
        );
        // The account's second decision, not placed by the model: its own,
        // and contradicted by what it said it ran to check.
        let last = &log.decisions[2];
        assert_eq!(last.chose, "Tested the export in Rust");
        assert_eq!(last.why_source, WhySource::Account);
        assert_eq!(
            last.mismatches,
            vec!["It said it ran the tests. The trace shows no test command: only `cargo build`."]
        );
        assert!(log.mismatches.is_empty(), "on the decision about checking");
        // A stage's calls and failures are counted from the trace.
        assert_eq!((log.stages[1].calls, log.stages[1].failed), (3, 1));
        // With no trace, the account alone.
        let alone = from_account(&account);
        assert!(
            alone
                .decisions
                .iter()
                .all(|d| d.checked == Checked::AccountOnly)
        );
        assert!(alone.decisions.iter().all(|d| d.segment.is_none()));
    }

    #[test]
    fn a_long_trace_is_read_a_request_at_a_time_and_a_long_request_in_parts() {
        let mut t = Trace::default();
        for r in 0..3 {
            t.events.push(Event::said(
                Kind::Prompt,
                Some(r * 100),
                &format!("Request {r}"),
            ));
            for i in 0..20 {
                t.events.push(Event {
                    kind: Some(Kind::Tool),
                    at: Some(r * 100 + i + 1),
                    tool: Some("Bash".into()),
                    input: Some(format!(r#"{{"command":"echo {}"}}"#, "x".repeat(80))),
                    ended: Some(Ended::Ok),
                    ..Event::default()
                });
            }
        }
        let reduced = crate::trace::reduce(&t);
        assert_eq!(reduced.segments.len(), 3);
        let whole: usize = reduced.events.iter().map(line_size).sum();
        // Room for everything: one piece.
        assert_eq!(pieces(&reduced, whole).len(), 1);
        // Room for one request at a time: a piece each.
        let one: usize = reduced.events[0..21].iter().map(line_size).sum();
        let ps = pieces(&reduced, one);
        assert_eq!(ps.len(), 3, "{ps:?}");
        assert!(ps.iter().all(|p| p.len() == 1));
        assert_eq!(
            ps[1][0],
            Part {
                segment: 1,
                from: 21,
                to: 42
            }
        );
        // Less: each request in parts, every event in exactly one.
        let ps = pieces(&reduced, one / 2);
        assert!(ps.len() >= 6);
        let covered: Vec<usize> = ps.iter().flatten().flat_map(|p| p.from..p.to).collect();
        assert_eq!(covered, (0..reduced.events.len()).collect::<Vec<_>>());
        assert!(part_text(&reduced, &ps[0][0]).starts_with("[1] Person: Request 0"));
        assert_eq!(request_times(&reduced), vec![Some(0), Some(100), Some(200)]);
    }

    #[test]
    fn questions_are_never_about_a_corrected_decision_and_name_one_that_exists() {
        let log = [
            Askable {
                number: 1,
                corrected: false,
            },
            Askable {
                number: 2,
                corrected: true,
            },
        ];
        let ok = json!({ "questions": [{ "decision": 1, "question": "Would you have given csv a version of its own?", "worth": "either_way" }] });
        assert_eq!(read_questions(&ok, &log).unwrap().questions.len(), 1);
        let corrected = json!({ "questions": [{ "decision": 2, "question": "Why ISO?", "worth": "corrected" }] });
        let why = read_questions(&corrected, &log).unwrap_err();
        assert!(why.contains("already corrected"), "{why}");
        let missing =
            json!({ "questions": [{ "decision": 9, "question": "Why?", "worth": "recurs" }] });
        assert!(
            read_questions(&missing, &log)
                .unwrap_err()
                .contains("isn't in the log")
        );
        let four = json!({ "questions": [
            { "decision": 1, "question": "A?", "worth": "recurs" },
            { "decision": 1, "question": "B?", "worth": "recurs" },
            { "decision": 1, "question": "C?", "worth": "recurs" },
            { "decision": 1, "question": "D?", "worth": "recurs" },
        ] });
        let why = read_questions(&four, &log).unwrap_err();
        assert!(
            why.contains("at most 3") && why.contains("each decision once"),
            "{why}"
        );
    }

    #[test]
    fn the_account_is_checked_for_its_shape() {
        let ok = json!({ "decisions": [{ "chose": "Streamed it", "over": ["Collected it all"], "why": "Big lists.", "kind": "approach" }], "checks": "I ran `cargo test`." });
        let a = read_account(&ok).unwrap();
        assert!(account_text(&a).starts_with("1. Chose: Streamed it\n   Over: Collected it all"));
        let blank = json!({ "decisions": [{ "chose": " ", "over": [], "why": "", "kind": "scope" }], "checks": "" });
        assert!(read_account(&blank).unwrap_err().contains("has no chose"));
        assert!(read_account(&json!({ "decisions": "no" })).is_err());
    }

    #[test]
    fn kinds_read_back_as_they_are_kept() {
        for k in StageKind::ALL {
            assert_eq!(StageKind::parse(k.name()), Some(k));
        }
        for k in DecisionKind::ALL {
            assert_eq!(DecisionKind::parse(k.name()), Some(k));
        }
        for w in [
            Worth::Corrected,
            Worth::EitherWay,
            Worth::Recurs,
            Worth::Unsaid,
        ] {
            assert_eq!(Worth::parse(w.name()), Some(w));
        }
        assert_eq!(WhySource::parse("account"), Some(WhySource::Account));
    }

    /// A long trace of several requests, each a prompt and some tool calls.
    fn long_trace(requests: usize, calls: usize) -> Reduced {
        let mut t = Trace::default();
        for r in 0..requests {
            let at = i64::try_from(r).unwrap() * 1_000;
            t.events.push(Event::said(
                Kind::Prompt,
                Some(at),
                &format!("Request {r}: change part {r} of the export"),
            ));
            for i in 0..calls {
                t.events.push(Event {
                    kind: Some(Kind::Tool),
                    at: Some(at + 1 + i64::try_from(i).unwrap()),
                    call: Some(format!("c{r}-{i}")),
                    tool: Some("Bash".into()),
                    input: Some(format!(
                        r#"{{"command":"cargo test part_{r}_{i} {}"}}"#,
                        "x".repeat(200)
                    )),
                    ended: Some(Ended::Ok),
                    ..Event::default()
                });
            }
        }
        crate::trace::reduce(&t)
    }

    #[test]
    fn a_decision_the_account_names_carries_its_reason_across_a_long_trace() {
        // Reproduces what was seen: an account of five decisions against a
        // trace found in three pieces. The model's answers left `account`
        // out, as a field it needn't give, so every decision it found came
        // back `trace_only` and the account's own were added again at the
        // end as `account_only`.
        let reduced = long_trace(6, 30);
        let ps = pieces(&reduced, 12_000);
        assert!(ps.len() >= 3, "{}", ps.len());
        let account = Account {
            decisions: (0..5)
                .map(|k| AccountDecision {
                    chose: format!("Kept part {k} of the export streaming row by row"),
                    over: vec!["Collected it all first".into()],
                    why: format!("Part {k} can be large."),
                    kind: Some(DecisionKind::Approach),
                })
                .collect(),
            checks: String::new(),
        };
        let answers: Vec<Answered> = ps
            .iter()
            .enumerate()
            .map(|(p, piece)| {
                let requests: Vec<FoundRequest> = piece
                    .iter()
                    .map(|part| {
                        let first = reduced.events[part.from].n;
                        let k = part.segment.min(4);
                        FoundRequest {
                            request: part.segment,
                            stages: Vec::new(),
                            decisions: if part.segment < 5
                                && p == ps
                                    .iter()
                                    .position(|x| x.iter().any(|y| y.segment == part.segment))
                                    .unwrap()
                            {
                                vec![FoundDecision {
                                    chose: format!("Streamed part {k} of the export row by row"),
                                    over: Vec::new(),
                                    why: String::new(),
                                    why_source: WhySource::None,
                                    why_events: Vec::new(),
                                    kind: DecisionKind::Approach,
                                    whose: Whose::Own,
                                    events: vec![first + 1],
                                    seen: Vec::new(),
                                    after: None,
                                    followed: Followed::default(),
                                    // The first piece names it; the others
                                    // leave it out, as the model did.
                                    account: (p == 0).then_some(k + 1),
                                    claims: Vec::new(),
                                    record: None,
                                }]
                            } else {
                                Vec::new()
                            },
                        }
                    })
                    .collect();
                Answered {
                    found: Found { requests },
                    by: None,
                }
            })
            .collect();
        let taken = Taken {
            answers,
            account: Some(&account),
            segments: 0..reduced.segments.len(),
            in_code: Vec::new(),
            subagents_in_code: Vec::new(),
        };
        let log = settle(&[taken], &reduced, "/w");
        assert_eq!(log.decisions.len(), 5, "each once: {:#?}", log.decisions);
        for d in &log.decisions {
            assert_eq!(d.checked, Checked::Agree, "{}", d.chose);
            assert_eq!(d.why_source, WhySource::Account, "{}", d.chose);
            assert!(d.why.starts_with("Part "), "{}", d.why);
            assert_eq!(d.over, ["Collected it all first"]);
        }
        // `account` is now asked for every time: 0 when the account doesn't
        // name it.
        let schema = found_schema(MOST_PER_REQUEST);
        let required = schema["properties"]["requests"]["items"]["properties"]["decisions"]["items"]["required"].to_string();
        assert!(required.contains("\"account\""), "{required}");
    }

    #[test]
    fn one_hand_over_costs_at_most_two_pieces_and_the_rest_is_laid_out_in_code() {
        let reduced = long_trace(12, 30);
        let plan = plan(&reduced, 0..reduced.segments.len(), 12_000);
        assert_eq!(plan.pieces.len(), MOST_PIECES);
        assert!(plan.older > 0);
        let read: BTreeSet<usize> = plan.pieces.iter().flatten().map(|p| p.segment).collect();
        assert!(read.contains(&11), "the newest requests are read");
        assert!(!read.contains(&0));
        // What isn't read is laid out as stages, in code, with no model.
        let stages = code_stages(
            &reduced,
            (plan.in_code[0].from, plan.in_code[0].to),
            None,
            "/w",
        );
        assert!(!stages.is_empty());
        assert_eq!(stages[0].kind, StageKind::Checked);
        assert!(
            stages[0].summary.starts_with("Ran `cargo test part_0_0"),
            "{}",
            stages[0].summary
        );
        // A short trace is one piece.
        let short = long_trace(2, 3);
        let p = super::plan(&short, 0..short.segments.len(), 60_000);
        assert_eq!((p.pieces.len(), p.older), (1, 0));
    }

    #[test]
    fn what_a_decision_did_is_a_few_plain_steps_built_from_its_events() {
        let events = vec![
            n(1, Kind::Tool, "Tool Read: /w/src/a.rs → ok, 10 characters"),
            n(2, Kind::Tool, "Tool Read: /w/src/b.rs → ok, 10 characters"),
            n(3, Kind::Tool, "Tool Read: /w/src/c.rs → ok, 10 characters"),
            n(
                4,
                Kind::Tool,
                "Tool Grep: regex (path=/w/src) → ok, 10 characters",
            ),
            n(
                5,
                Kind::Tool,
                "Tool Edit: /w/src/lib.rs (old_string=a, new_string=b) → ok",
            ),
            n(
                6,
                Kind::Tool,
                "Tool Bash: cargo test --all → failed, 9 characters: error",
            ),
            n(7, Kind::Words, "Agent: Done."),
            n(8, Kind::Tool, "Tool mcp__kelve__hand_over: x → ok"),
        ];
        let reduced = reduced_of(events);
        let did = did_of(&reduced, &[6, 1, 2, 3, 4, 5, 7, 8], "/w");
        let said: Vec<(&str, bool)> = did.iter().map(|d| (d.what.as_str(), d.failed)).collect();
        assert_eq!(
            said,
            [
                ("Read 3 files", false),
                ("Searched for `regex`", false),
                ("Edited `src/lib.rs`", false),
                ("Ran `cargo test --all`", true),
                ("Used `hand_over`", false),
            ]
        );
        assert!(did_of(&reduced, &[7], "/w").is_empty());
    }

    #[test]
    fn a_question_is_short_and_open() {
        let log = [Askable {
            number: 1,
            corrected: false,
        }];
        let long = json!({ "questions": [{ "decision": 1, "question": "The other crates take their version from the workspace, so would you have given csv a version of its own here?", "worth": "either_way" }] });
        let why = read_questions(&long, &log).unwrap_err();
        assert!(why.contains("at most 15"), "{why}");
        let two = json!({ "questions": [{ "decision": 1, "question": "Why? And when?", "worth": "either_way" }] });
        assert!(read_questions(&two, &log).is_err());
        let ok = json!({ "questions": [{ "decision": 1, "question": "When would you give a crate its own version?", "worth": "either_way" }] });
        assert!(read_questions(&ok, &log).is_ok());
    }
}
