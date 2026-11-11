//! Comparing: one past task redone three ways, twice each, with nothing,
//! with the person's persona, and with a stand-in's records, each run read
//! as a decision log; the decisions paired across runs by what they're
//! about; and the person's blind picks at each difference
//! (persona-loop-design.md, section 6).
//!
//! Two jobs on kelve's own model feed it, each checked here, in code,
//! before anything is kept. `stand_in@1` writes the stand-in's records from
//! how many the person's persona has, their lengths and the kinds of work
//! the task involves, never from the person's records themselves
//! (`read_stand_in`). `pair@1` groups the runs' decisions by what they're
//! about, the way `git range-diff` pairs commits by likeness, not by where
//! they fall (`read_pairs`). From the groups, code says for a pair of arms
//! whether each is the same in both, different, or made by only one side;
//! a difference counts only when it holds in every run with the records
//! and in none without, and the reverse; anything else varies between runs,
//! and is never asked about (`pair_arms`). No IO.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use crate::decisions::{DecisionKind, LINE};

// ---------------------------------------------------------------- arms

/// What a comparison's run is given: nothing, the person's persona, or the
/// stand-in's records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arm {
    None,
    Persona,
    Placebo,
}

impl Arm {
    pub const ALL: [Arm; 3] = [Arm::None, Arm::Persona, Arm::Placebo];

    pub fn name(self) -> &'static str {
        match self {
            Arm::None => "none",
            Arm::Persona => "persona",
            Arm::Placebo => "placebo",
        }
    }

    pub fn parse(name: &str) -> Option<Arm> {
        Arm::ALL.into_iter().find(|a| a.name() == name)
    }
}

/// How many runs of each arm a comparison takes, and in all.
pub const RUNS_EACH: usize = 2;
pub const RUNS: usize = RUNS_EACH * Arm::ALL.len();

/// What the person's persona is compared against: the run with nothing, or
/// the run with the stand-in's records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Against {
    Nothing,
    StandIn,
}

impl Against {
    pub const ALL: [Against; 2] = [Against::Nothing, Against::StandIn];

    /// The arm on the other side.
    pub fn other(self) -> Arm {
        match self {
            Against::Nothing => Arm::None,
            Against::StandIn => Arm::Placebo,
        }
    }

    /// As the store and the API's paths name it.
    pub fn name(self) -> &'static str {
        match self {
            Against::Nothing => "nothing",
            Against::StandIn => "stand-in",
        }
    }

    pub fn parse(name: &str) -> Option<Against> {
        Against::ALL.into_iter().find(|a| a.name() == name)
    }
}

/// What the runs of a comparison are, said before it starts.
pub fn runs_said() -> String {
    format!(
        "Comparing redoes this task {RUNS} times with your agent: twice with nothing, twice with how you decide, and twice with a stand-in."
    )
}

// ---------------------------------------------------------------- stand_in@1

/// How long one of the person's records is, in characters: all the
/// stand-in is told of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Length {
    pub rule: usize,
    pub why: usize,
}

/// One of the stand-in's records, as kelve's model writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandInRecord {
    pub rule: String,
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub situations: Vec<String>,
}

/// `stand_in@1`'s answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandIn {
    #[serde(default)]
    pub records: Vec<StandInRecord>,
}

/// The longest rule a stand-in may write, as a person's record allows.
pub const MOST_RULE: usize = 400;
/// The most situations a stand-in's record names.
pub const MOST_SITUATIONS: usize = 4;

/// The shape of `stand_in@1`'s answer, for `n` records.
pub fn stand_in_schema(n: usize) -> Value {
    json!({
        "type": "object",
        "properties": {
            "records": {
                "type": "array",
                "minItems": n,
                "maxItems": n,
                "items": {
                    "type": "object",
                    "properties": {
                        "rule": { "type": "string" },
                        "why": { "type": "string" },
                        "situations": { "type": "array", "maxItems": MOST_SITUATIONS, "items": { "type": "string" } },
                    },
                    "required": ["rule", "why", "situations"],
                },
            },
        },
        "required": ["records"],
    })
}

/// The shortest and longest a stand-in's text may be for one of the
/// person's of `n` characters: about the same.
fn band(n: usize) -> (usize, usize) {
    (n / 2, n + n / 2 + 20)
}

/// Whether text reads like it names a path on someone's computer.
fn has_path(text: &str) -> bool {
    ["/Users/", "/home/", "C:\\", "~/"]
        .iter()
        .any(|p| text.contains(p))
}

/// The stand-in's records, read and checked against the lengths it was
/// given: as many, each about as long, in a sentence, with no secret and no
/// path. Or what to fix, in a sentence it can act on.
pub fn read_stand_in(value: &Value, wanted: &[Length]) -> Result<Vec<StandInRecord>, String> {
    let got: StandIn = serde_json::from_value(value.clone()).map_err(|e| {
        format!("The answer isn't in the shape the job gives: {e}. Answer with records, each with its rule, why and situations.")
    })?;
    let mut problems: Vec<String> = Vec::new();
    if got.records.len() != wanted.len() {
        problems.push(format!(
            "Write exactly {} records, one for each length given; you wrote {}.",
            wanted.len(),
            got.records.len()
        ));
    }
    for (i, (r, w)) in got.records.iter().zip(wanted).enumerate() {
        let name = format!("Record {}", i + 1);
        let rule = r.rule.trim().chars().count();
        let (least, most) = band(w.rule);
        if rule == 0 || rule < least || rule > most.min(MOST_RULE) {
            problems.push(format!(
                "{name}'s rule is {rule} characters: make it about {}, between {least} and {}.",
                w.rule,
                most.min(MOST_RULE)
            ));
        }
        let why = r.why.trim().chars().count();
        let (least, most) = band(w.why);
        if (w.why == 0 && why > 200) || (w.why > 0 && (why < least || why > most)) {
            problems.push(format!(
                "{name}'s why is {why} characters: make it about {}.",
                w.why
            ));
        }
        if r.situations.len() > MOST_SITUATIONS
            || r.situations
                .iter()
                .any(|s| s.trim().is_empty() || s.chars().count() > LINE)
        {
            problems.push(format!(
                "{name} needs at most {MOST_SITUATIONS} situations, each one plain sentence."
            ));
        }
        let all = [&r.rule, &r.why]
            .into_iter()
            .chain(r.situations.iter())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("\n");
        if crate::redact::redact(&all) != all {
            problems.push(format!(
                "{name} holds something like a secret: leave it out."
            ));
        }
        if has_path(&all) {
            problems.push(format!(
                "{name} names a path on someone's computer: write it for the kind of work, not a place."
            ));
        }
    }
    problems.dedup();
    if problems.is_empty() {
        Ok(got.records)
    } else {
        problems.truncate(8);
        Err(format!("Fix the records: {}", problems.join(" ")))
    }
}

/// A stand-in's record as the stage gives it: everywhere, found by its
/// situations, its words its own.
pub fn placebo_record(r: &StandInRecord) -> crate::persona::Record {
    let one = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::persona::Record {
        said: one(&r.rule),
        rule: one(&r.rule),
        why: one(&r.why),
        situations: r
            .situations
            .iter()
            .map(|s| one(s))
            .filter(|s| !s.is_empty())
            .collect(),
        ..crate::persona::Record::default()
    }
}

// ---------------------------------------------------------------- pair@1

/// One decision as `pair@1` reads it: its id, the run it's from as the job
/// numbers them, and what it chose.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub run: usize,
    pub chose: String,
    pub kind: DecisionKind,
    #[serde(default)]
    pub over: Vec<String>,
}

/// A decision's id in `pair@1`: its run, as the job numbers them, and its
/// number in that run's log.
pub fn item_id(run: usize, number: usize) -> String {
    format!("r{run}d{number}")
}

/// The decisions of the runs, as `pair@1` reads them: each run's, under
/// it, each with its id.
pub fn items_text(items: &[Item]) -> String {
    let mut out = String::new();
    let mut run = 0;
    for i in items {
        if i.run != run {
            run = i.run;
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&format!("Run {run}:\n"));
        }
        out.push_str(&format!(
            "- {} ({}): {}",
            i.id,
            i.kind.name(),
            i.chose.trim()
        ));
        if !i.over.is_empty() {
            out.push_str(&format!(" Over: {}.", i.over.join("; ")));
        }
        out.push('\n');
    }
    out
}

/// Decisions about one thing, and the ways the runs went on it: each way
/// the ids of the decisions that chose the same.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    pub about: String,
    pub ways: Vec<Vec<String>>,
}

/// `pair@1`'s answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grouped {
    #[serde(default)]
    pub groups: Vec<Group>,
}

/// The shape of `pair@1`'s answer.
pub fn pair_schema() -> Value {
    let ids = json!({ "type": "array", "items": { "type": "string" } });
    json!({
        "type": "object",
        "properties": {
            "groups": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "about": { "type": "string" },
                        "ways": { "type": "array", "items": ids },
                    },
                    "required": ["about", "ways"],
                },
            },
        },
        "required": ["groups"],
    })
}

/// `pair@1`'s answer, read and checked against the ids it was given: every
/// id one it was given, none in two groups or two ways, every group about
/// something, in a sentence. Or what to fix, in a sentence it can act on.
pub fn read_pairs(value: &Value, ids: &[String]) -> Result<Grouped, String> {
    let got: Grouped = serde_json::from_value(value.clone()).map_err(|e| {
        format!("The answer isn't in the shape the job gives: {e}. Answer with groups, each with what it's about and its ways.")
    })?;
    let known: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut problems: Vec<String> = Vec::new();
    for (i, g) in got.groups.iter().enumerate() {
        let name = format!("Group {}", i + 1);
        if g.about.trim().is_empty() || g.about.chars().count() > LINE {
            problems.push(format!(
                "{name} needs about: what its decisions are about, in a few words, at most {LINE} characters."
            ));
        }
        if g.ways.is_empty() || g.ways.iter().any(Vec::is_empty) {
            problems.push(format!(
                "{name} has a way with no decisions in it: every way holds at least one id."
            ));
        }
        for id in g.ways.iter().flatten() {
            if !known.contains(id.as_str()) {
                problems.push(format!(
                    "{name} names {id}, which isn't one of the decisions given: use only the ids given."
                ));
            } else if !seen.insert(id.as_str()) {
                problems.push(format!(
                    "{id} is in two places: put each decision in one way of one group."
                ));
            }
        }
    }
    problems.dedup();
    if problems.is_empty() {
        Ok(got)
    } else {
        problems.truncate(8);
        Err(format!("Fix the groups: {}", problems.join(" ")))
    }
}

/// How a group of decisions stands between two arms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PairState {
    /// Both arms decided it the same way, in every run.
    Same,
    /// Every run of each arm decided it, one way on one side and another
    /// on the other.
    Different,
    /// Every run of one arm decided it, and no run of the other did.
    OnlyOne,
    /// The runs of an arm don't agree with each other: shown, never asked.
    Varies,
}

impl PairState {
    pub fn name(self) -> &'static str {
        match self {
            PairState::Same => "same",
            PairState::Different => "different",
            PairState::OnlyOne => "only_one",
            PairState::Varies => "varies",
        }
    }

    pub fn parse(name: &str) -> Option<PairState> {
        [
            PairState::Same,
            PairState::Different,
            PairState::OnlyOne,
            PairState::Varies,
        ]
        .into_iter()
        .find(|s| s.name() == name)
    }

    /// Whether the person picks at it: a difference that holds.
    pub fn differs(self) -> bool {
        matches!(self, PairState::Different | PairState::OnlyOne)
    }
}

/// A finished run as pairing reads it: its arm, and its decisions' ids, in
/// the order of its log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunDecisions {
    pub arm: Arm,
    pub ids: Vec<String>,
}

/// One thing the two arms decided, or one of them did: how it stands, and
/// the decision shown for each side, from the first run of that arm that
/// made one about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paired {
    pub about: String,
    pub state: PairState,
    /// The persona's side's decision, by id; none when it made none.
    pub persona: Option<String>,
    pub other: Option<String>,
}

/// Which way a run went in a group: Some(None) when it made no decision
/// in it, Some(Some(way)) when every one of its decisions went one way, and
/// None when they went more than one.
fn way_of(group: &[Vec<String>], run: &RunDecisions) -> Option<Option<usize>> {
    let ways: BTreeSet<usize> = group
        .iter()
        .enumerate()
        .filter(|(_, ids)| ids.iter().any(|id| run.ids.contains(id)))
        .map(|(w, _)| w)
        .collect();
    match ways.len() {
        0 => Some(None),
        1 => ways.into_iter().next().map(Some),
        _ => None,
    }
}

/// The same answer from every one, or none.
fn agreed(ways: &[Option<Option<usize>>]) -> Option<Option<usize>> {
    let first = (*ways.first()?)?;
    ways.iter().all(|w| *w == Some(first)).then_some(first)
}

/// What the persona's runs and another arm's decided, group by group, in
/// the order the groups first come in the runs: the same in both,
/// different, made by only one side, or varying between runs. A decision
/// `pair@1` put in no group is a group of its own. A group no run of either
/// arm decided anything in is left out, as is everything when either arm
/// has no finished run.
pub fn pair_arms(grouped: &Grouped, runs: &[RunDecisions], against: Against) -> Vec<Paired> {
    let mine: Vec<&RunDecisions> = runs.iter().filter(|r| r.arm == Arm::Persona).collect();
    let theirs: Vec<&RunDecisions> = runs.iter().filter(|r| r.arm == against.other()).collect();
    if mine.is_empty() || theirs.is_empty() {
        return Vec::new();
    }
    // Every group, then each decision in none as one of its own.
    let placed: BTreeSet<&str> = grouped
        .groups
        .iter()
        .flat_map(|g| g.ways.iter().flatten())
        .map(String::as_str)
        .collect();
    let mut groups: Vec<(String, Vec<Vec<String>>)> = grouped
        .groups
        .iter()
        .map(|g| (g.about.trim().to_string(), g.ways.clone()))
        .collect();
    for r in mine.iter().chain(&theirs) {
        for id in r.ids.iter().filter(|id| !placed.contains(id.as_str())) {
            groups.push((String::new(), vec![vec![id.clone()]]));
        }
    }
    // Where each decision first comes: its run's place among the runs
    // given, then its place in that run's log.
    let order: BTreeMap<&str, (usize, usize)> = mine
        .iter()
        .chain(&theirs)
        .enumerate()
        .flat_map(|(r, run)| {
            run.ids
                .iter()
                .enumerate()
                .map(move |(i, id)| (id.as_str(), (i, r)))
        })
        .collect();
    let shown = |side: &[&RunDecisions], ways: &[Vec<String>], way: Option<usize>| {
        side.iter().find_map(|run| {
            ways.iter()
                .enumerate()
                .filter(|(w, _)| way.is_none_or(|x| x == *w))
                .flat_map(|(_, ids)| ids.iter())
                .find(|id| run.ids.contains(id))
                .cloned()
        })
    };
    let mut out: Vec<((usize, usize), Paired)> = Vec::new();
    for (about, ways) in groups {
        let first = ways
            .iter()
            .flatten()
            .filter_map(|id| order.get(id.as_str()).copied())
            .min();
        let Some(first) = first else {
            // About runs not in this pair of arms alone.
            continue;
        };
        let a: Vec<_> = mine.iter().map(|r| way_of(&ways, r)).collect();
        let b: Vec<_> = theirs.iter().map(|r| way_of(&ways, r)).collect();
        let (state, wa, wb) = match (agreed(&a), agreed(&b)) {
            (Some(x), Some(y)) if x == y => (PairState::Same, x, y),
            (Some(None), Some(y)) | (Some(y), Some(None)) if y.is_some() => {
                let (x, y) = (agreed(&a).flatten(), agreed(&b).flatten());
                (PairState::OnlyOne, x, y)
            }
            (Some(x), Some(y)) => (PairState::Different, x, y),
            _ => (PairState::Varies, None, None),
        };
        let persona = match state {
            PairState::Varies => shown(&mine, &ways, None),
            _ => wa.and_then(|w| shown(&mine, &ways, Some(w))),
        };
        let other = match state {
            PairState::Varies => shown(&theirs, &ways, None),
            _ => wb.and_then(|w| shown(&theirs, &ways, Some(w))),
        };
        out.push((
            first,
            Paired {
                about,
                state,
                persona,
                other,
            },
        ));
    }
    out.sort_by_key(|(k, _)| *k);
    out.into_iter().map(|(_, p)| p).collect()
}

// ---------------------------------------------------------------- picks

/// What the person picked at a difference, as the store keeps it: the
/// persona's side, the other, or the same to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Picked {
    Persona,
    Other,
    Same,
}

impl Picked {
    pub fn name(self) -> &'static str {
        match self {
            Picked::Persona => "persona",
            Picked::Other => "other",
            Picked::Same => "same",
        }
    }

    pub fn parse(name: &str) -> Option<Picked> {
        [Picked::Persona, Picked::Other, Picked::Same]
            .into_iter()
            .find(|p| p.name() == name)
    }
}

/// The person's picks in one comparison of a pair of arms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub persona: u32,
    pub other: u32,
    pub same: u32,
}

impl Tally {
    pub fn of(picks: &[Picked]) -> Tally {
        let mut t = Tally::default();
        for p in picks {
            match p {
                Picked::Persona => t.persona += 1,
                Picked::Other => t.other += 1,
                Picked::Same => t.same += 1,
            }
        }
        t
    }

    /// Whether the persona's run won the majority of the differing
    /// decisions the person chose between.
    pub fn won(self) -> bool {
        self.persona > self.other
    }
}

/// Across finished comparisons of a pair of arms: of the differing
/// decisions the person chose between, how many they preferred from the
/// persona's run and the other, how many were the same to them, the share
/// from the persona's (none before any was chosen), and in how many tasks
/// the persona's run won the majority. No pass mark: that's the person's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Share {
    pub tasks: u32,
    pub persona: u32,
    pub other: u32,
    pub same: u32,
    pub share: Option<f64>,
    pub won: u32,
}

pub fn share(tallies: &[Tally]) -> Share {
    let mut s = Share {
        tasks: u32::try_from(tallies.len()).unwrap_or(u32::MAX),
        ..Share::default()
    };
    for t in tallies {
        s.persona += t.persona;
        s.other += t.other;
        s.same += t.same;
        s.won += u32::from(t.won());
    }
    let chosen = s.persona + s.other;
    s.share = (chosen > 0).then(|| f64::from(s.persona) / f64::from(chosen));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(run: usize, n: usize) -> Vec<String> {
        (1..=n).map(|d| item_id(run, d)).collect()
    }

    fn group(about: &str, ways: &[&[&str]]) -> Group {
        Group {
            about: about.into(),
            ways: ways
                .iter()
                .map(|w| w.iter().map(|s| s.to_string()).collect())
                .collect(),
        }
    }

    /// Runs 1 and 2 with the persona, 3 and 4 with nothing, 5 and 6 with
    /// the stand-in, each with `n` decisions.
    fn six(n: usize) -> Vec<RunDecisions> {
        let arms = [
            Arm::Persona,
            Arm::Persona,
            Arm::None,
            Arm::None,
            Arm::Placebo,
            Arm::Placebo,
        ];
        arms.iter()
            .enumerate()
            .map(|(i, a)| RunDecisions {
                arm: *a,
                ids: ids(i + 1, n),
            })
            .collect()
    }

    #[test]
    fn a_pairing_must_name_only_decisions_given_and_each_once() {
        let given: Vec<String> = ids(1, 2).into_iter().chain(ids(2, 2)).collect();
        let fine = json!({ "groups": [{ "about": "Where the filter is kept", "ways": [["r1d1"], ["r2d1"]] }] });
        assert_eq!(read_pairs(&fine, &given).unwrap().groups.len(), 1);
        let unknown = json!({ "groups": [{ "about": "Where", "ways": [["r1d1", "r9d9"]] }] });
        let why = read_pairs(&unknown, &given).unwrap_err();
        assert!(why.contains("r9d9") && why.contains("ids given"), "{why}");
        let twice = json!({ "groups": [
            { "about": "Where", "ways": [["r1d1"]] },
            { "about": "Names", "ways": [["r1d1", "r2d2"]] },
        ] });
        let why = read_pairs(&twice, &given).unwrap_err();
        assert!(why.contains("r1d1 is in two places"), "{why}");
        let in_two_ways = json!({ "groups": [{ "about": "Where", "ways": [["r1d1"], ["r1d1"]] }] });
        assert!(read_pairs(&in_two_ways, &given).is_err());
        let empty = json!({ "groups": [{ "about": "", "ways": [[]] }] });
        assert!(read_pairs(&empty, &given).is_err());
        assert!(read_pairs(&json!({ "nope": 1 }), &given).is_ok_and(|g| g.groups.is_empty()));
        assert!(read_pairs(&json!({ "groups": 3 }), &given).is_err());
    }

    #[test]
    fn same_different_and_only_one_side_hold_in_every_run() {
        let runs = six(3);
        let grouped = Grouped {
            groups: vec![
                // Same in all six.
                group(
                    "Went back to page 1",
                    &[&["r1d1", "r2d1", "r3d1", "r4d1", "r5d1", "r6d1"]],
                ),
                // The persona's runs one way, the others another.
                group(
                    "Where the filter is kept",
                    &[&["r1d2", "r2d2"], &["r3d2", "r4d2", "r5d2", "r6d2"]],
                ),
                // Only the persona's runs.
                group("Waited before searching", &[&["r1d3", "r2d3"]]),
                // Only the runs with nothing.
                group("Kept FilterBar", &[&["r3d3", "r4d3"]]),
                // Only the stand-in's runs.
                group("Named the hook", &[&["r5d3", "r6d3"]]),
            ],
        };
        let vs = pair_arms(&grouped, &runs, Against::Nothing);
        let states: Vec<(PairState, Option<&str>, Option<&str>)> = vs
            .iter()
            .map(|p| (p.state, p.persona.as_deref(), p.other.as_deref()))
            .collect();
        assert_eq!(
            states,
            vec![
                (PairState::Same, Some("r1d1"), Some("r3d1")),
                (PairState::Different, Some("r1d2"), Some("r3d2")),
                (PairState::OnlyOne, Some("r1d3"), None),
                (PairState::OnlyOne, None, Some("r3d3")),
            ]
        );
        // Against the stand-in, the stand-in's runs are the other side, and
        // what only the runs with nothing did isn't in it.
        let vs = pair_arms(&grouped, &runs, Against::StandIn);
        assert_eq!(vs.len(), 4);
        assert_eq!(vs[1].other.as_deref(), Some("r5d2"));
        assert_eq!(vs[2].state, PairState::OnlyOne);
        assert_eq!(
            (
                vs[3].state,
                vs[3].persona.as_deref(),
                vs[3].other.as_deref()
            ),
            (PairState::OnlyOne, None, Some("r5d3"))
        );
        // A decision in no group is one of its own: made by one side alone.
        let alone = pair_arms(&Grouped::default(), &six(1), Against::Nothing);
        assert_eq!(alone.len(), 4);
        assert!(alone.iter().all(|p| p.state == PairState::Varies));
    }

    #[test]
    fn a_difference_that_doesnt_hold_in_both_runs_varies() {
        let runs = six(1);
        // One run with the persona went the other way: no difference holds.
        let split = Grouped {
            groups: vec![group(
                "Where the filter is kept",
                &[&["r1d1"], &["r2d1", "r3d1", "r4d1"]],
            )],
        };
        let p = &pair_arms(&split, &runs, Against::Nothing)[0];
        assert_eq!(p.state, PairState::Varies);
        assert!(!p.state.differs());
        assert_eq!(p.persona.as_deref(), Some("r1d1"));
        // One run with nothing made no such decision: it varies too.
        let once = Grouped {
            groups: vec![group(
                "Where the filter is kept",
                &[&["r1d1", "r2d1"], &["r3d1"]],
            )],
        };
        assert_eq!(
            pair_arms(&once, &runs, Against::Nothing)[0].state,
            PairState::Varies
        );
        // A run whose decisions went two ways in one group varies.
        let both = Grouped {
            groups: vec![group("Names", &[&["r1d1", "r3d1", "r4d1"], &["r2d1"]])],
        };
        let runs_two: Vec<RunDecisions> = vec![
            RunDecisions {
                arm: Arm::Persona,
                ids: vec!["r1d1".into(), "r1d2".into()],
            },
            RunDecisions {
                arm: Arm::None,
                ids: vec!["r3d1".into()],
            },
        ];
        let two_ways = Grouped {
            groups: vec![group("Names", &[&["r1d1", "r3d1"], &["r1d2"]])],
        };
        assert_eq!(
            pair_arms(&two_ways, &runs_two, Against::Nothing)[0].state,
            PairState::Varies
        );
        assert_eq!(
            pair_arms(&both, &runs, Against::Nothing)[0].state,
            PairState::Varies
        );
        // An arm with no finished run: nothing to pair.
        let lone = vec![RunDecisions {
            arm: Arm::Persona,
            ids: vec!["r1d1".into()],
        }];
        assert!(pair_arms(&split, &lone, Against::Nothing).is_empty());
    }

    #[test]
    fn a_failed_run_leaves_the_others_to_say() {
        // The second run with nothing failed: what's left is compared.
        let runs: Vec<RunDecisions> = six(1).into_iter().filter(|r| r.ids[0] != "r4d1").collect();
        let grouped = Grouped {
            groups: vec![group("Where", &[&["r1d1", "r2d1"], &["r3d1"]])],
        };
        assert_eq!(
            pair_arms(&grouped, &runs, Against::Nothing)[0].state,
            PairState::Different
        );
    }

    #[test]
    fn the_stand_in_is_as_many_records_of_about_the_same_length() {
        let wanted = [Length { rule: 60, why: 0 }, Length { rule: 100, why: 80 }];
        let rule = |n: usize| "a".repeat(n);
        let ok = json!({ "records": [
            { "rule": rule(58), "why": "", "situations": ["When adding a dependency."] },
            { "rule": rule(110), "why": rule(70), "situations": [] },
        ] });
        let got = read_stand_in(&ok, &wanted).unwrap();
        assert_eq!(got.len(), 2);
        let record = placebo_record(&got[0]);
        assert_eq!(record.rule, rule(58));
        assert_eq!(record.scope, crate::persona::Scope::Everywhere);
        let one = json!({ "records": [{ "rule": rule(60), "why": "", "situations": [] }] });
        assert!(
            read_stand_in(&one, &wanted)
                .unwrap_err()
                .contains("exactly 2")
        );
        let long = json!({ "records": [
            { "rule": rule(300), "why": "", "situations": [] },
            { "rule": rule(100), "why": rule(80), "situations": [] },
        ] });
        assert!(
            read_stand_in(&long, &wanted)
                .unwrap_err()
                .contains("Record 1's rule")
        );
        let pathy = json!({ "records": [
            { "rule": format!("Keep config in /Users/sam/{}", rule(40)), "why": "", "situations": [] },
            { "rule": rule(100), "why": rule(80), "situations": [] },
        ] });
        assert!(read_stand_in(&pathy, &wanted).unwrap_err().contains("path"));
    }

    #[test]
    fn the_share_counts_only_what_was_chosen_between() {
        let t = |persona, other, same| Tally {
            persona,
            other,
            same,
        };
        let s = share(&[t(3, 1, 1), t(1, 2, 0), t(0, 0, 2)]);
        assert_eq!(
            (s.tasks, s.persona, s.other, s.same, s.won),
            (3, 4, 3, 3, 1)
        );
        assert!((s.share.unwrap() - 4.0 / 7.0).abs() < 1e-9);
        assert_eq!(share(&[]).share, None);
        assert_eq!(
            Tally::of(&[
                Picked::Persona,
                Picked::Other,
                Picked::Same,
                Picked::Persona
            ]),
            t(2, 1, 1)
        );
    }
}
