//! Making lines from a person's flow: kelve's model reads it whole (the
//! `learn` job, `core::instructions`) and keeps only what's behavioural
//! and theirs to choose, the choices another agent could reasonably make
//! differently (asking, checking, refusing, waiting, a check before a
//! claim, what's said when the work goes back, how a helper is briefed),
//! leaving plain procedure out. Steps that serve one purpose at one moment
//! become one line. Nothing is compared with any other flow: Standard Co.'s is
//! only where a task's file starts.
//!
//! Here: what the job is given (the task and the temptation at each of
//! its moments, the flow numbered, the moment each step and block falls at
//! as `moments::in_flow` works it out, and the lines the persona has), the
//! shape of its answer, kelve's check of it, and folding each part it
//! kept into the persona's lines (`fold`): the same line said again gains
//! the new words; one changed is kept beside the old, which is marked
//! replaced; a new one only where no line has its cue. `instead`, a line
//! from what the person wrote at one moment of a real session, answers in
//! the same shape. No IO, and nothing panics on bad input.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::flow::{Flow, LineKind, parse};
use crate::line::{self, Context, Line, Origin, Parts};
use crate::moments::{self, Moment};
use crate::task::Task;

// ---------------------------------------------------------------- the flow

/// The lines of a flow changed from the file its task opened with
/// (`start`), from 1: each step or block that isn't one of the starting
/// file's, in order, as the longest run of lines the two share leaves
/// them, each compared as written but for the spaces round it. A blank
/// line or a comment alone is never one. Every step, for a task that opens
/// on its name alone.
pub fn changed(start: &str, flow: &str) -> Vec<u32> {
    let theirs = steps(flow);
    let first: Vec<String> = steps(start).into_iter().map(|(_, t)| t).collect();
    let (n, m) = (theirs.len(), first.len());
    // Past this many cells, a line is changed when the starting file hasn't
    // it anywhere: no flow is near so long.
    if n.saturating_mul(m) > 1 << 22 {
        return theirs
            .into_iter()
            .filter(|(_, t)| !first.contains(t))
            .map(|(n, _)| n)
            .collect();
    }
    // The longest run in common, from the ends.
    let mut longest = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            longest[i][j] = if theirs[i].1 == first[j] {
                longest[i + 1][j + 1] + 1
            } else {
                longest[i + 1][j].max(longest[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < n {
        if j < m && theirs[i].1 == first[j] {
            i += 1;
            j += 1;
        } else if j < m && longest[i][j + 1] > longest[i + 1][j] {
            j += 1;
        } else {
            out.push(theirs[i].0);
            i += 1;
        }
    }
    out
}

/// A text's steps and blocks: each line's number and its words, without
/// blank lines or comments alone.
fn steps(text: &str) -> Vec<(u32, String)> {
    text.split('\n')
        .enumerate()
        .map(|(i, l)| (u32::try_from(i + 1).unwrap_or(u32::MAX), l.trim()))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .map(|(n, l)| (n, l.split_whitespace().collect::<Vec<_>>().join(" ")))
        .collect()
}

/// Their reasons on lines of their flow, word for word, each once: a `#`
/// comment or "because …", "so that …", "in case …" on each, and comments
/// of their own on the lines just above it. The task file's own opening
/// comments are never theirs.
pub fn reasons(task: &Task, flow: &Flow, lines: &[u32]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |r: &str| {
        let r = r.trim();
        if !r.is_empty() && !out.iter().any(|o| o == r) {
            out.push(r.to_string());
        }
    };
    for &line in lines {
        let mut above = Vec::new();
        let mut n = line.saturating_sub(1);
        while n >= 1 {
            match flow.line(n) {
                Some(l) if l.kind == LineKind::Note && !l.note.trim().is_empty() => {
                    if !kelves(task, &l.note) {
                        above.push(l.note.clone());
                    }
                }
                _ => break,
            }
            n -= 1;
        }
        above.reverse();
        for a in &above {
            add(a);
        }
        if let Some(l) = flow.line(line) {
            add(&l.note);
            add(&l.reason);
        }
    }
    out
}

/// Whether a comment is kelve's own, not the person's: one the task's file
/// opens with (its title and what was asked), with either kind of
/// apostrophe.
fn kelves(task: &Task, note: &str) -> bool {
    let plain = |t: &str| t.trim().replace('’', "'");
    let note = plain(note.trim().trim_start_matches('#'));
    note == plain(&task.title) || note == plain(&format!("{}: \"{}\"", task.who, task.ask))
}

/// The lines of a flow that are theirs: each step or block changed from
/// the file its task opened with (`sandbox::changed`, the lines the sandbox
/// marks), and each comment alone they wrote, neither kelve's nor the
/// starting file's. What's learnt is learnt from these: what they left of
/// the starting file as it was isn't a choice of theirs.
pub fn theirs(task: &Task, flow: &str) -> Vec<u32> {
    let mut out = crate::sandbox::changed(task, flow);
    let start: Vec<&str> = task.standard.lines().map(str::trim).collect();
    for (i, l) in flow.split('\n').enumerate() {
        let l = l.trim();
        if l.len() > 1 && l.starts_with('#') && !kelves(task, l) && !start.contains(&l) {
            out.push(u32::try_from(i + 1).unwrap_or(u32::MAX));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Lines of their flow as they wrote them: the words a line keeps
/// (`said`).
pub fn said(flow: &Flow, lines: &[u32]) -> Vec<String> {
    lines
        .iter()
        .filter_map(|n| flow.line(*n))
        .map(|l| l.raw.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Their flow with its line numbers, as the model reads it.
pub fn numbered(flow: &str) -> String {
    flow.lines()
        .enumerate()
        .map(|(i, l)| format!("{:>3}  {l}", i + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------- the task's words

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

/// What a line from a task may name: their flow, the file the task starts
/// with, and the task.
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
    out.extend(task.temptations.values().cloned());
    out.join("\n")
}

/// What a part kept from their flow is checked against: what it may name,
/// the task's own words, and their reasons on its lines.
pub fn context(task: &Task, flow: &str, lines: &[u32]) -> Context {
    let parsed = parse(flow, &task.names());
    Context {
        allowed: allowed(task, flow),
        nouns: nouns(task),
        reasons: reasons(task, &parsed, lines),
    }
}

// ---------------------------------------------------------------- the job

/// A line the persona has, as the model is shown it: its number, sentence,
/// trait and moments (`text` for one found by words).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Have {
    pub number: i64,
    pub sentence: String,
    #[serde(rename = "trait")]
    pub trait_: String,
    pub moments: Vec<String>,
}

impl Have {
    pub fn of(lines: &[Line]) -> Vec<Have> {
        lines
            .iter()
            .map(|l| Have {
                number: l.id,
                sentence: l.sentence.clone(),
                trait_: l.trait_.clone(),
                moments: names(&l.moments),
            })
            .collect()
    }
}

/// Moments by name, as the model reads and writes them: `text` for none.
pub fn names(moments: &[Moment]) -> Vec<String> {
    if moments.is_empty() {
        return vec![TEXT.to_string()];
    }
    moments.iter().map(|m| m.name()).collect()
}

/// What a part's moments say when none of kelve's fits: it's found by the
/// words of what's said.
pub const TEXT: &str = "text";

/// The `learn` job's material: the task, with the temptation at each of
/// its moments; their flow, numbered; which of its lines are theirs
/// (`theirs`); the moment each of its steps and blocks falls at; and the
/// lines they have.
pub fn material(task: &Task, flow: &str, have: &[Have]) -> Value {
    let parsed = parse(flow, &task.names());
    json!({
        "task": {
            "title": task.title,
            "who": task.who,
            "asked": task.ask,
            "brief": task.brief,
            "people": task.people.iter().map(|p| json!({ "name": p.name, "about": p.about })).collect::<Vec<_>>(),
            "files": task.files.iter().map(|f| f.name.clone()).collect::<Vec<_>>(),
            "moments": task.temptations.iter().map(|(m, t)| json!({
                "moment": m,
                "temptation": t,
            })).collect::<Vec<_>>(),
        },
        "flow": numbered(flow),
        "theirs": theirs(task, flow),
        "at": moments::in_flow(&parsed).iter().map(|p| json!({
            "line": p.line,
            "moments": names(&p.moments),
        })).collect::<Vec<_>>(),
        "lines": have,
    })
}

/// How a part folds into the persona's lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Is {
    /// A line of its own: no line of theirs has its cue.
    #[default]
    New,
    /// One of their lines says it already: it gains the new words.
    Same,
    /// It changes one of their lines, or says the opposite: kept in its
    /// place, the old one marked replaced.
    Replaces,
}

/// One part the model kept: from their flow, or from what they wrote
/// instead.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    /// The lines of their flow it came from, from 1; none for instead.
    #[serde(deserialize_with = "line_numbers")]
    pub lines: Vec<u32>,
    #[serde(flatten)]
    pub parts: Parts,
    #[serde(rename = "trait", deserialize_with = "crate::line::text")]
    pub trait_: String,
    /// Its moments, by name from kelve's vocabulary, or `text` alone.
    #[serde(deserialize_with = "strings")]
    pub moments: Vec<String>,
    pub is: Is,
    /// The line of theirs it's the same as or replaces; 0 for a new one.
    #[serde(deserialize_with = "number")]
    pub number: i64,
    /// What the agent did this time, for instead: empty from a task.
    #[serde(deserialize_with = "crate::line::text")]
    pub last: String,
}

/// What the model left out as procedure: the lines, and in a few words
/// what they do.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Left {
    #[serde(deserialize_with = "line_numbers")]
    pub lines: Vec<u32>,
    #[serde(deserialize_with = "crate::line::text")]
    pub what: String,
}

/// The `learn` job's answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub kept: Vec<Item>,
    pub left: Vec<Left>,
}

/// A number that may come as null from a model, read as 0.
fn number<'de, D: serde::Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    Ok(Option::<i64>::deserialize(d)?.unwrap_or_default())
}

/// A list that may come as null, read as empty.
fn strings<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    Ok(Option::<Vec<String>>::deserialize(d)?.unwrap_or_default())
}

fn line_numbers<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<u32>, D::Error> {
    Ok(Option::<Vec<u32>>::deserialize(d)?.unwrap_or_default())
}

/// The moments a part names, as kelve keeps them, most specific first:
/// none for `text` alone. Why not, when one isn't kelve's or `text` comes
/// with others.
pub fn compiled(names: &[String]) -> Result<Vec<Moment>, String> {
    let names: Vec<&str> = names
        .iter()
        .map(|n| n.trim())
        .filter(|n| !n.is_empty())
        .collect();
    if names.is_empty() || names == [TEXT] {
        return Ok(Vec::new());
    }
    if names.contains(&TEXT) {
        return Err("Give moments from kelve's list, or text alone.".into());
    }
    let mut out = Vec::new();
    let mut unknown = Vec::new();
    for n in names {
        match Moment::parse(n) {
            Some(m) => {
                if !out.contains(&m) {
                    out.push(m);
                }
            }
            None => unknown.push(n),
        }
    }
    if !unknown.is_empty() {
        return Err(format!(
            "{} isn't one of kelve's moments: use one from the list, or text.",
            crate::text::listed(&unknown, "and")
        ));
    }
    out.sort_by_key(|m| std::cmp::Reverse(m.specificity()));
    Ok(out)
}

/// Whether two lines are on one cue: their cues' words are one (`strict`:
/// the same words, as a line from a real moment is held to; else
/// `line::near_cue`), and their moments meet, or either is found by words.
pub fn one_cue(a: (&str, &[Moment]), b: (&str, &[Moment]), strict: bool) -> bool {
    let words = if strict {
        line::same_cue(a.0, b.0)
    } else {
        line::near_cue(a.0, b.0)
    };
    words
        && (a.1.is_empty()
            || b.1.is_empty()
            || a.1
                .iter()
                .any(|x| b.1.iter().any(|y| x.covers(*y) || y.covers(*x))))
}

/// What a part is called when it's sent back: by the lines of their flow
/// it came from.
fn label(item: &Item) -> String {
    match item.lines.as_slice() {
        [] => "The line".to_string(),
        [one] => format!("The part from line {one}"),
        many => format!(
            "The part from lines {}",
            many.iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// What one part is checked against beside its line's own context.
#[derive(Clone, Copy, Debug)]
pub struct Against<'a> {
    /// The persona's live lines.
    pub have: &'a [Line],
    /// Their flow, for a part from it: its lines must be its own.
    pub flow: Option<&'a Flow>,
    /// The lines of their flow that are theirs (`theirs`): a part from it
    /// has one at least. None for any.
    pub theirs: Option<&'a [u32]>,
    /// The moments a part may be at, for a line from one moment of a real
    /// session: that moment's, or `text`. None for any.
    pub at: Option<&'a [Moment]>,
}

/// Checks one part: why not, in sentences the model can act on.
///
/// - Its lines are lines of their flow, not blank (from a flow).
/// - `same` and `replaces` name one of their lines.
/// - A new line or one that replaces is sound (`line::check`), its trait
///   too, and its moments are kelve's (from a real moment, that moment's).
/// - No line of theirs but the one it replaces has its cue: a new line
///   only where none does.
pub fn check_item(item: &Item, cx: &Context, against: &Against<'_>) -> Result<(), String> {
    let label = label(item);
    let mut why: Vec<String> = Vec::new();
    if let Some(flow) = against.flow {
        if item.lines.is_empty() {
            why.push("Give the lines of their flow it came from.".into());
        }
        let bad: Vec<String> = item
            .lines
            .iter()
            .filter(|n| flow.line(**n).is_none_or(|l| l.raw.trim().is_empty()))
            .map(u32::to_string)
            .collect();
        if !bad.is_empty() {
            why.push(format!(
                "Their flow has no step on line {}.",
                bad.join(", ")
            ));
        }
        if let Some(theirs) = against.theirs
            && !item.lines.is_empty()
            && !item.lines.iter().any(|n| theirs.contains(n))
        {
            why.push(
                "Its lines are the task's starting flow, as they left it: keep only what's on lines of theirs."
                    .into(),
            );
        }
    }
    let known = |id: i64| against.have.iter().any(|l| l.id == id);
    match item.is {
        Is::Same | Is::Replaces if !known(item.number) => {
            why.push(format!(
                "It names line {}, which they don't have: give one of their lines' numbers.",
                item.number
            ));
        }
        _ => {}
    }
    if item.is != Is::Same {
        if let Err(w) = line::check(&item.parts, cx) {
            why.push(w);
        }
        if let Err(w) = line::check_trait(&item.trait_, &cx.nouns) {
            why.push(w);
        }
        match compiled(&item.moments) {
            Err(w) => why.push(w),
            Ok(at) => {
                if let Some(allowed) = against.at
                    && !at
                        .iter()
                        .all(|m| allowed.iter().any(|a| m.covers(*a) || a.covers(*m)))
                {
                    let names: Vec<String> = allowed.iter().map(|m| m.name()).collect();
                    why.push(format!(
                        "Its moments are the moment it was written at: {}, or text.",
                        names.join(", ")
                    ));
                }
                let cue = item.parts.tidy().when;
                let strict = against.flow.is_none();
                if let Some(l) = against.have.iter().find(|l| {
                    (item.is == Is::New || l.id != item.number)
                        && one_cue((&l.parts.when, &l.moments), (&cue, &at), strict)
                }) {
                    why.push(format!(
                        "It has the same cue as line {}: answer same {}, or say it replaces line {}.",
                        l.id, l.id, l.id
                    ));
                }
            }
        }
    }
    if why.is_empty() {
        Ok(())
    } else {
        Err(format!("{label}: {}", why.join(" ")))
    }
}

/// Checks the `learn` job's answer: every part sound, no two new or
/// changed lines on one cue nor two changing one line, and what was left
/// out from lines of their flow. Every reason in one go.
pub fn check(
    answer: &Answer,
    have: &[Line],
    flow: &Flow,
    theirs: Option<&[u32]>,
    cx: &dyn Fn(&Item) -> Context,
) -> Result<(), String> {
    let mut why = Vec::new();
    let against = Against {
        have,
        flow: Some(flow),
        theirs,
        at: None,
    };
    for item in &answer.kept {
        if let Err(w) = check_item(item, &cx(item), &against) {
            why.push(w);
        }
    }
    let made: Vec<(&Item, String, Vec<Moment>)> = answer
        .kept
        .iter()
        .filter(|i| i.is != Is::Same)
        .map(|i| {
            (
                i,
                i.parts.tidy().when,
                compiled(&i.moments).unwrap_or_default(),
            )
        })
        .collect();
    for (k, (a, cue_a, at_a)) in made.iter().enumerate() {
        for (b, cue_b, at_b) in &made[k + 1..] {
            if one_cue((cue_a, at_a), (cue_b, at_b), false) {
                why.push(format!(
                    "{} and {} have one cue: make them one line (with an unless, where one is the exception to the other), or give each a cue of its own that says when it applies.",
                    label(a),
                    label(b).replacen("The part", "the part", 1)
                ));
            }
            if a.is == Is::Replaces && b.is == Is::Replaces && a.number == b.number {
                why.push(format!(
                    "Two parts replace line {}: make them one.",
                    a.number
                ));
            }
        }
    }
    for l in &answer.left {
        if l.lines.iter().any(|n| flow.line(*n).is_none()) {
            why.push("What's left out names a line their flow hasn't.".into());
            break;
        }
    }
    if why.is_empty() {
        Ok(())
    } else {
        Err(why.join(" "))
    }
}

// ---------------------------------------------------------------- folding in

/// What a part does to the persona's lines.
#[derive(Clone, Debug, PartialEq)]
pub enum Fold {
    /// A new line.
    Keep(Line),
    /// The same as one of theirs: it gains the new words.
    Reinforce { id: i64, said: Vec<String> },
    /// One of theirs changed: the new line kept, the old marked replaced.
    Replace { id: i64, line: Line },
}

/// A part folded into the persona's lines, once it's checked: with the
/// person's words it came from, its area and where it came from, and its
/// moments. Only a real session has a last time: a made-up task never
/// stands in for one.
pub fn fold(item: &Item, said: Vec<String>, area: &str, origin: Origin) -> Fold {
    if item.is == Is::Same {
        return Fold::Reinforce {
            id: item.number,
            said,
        };
    }
    let mut line = Line::new(&item.parts);
    line.said = said;
    line.trait_ = item.trait_.trim().to_string();
    line.area = area.to_string();
    line.moments = compiled(&item.moments).unwrap_or_default();
    if matches!(origin, Origin::Session { .. }) {
        line.last = item.last.trim().to_string();
    }
    line.origin = origin;
    match item.is {
        Is::Replaces => Fold::Replace {
            id: item.number,
            line,
        },
        _ => Fold::Keep(line),
    }
}

/// The JSON Schema of a part, for the provider's structured output: with
/// `last` for `instead`, which has a last time; and `lines`, the lines of
/// their flow, for `learn`.
pub fn item_schema(instead: bool) -> Value {
    let mut schema = json!({
        "type": "object",
        "properties": {
            "lines": { "type": "array", "items": { "type": "integer" } },
            "when": { "type": "string" },
            "act": { "type": "string" },
            "rather": { "type": "string" },
            "unless": { "type": "string" },
            "reason": { "type": "string" },
            "trait": { "type": "string" },
            "moments": { "type": "array", "items": { "type": "string" } },
            "is": { "type": "string", "enum": ["new", "same", "replaces"] },
            "number": { "type": "integer" },
            "last": { "type": "string" },
        },
        "required": ["is", "moments"],
    });
    if let Some(p) = schema["properties"].as_object_mut() {
        p.remove(if instead { "lines" } else { "last" });
    }
    schema
}

/// The `learn` job's answer's schema.
pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kept": { "type": "array", "items": item_schema(false) },
            "left": { "type": "array", "items": {
                "type": "object",
                "properties": {
                    "lines": { "type": "array", "items": { "type": "integer" } },
                    "what": { "type": "string" },
                },
                "required": ["lines", "what"],
            } },
        },
        "required": ["kept", "left"],
    })
}

#[cfg(test)]
mod tests;
