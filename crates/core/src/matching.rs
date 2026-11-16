//! Matching the words of a moment in the agent's work (the person's
//! message, a helper's brief, the agent's own words) to what they're
//! about, by meaning, with the model built in (`embed`). What's matched
//! is an owner's examples: a line's, or a character key's. Each is
//! written with moments it applies at, in three voices, and near-misses
//! it doesn't (the `moments` job); a line's situations and its sentence
//! count as examples too.
//!
//! A moment is read whole and clause by clause, up to twelve; an owner's
//! score is the mean of its three closest examples to any of them. It's
//! given only above its own floor, set from its examples, near-misses and
//! kelve's bank of ordinary moments (`floor`), and only when the moment
//! reads more like it than like that ordinary work; the two highest at
//! most, for the agent to judge. On kelve's tests (`tests/matching.rs`) the
//! right line is in the top two for nearly nine moments in ten. No IO,
//! and nothing panics on bad input.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::embed::{self, Vector};

/// How many of an owner's examples its score is the mean of.
pub const CLOSEST: usize = 3;

/// The most clauses of a moment read, besides the whole.
pub const MOST_CLAUSES: usize = 12;

/// The fewest characters a clause has to be read alone: more than this.
const SHORTEST_CLAUSE: usize = 12;

/// The most owners given at a moment by their words.
pub const MOST_FOUND: usize = 2;

/// An owner's floor when it can't be set from its examples.
pub const FLOOR: f32 = 0.40;

/// The lowest and highest a floor is set to.
pub const LOWEST: f32 = 0.35;
pub const HIGHEST: f32 = 0.55;

/// The share of an owner's own examples its floor keeps in, at least.
const KEEP: f32 = 2.0 / 3.0;

/// The fewest examples a floor is set from.
const FEWEST: usize = 3;

/// How far above the highest near-miss or ordinary moment a floor goes.
const ABOVE: f32 = 0.005;

/// Whose examples they are: a line's, or a key of the character's file.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Owner {
    /// A line, by its id.
    Line(i64),
    /// A key of the character's file, by name: `when_praised`.
    Character(String),
}

impl Owner {
    /// As the store keeps it: `line/12`, `character/when_praised`.
    pub fn name(&self) -> String {
        match self {
            Owner::Line(id) => format!("line/{id}"),
            Owner::Character(key) => format!("character/{key}"),
        }
    }

    /// The owner a name means, as `name` writes it.
    pub fn parse(name: &str) -> Option<Owner> {
        match name.split_once('/')? {
            ("line", id) => id.parse().ok().map(Owner::Line),
            ("character", key) if !key.is_empty() => Some(Owner::Character(key.into())),
            _ => None,
        }
    }
}

impl fmt::Display for Owner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name())
    }
}

/// What an example is to its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A moment it applies at.
    Fires,
    /// A near-miss: a moment on a neighbouring topic where it doesn't.
    Not,
    /// Words of its own that say when it applies: a line's situations and
    /// its sentence.
    Situation,
}

impl Kind {
    /// As the store keeps it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Fires => "fires",
            Kind::Not => "not",
            Kind::Situation => "situation",
        }
    }

    pub fn parse(name: &str) -> Option<Kind> {
        [Kind::Fires, Kind::Not, Kind::Situation]
            .into_iter()
            .find(|k| k.name() == name)
    }
}

/// A moment's text in the pieces it's read in: the whole, then each of its
/// sentences or clauses longer than a few words, up to `MOST_CLAUSES`,
/// when there's more than one. Split after `.`, `!` or `?` and a space, at
/// new lines, and at `;` and a space.
pub fn clauses(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let cut = match c {
            '\n' => Some((i, i + 1)),
            '.' | '!' | '?' | ';' => match chars.peek() {
                Some(&(j, n)) if n.is_whitespace() && n != '\n' => {
                    Some((if c == ';' { i } else { i + 1 }, j))
                }
                _ => None,
            },
            _ => None,
        };
        if let Some((end, next)) = cut {
            parts.push(&text[start..end]);
            start = next;
            // The spaces after it go with the cut.
            while let Some(&(j, n)) = chars.peek() {
                if n.is_whitespace() {
                    chars.next();
                    start = j + n.len_utf8();
                } else {
                    break;
                }
            }
        }
    }
    parts.push(&text[start.min(text.len())..]);
    let parts: Vec<&str> = parts
        .into_iter()
        .map(str::trim)
        .filter(|p| p.chars().count() > SHORTEST_CLAUSE)
        .collect();
    let mut out = vec![text];
    if parts.len() > 1 {
        out.extend(parts.into_iter().take(MOST_CLAUSES));
    }
    out
}

/// A moment's vectors: its whole text's and each clause's (`clauses`).
pub fn moment(text: &str) -> Vec<Vector> {
    clauses(text).into_iter().map(embed::embed).collect()
}

/// How closely a moment reads like an owner: the mean of the `CLOSEST`
/// highest similarities between any of the moment's vectors and each of
/// the owner's examples. 0 with no examples.
pub fn score(moment: &[Vector], examples: &[Vector]) -> f32 {
    score_without(moment, examples, None)
}

/// `score`, leaving one example out: for an example scored against the
/// rest of its own.
fn score_without(moment: &[Vector], examples: &[Vector], left_out: Option<usize>) -> f32 {
    let mut best = [f32::NEG_INFINITY; CLOSEST];
    let mut n = 0;
    for (i, e) in examples.iter().enumerate() {
        if Some(i) == left_out {
            continue;
        }
        let s = moment
            .iter()
            .map(|m| embed::cosine(m, e))
            .fold(f32::NEG_INFINITY, f32::max);
        n += 1;
        // Keep the highest few, highest first.
        if let Some(at) = best.iter().position(|b| s > *b) {
            best.copy_within(at..CLOSEST - 1, at + 1);
            best[at] = s;
        }
    }
    let n = n.min(CLOSEST);
    if n == 0 {
        return 0.0;
    }
    best[..n].iter().sum::<f32>() / n as f32
}

/// One owner, ready to be matched: its examples' vectors (those it applies
/// at, and its own words of when) and its floor.
#[derive(Clone, Debug)]
pub struct Matchable<K> {
    pub owner: K,
    pub examples: Vec<Vector>,
    pub floor: f32,
}

/// An owner found for a moment, with its score.
#[derive(Clone, Debug, PartialEq)]
pub struct Found<K> {
    pub owner: K,
    pub score: f32,
}

/// The owners a moment reads like, the closest first: those whose score is
/// at least their floor, and higher than the moment's against the bank of
/// ordinary moments (`ordinary`), so a moment of ordinary work gives none;
/// `MOST_FOUND` at most.
pub fn find<K: Clone>(
    moment: &[Vector],
    owners: &[Matchable<K>],
    ordinary: &[Vector],
) -> Vec<Found<K>> {
    let mut found = ranked(moment, owners, ordinary);
    found.truncate(MOST_FOUND);
    found
}

/// Every owner a moment reads like, as `find` has them, the closest first:
/// for a caller that takes the closest of each kind of owner apart.
pub fn ranked<K: Clone>(
    moment: &[Vector],
    owners: &[Matchable<K>],
    ordinary: &[Vector],
) -> Vec<Found<K>> {
    if moment.is_empty() {
        return Vec::new();
    }
    let usual = if ordinary.is_empty() {
        f32::NEG_INFINITY
    } else {
        score(moment, ordinary)
    };
    let mut found: Vec<Found<K>> = owners
        .iter()
        .filter(|o| !o.examples.is_empty())
        .map(|o| (o, score(moment, &o.examples)))
        .filter(|(o, s)| *s >= o.floor && *s > usual)
        .map(|(o, score)| Found {
            owner: o.owner.clone(),
            score,
        })
        .collect();
    found.sort_by(|a, b| b.score.total_cmp(&a.score));
    found
}

/// An owner's floor, set from its examples: the lowest score that keeps
/// out every one of `against` (its near-misses and a sample of the
/// ordinary bank, each a moment's vectors), unless that would keep out more
/// than a third of its own examples, each scored against the rest
/// (`fires`, each a moment's vectors, the first `fires.len()` of
/// `examples`): then the score that keeps two thirds of them in. Between
/// `LOWEST` and `HIGHEST`; `FLOOR` with too few examples to tell.
pub fn floor(examples: &[Vector], fires: &[Vec<Vector>], against: &[Vec<Vector>]) -> f32 {
    if fires.len() < FEWEST || examples.len() < fires.len() {
        return FLOOR;
    }
    let mut own: Vec<f32> = fires
        .iter()
        .enumerate()
        .map(|(i, m)| score_without(m, examples, Some(i)))
        .collect();
    own.sort_by(f32::total_cmp);
    let kept = own[((own.len() as f32) * (1.0 - KEEP)) as usize];
    let out = against
        .iter()
        .map(|m| score(m, examples))
        .fold(f32::NEG_INFINITY, f32::max)
        + ABOVE;
    let f = if out.is_finite() { out.min(kept) } else { kept };
    if f.is_finite() {
        f.clamp(LOWEST, HIGHEST)
    } else {
        FLOOR
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_moment_is_read_whole_and_clause_by_clause() {
        let t = "The tests fail on main. I didn't write that test!\nShould I change it; or ask Sam first? ok.";
        assert_eq!(
            clauses(t),
            [
                t,
                "The tests fail on main.",
                "I didn't write that test!",
                "Should I change it",
                "or ask Sam first?"
            ]
        );
        assert_eq!(clauses("One short sentence."), ["One short sentence."]);
        assert_eq!(clauses(""), [""]);
        let many = "This is one sentence here. ".repeat(20);
        assert_eq!(clauses(&many).len(), 1 + MOST_CLAUSES);
        // A dot in a name or a number doesn't end a sentence.
        assert_eq!(clauses("Read src/main.rs and v1.2.3 now").len(), 1);
    }

    #[test]
    fn a_score_is_the_mean_of_the_closest_three() {
        let m = moment("Run the tests before you say it's done.");
        let near = [
            "Run the tests before saying it's done.",
            "Check the tests pass before you finish.",
            "Before handing back, run the test suite.",
        ]
        .map(embed::embed);
        let far = ["What's for lunch?", "The weather is nice today."].map(embed::embed);
        let all: Vec<Vector> = near.iter().chain(&far).copied().collect();
        assert!(score(&m, &all) > score(&m, &far) + 0.2);
        assert_eq!(score(&m, &[]), 0.0);
        assert!(score(&[], &all) <= 0.0);
        // With fewer than three, the mean of those there are.
        let one = score(&m, &near[..1]);
        assert!((one - embed::cosine(&m[0], &near[0])).abs() < 1e-6);
    }

    #[test]
    fn owners_are_found_above_their_floor_and_the_ordinary_two_at_most() {
        let lines = |texts: &[&str]| texts.iter().map(|t| embed::embed(t)).collect::<Vec<_>>();
        let owners = vec![
            Matchable {
                owner: 1,
                examples: lines(&[
                    "Ask before adding a dependency.",
                    "Should I add a new library for this?",
                    "I'm going to pull in a package for dates.",
                ]),
                floor: 0.4,
            },
            Matchable {
                owner: 2,
                examples: lines(&[
                    "The request could mean two things.",
                    "Not sure whether they want a page or a section.",
                    "That ask is ambiguous.",
                ]),
                floor: 0.4,
            },
            Matchable {
                owner: 3,
                examples: Vec::new(),
                floor: 0.0,
            },
        ];
        let ordinary = lines(&["Thanks!", "Reading the router now.", "Good morning."]);
        let found = find(
            &moment("I'll add a package to parse the dates."),
            &owners,
            &ordinary,
        );
        assert_eq!(found.first().map(|f| f.owner), Some(1));
        assert!(found.len() <= MOST_FOUND);
        assert!(find(&moment("Thanks, good morning!"), &owners, &ordinary).is_empty());
        assert!(find::<i32>(&[], &owners, &ordinary).is_empty());
        // Above its floor only.
        let high = vec![Matchable {
            floor: 0.99,
            ..owners[0].clone()
        }];
        assert!(
            find(
                &moment("I'll add a package to parse the dates."),
                &high,
                &[]
            )
            .is_empty()
        );
    }

    #[test]
    fn a_floor_keeps_near_misses_out_within_its_bounds() {
        let fires: Vec<&str> = vec![
            "Should I add a new library for dates?",
            "I'm about to install a package for parsing.",
            "Pulling in a dependency to handle retries.",
            "Let me add lodash to the project.",
            "I'll add a crate for the HTTP client.",
            "Adding a new npm package for this.",
        ];
        let examples: Vec<Vector> = fires.iter().map(|t| embed::embed(t)).collect();
        let own: Vec<Vec<Vector>> = fires.iter().map(|t| moment(t)).collect();
        let near = vec![moment("Updating the README's install section.")];
        let f = floor(&examples, &own, &near);
        assert!((LOWEST..=HIGHEST).contains(&f), "{f}");
        // The near-miss is kept out, unless that would keep out more than a
        // third of its own examples (or the floor is as low as it goes).
        let kept = own
            .iter()
            .enumerate()
            .filter(|(i, m)| score_without(m, &examples, Some(*i)) >= f)
            .count();
        assert!(score(&near[0], &examples) < f || kept * 3 >= own.len() * 2 || f == LOWEST);
        assert_eq!(floor(&examples[..2], &own[..2], &near), FLOOR);
        assert_eq!(floor(&[], &own, &near), FLOOR);
        let none = floor(&examples, &own, &[]);
        assert!((LOWEST..=HIGHEST).contains(&none));
    }

    #[test]
    fn owners_have_names_kelve_reads_back() {
        for o in [Owner::Line(12), Owner::Character("when_praised".into())] {
            assert_eq!(Owner::parse(&o.name()), Some(o));
        }
        for bad in ["line/x", "character/", "x/1", "line", ""] {
            assert_eq!(Owner::parse(bad), None, "{bad}");
        }
        for k in [Kind::Fires, Kind::Not, Kind::Situation] {
            assert_eq!(Kind::parse(k.name()), Some(k));
        }
    }
}
