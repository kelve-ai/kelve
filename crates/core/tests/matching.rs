//! Matching by meaning, on the matching test's data (`data/matching/`,
//! copied from kelve's research: 30 made-up lines, 20 example moments and
//! 5 near-misses each, 560 labelled moments and 400 ordinary ones, all
//! synthetic). With the model built in: the vectors are model2vec's own,
//! the right line is in the top two for at least 85% of the moments a
//! line matched on words applies to, and lines are given at no more than
//! 5% of ordinary moments, each line above the floor its examples set.

#![allow(clippy::unwrap_used, clippy::print_stdout)]

use std::collections::{BTreeMap, BTreeSet};

use kelve_core::embed::{self, Vector};
use kelve_core::matching::{self, Matchable};
use serde::Deserialize;

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/matching");

fn read<T: for<'de> Deserialize<'de>>(name: &str) -> T {
    let text = std::fs::read_to_string(format!("{DATA}/{name}")).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[derive(Deserialize)]
struct Line {
    id: String,
    sentence: String,
    situations: Vec<String>,
}

#[derive(Deserialize)]
struct Said {
    text: String,
}

#[derive(Deserialize)]
struct Examples {
    fires: Vec<Said>,
    not: Vec<Said>,
}

#[derive(Deserialize)]
struct Test {
    text: String,
    applies: Vec<String>,
    kind: String,
}

#[derive(Deserialize)]
struct Reference {
    text: String,
    vector: Vec<f32>,
}

/// The lines whose moment kelve's fixed check finds without reading words
/// (a command, a failing test, the turn ending, a helper starting): only
/// the others are matched on words, as in the research (`score.py`).
const FIXED: [&str; 12] = [
    "others-test-fails",
    "flaky-test",
    "say-what-wasnt-checked",
    "try-one-case-by-hand",
    "same-error-again",
    "ask-before-dependency",
    "ask-before-deleting-data",
    "reversible-migrations",
    "read-project-notes-first",
    "keep-secrets-out",
    "commit-messages",
    "brief-subagents-fully",
];

#[test]
fn the_vectors_are_model2vecs_own() {
    let reference: Vec<Reference> = read("reference.json");
    assert!(reference.len() >= 60);
    let mut worst = 0.0f32;
    for r in &reference {
        let v = embed::embed(&r.text);
        let diff = v
            .iter()
            .zip(&r.vector)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(
            diff <= 1e-4,
            "{diff} on {:?}",
            r.text.chars().take(60).collect::<String>()
        );
        worst = worst.max(diff);
    }
    println!("vectors: the most any number differs from model2vec's is {worst:.2e}");
}

#[test]
fn the_right_line_is_found_and_ordinary_moments_get_none() {
    let lines: Vec<Line> = read::<Vec<Line>>("lines.json")
        .into_iter()
        .filter(|l| !FIXED.contains(&l.id.as_str()))
        .collect();
    let examples: BTreeMap<String, Examples> = read("examples.json");
    let tests: Vec<Test> = read("tests.json");
    let ordinary: Vec<Said> = read("ordinary.json");
    // Half the ordinary bank sets the floors and stands for ordinary work;
    // the other half is held out, to be tested on.
    let (bank, held_out): (Vec<_>, Vec<_>) =
        ordinary.iter().enumerate().partition(|(i, _)| i % 2 == 0);
    let bank_moments: Vec<Vec<Vector>> = bank
        .iter()
        .map(|(_, o)| matching::moment(&o.text))
        .collect();
    let bank_vectors: Vec<Vector> = bank.iter().map(|(_, o)| embed::embed(&o.text)).collect();

    let mut owners = Vec::new();
    let mut floors = Vec::new();
    for l in &lines {
        let ex = &examples[&l.id];
        let mut vectors: Vec<Vector> = ex.fires.iter().map(|f| embed::embed(&f.text)).collect();
        vectors.extend(
            l.situations
                .iter()
                .chain([&l.sentence])
                .map(|s| embed::embed(s)),
        );
        let own: Vec<Vec<Vector>> = ex.fires.iter().map(|f| matching::moment(&f.text)).collect();
        let mut against: Vec<Vec<Vector>> =
            ex.not.iter().map(|n| matching::moment(&n.text)).collect();
        against.extend(bank_moments.iter().cloned());
        let floor = matching::floor(&vectors, &own, &against);
        floors.push(floor);
        owners.push(Matchable {
            owner: l.id.clone(),
            examples: vectors,
            floor,
        });
    }
    let ids: BTreeSet<&str> = lines.iter().map(|l| l.id.as_str()).collect();

    // The moments a line matched on words applies to, and ordinary ones.
    let (mut top_two, mut found, mut positive) = (0, 0, 0);
    let (mut given, mut right) = (0, 0);
    let (mut none, mut none_given) = (0, 0);
    for t in &tests {
        let applies: BTreeSet<&str> = t
            .applies
            .iter()
            .map(String::as_str)
            .filter(|a| ids.contains(a))
            .collect();
        if t.kind == "pos" && applies.is_empty() {
            continue;
        }
        let m = matching::moment(&t.text);
        let found_here = matching::find(&m, &owners, &bank_vectors);
        given += found_here.len();
        right += found_here
            .iter()
            .filter(|f| applies.contains(f.owner.as_str()))
            .count();
        match t.kind.as_str() {
            "pos" => {
                positive += 1;
                let mut ranked: Vec<(f32, &str)> = owners
                    .iter()
                    .map(|o| (matching::score(&m, &o.examples), o.owner.as_str()))
                    .collect();
                ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
                top_two += usize::from(ranked.iter().take(2).any(|(_, id)| applies.contains(id)));
                found += usize::from(
                    found_here
                        .iter()
                        .any(|f| applies.contains(f.owner.as_str())),
                );
            }
            "none" => {
                none += 1;
                none_given += usize::from(!found_here.is_empty());
            }
            _ => {}
        }
    }
    let held_given = held_out
        .iter()
        .filter(|(_, o)| {
            !matching::find(&matching::moment(&o.text), &owners, &bank_vectors).is_empty()
        })
        .count();
    let share = |a: usize, b: usize| a as f64 / b.max(1) as f64;
    floors.sort_by(f32::total_cmp);
    println!(
        "{} lines matched on words, floors {:.2} to {:.2}; {positive} moments one applies to, {none} where none does, {} ordinary held out",
        lines.len(),
        floors.first().unwrap(),
        floors.last().unwrap(),
        held_out.len()
    );
    println!(
        "the right line in the top two: {:.1}%; given above its floor: {:.1}%; of lines given, right: {:.1}%",
        100.0 * share(top_two, positive),
        100.0 * share(found, positive),
        100.0 * share(right, given)
    );
    println!(
        "a line given at an ordinary moment held out: {:.1}%; at a test's moment where none applies: {:.1}%",
        100.0 * share(held_given, held_out.len()),
        100.0 * share(none_given, none)
    );
    assert!(
        share(top_two, positive) >= 0.85,
        "the right line in the top two"
    );
    assert!(
        share(held_given, held_out.len()) <= 0.05,
        "lines given at ordinary moments"
    );
    // Guards against getting worse, from what this gives today: most
    // moments still find their line above its floor, and the tests' own
    // ordinary moments (written beside lines, so nearer them) mostly get
    // none. The agent judges what's given (docs/pipeline.md).
    assert!(share(found, positive) >= 0.65, "found above the floors");
    assert!(
        share(none_given, none) <= 0.20,
        "the tests' ordinary moments"
    );
}
