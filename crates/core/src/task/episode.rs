//! An episode: a short scene out in the world, with Dot in it, watched and
//! never played. Its forks are the places where what Dot learnt, or who it
//! is, changes what happens; where it learnt nothing, it does what every
//! standard agent does.

use super::{Found, Problem};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// An episode as `episodes.json` lists it, made or only named.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listed {
    pub id: String,
    pub title: String,
    /// Only named: not made yet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub coming: bool,
    /// For one only named: where it will be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#where: Option<String>,
}

/// An episode.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Episode {
    /// Its folder's name.
    #[serde(skip_deserializing)]
    pub id: String,
    pub title: String,
    /// What Dot is out for. `{name}` is the character's name.
    pub goal: String,
    /// The street, room or place it's drawn in, and in a few words.
    pub set: String,
    pub r#where: String,
    /// What Dot brings home.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeps: Option<String>,
    /// Who is in it, and where they stand.
    pub cast: BTreeMap<String, Cast>,
    /// The things in the set, and how each starts: what each means is the
    /// set's own.
    #[serde(default)]
    pub props: BTreeMap<String, Value>,
    pub speaks: Speaks,
    pub beats: Vec<Beat>,
    /// How it ends: the first that holds.
    pub ends: Vec<End>,
}

/// Someone in an episode.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cast {
    pub x: f64,
    /// A person, drawn with these colours; the drawing says what each is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub human: Option<BTreeMap<String, Value>>,
    /// One of Standard's agents.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub standard: bool,
    /// Off the set until a beat shows them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

/// What Dot says aloud, and what is told of it, from who it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Speaks {
    /// Going in, and coming out, by how it talks. `flat` is Standard's;
    /// `{says}` is the thing it always says.
    pub hello: BTreeMap<String, String>,
    pub bye: BTreeMap<String, String>,
    /// `{likes}` and `{hates}`: what the person wrote.
    pub likes: String,
    pub hates: String,
    pub wrong: Told,
    pub praised: Told,
    /// The last line, when Dot has no character.
    pub flat_end: String,
}

/// A moment of character: told, when what they wrote is what it does; said,
/// when it's something it would say.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Told {
    pub does: String,
    pub says: String,
}

/// A beat: a line told, a line Dot says in its voice, or a fork.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beat {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub say: Option<String>,
    /// One of `speaks`: hello, bye, likes, hates, wrong, praised.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
    /// The moment a fork stands for, and in plain words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fork: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands: Option<String>,
    /// What Dot does, for each way through the moment.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ways: BTreeMap<String, Vec<Beat>>,
    /// What it does untrained: what every standard agent does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub standard: Vec<Beat>,
    /// What the set does: "who verb arg", a number first to wait that many
    /// milliseconds.
    #[serde(default)]
    pub show: Vec<String>,
}

/// An ending, and when: how many forks went Standard's way, and which way
/// each named fork went.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct End {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standard: Option<usize>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ways: BTreeMap<String, String>,
    pub say: String,
    #[serde(default)]
    pub show: Vec<String>,
}

/// The voices a beat may name.
const VOICES: [&str; 6] = ["hello", "bye", "likes", "hates", "wrong", "praised"];

impl Episode {
    /// The forks, in order.
    pub fn forks(&self) -> impl Iterator<Item = &Beat> {
        self.beats.iter().filter(|b| b.fork.is_some())
    }

    /// How it ends, given the way Dot went at each fork (`standard` where it
    /// learnt nothing).
    pub fn end(&self, ways: &BTreeMap<String, String>) -> Option<&End> {
        let standard = self
            .forks()
            .filter_map(|b| b.fork.as_ref())
            .filter(|f| ways.get(*f).is_none_or(|w| w == "standard"))
            .count();
        self.ends.iter().find(|e| {
            e.standard.is_none_or(|n| n == standard)
                && e.ways
                    .iter()
                    .all(|(f, w)| ways.get(f).map_or("standard", String::as_str) == w)
        })
    }

    /// Everything about it that isn't sound, each said in a sentence.
    pub fn problems(&self) -> Vec<String> {
        self.issues().into_iter().map(|p| p.says).collect()
    }

    /// Everything about it that isn't sound, each with a code, where it is
    /// and how to fix it.
    pub fn issues(&self) -> Vec<Problem> {
        let mut out = Found::new(format!("episodes/{}/episode.json", self.id));
        for (i, b) in self.beats.iter().enumerate() {
            let at = format!("/beats/{i}");
            let kinds = [b.say.is_some(), b.voice.is_some(), b.fork.is_some()];
            if kinds.iter().filter(|x| **x).count() != 1 {
                out.push(
                    "beat-kind",
                    at.clone(),
                    format!("Beat {} must be one of a line, a voice or a fork.", i + 1),
                    "Give it one of say, voice or fork.",
                );
            }
            if let Some(v) = &b.voice
                && !VOICES.contains(&v.as_str())
            {
                out.push(
                    "beat-voice-unknown",
                    format!("{at}/voice"),
                    format!("Beat {} is in a voice it hasn't got: {v}.", i + 1),
                    format!("Use one of: {}.", VOICES.join(", ")),
                );
            }
            if b.fork.is_some() && (b.ways.is_empty() || b.standard.is_empty()) {
                out.push(
                    "fork-needs-ways",
                    at.clone(),
                    format!(
                        "Beat {} is a fork, and needs its ways and Standard's.",
                        i + 1
                    ),
                    "Give it ways (a name for each, with its beats) and standard.",
                );
            }
            let inner = b.ways.values().flatten().chain(&b.standard);
            if inner
                .into_iter()
                .any(|x| x.say.is_none() || x.fork.is_some() || x.voice.is_some())
            {
                out.push(
                    "fork-ways-are-lines",
                    format!("{at}/ways"),
                    format!("Beat {}'s ways are lines told, each.", i + 1),
                    "Make every beat in its ways and standard a { say, show }.",
                );
            }
        }
        let forks: Vec<&String> = self.forks().filter_map(|b| b.fork.as_ref()).collect();
        for (i, e) in self.ends.iter().enumerate() {
            for (f, w) in &e.ways {
                let at = format!("/ends/{i}/ways/{}", super::pointer_key(f));
                let fork = self.forks().find(|b| b.fork.as_ref() == Some(f));
                match fork {
                    None => out.push(
                        "end-unknown-fork",
                        at,
                        format!("An ending turns on {f}, which isn't a fork."),
                        format!(
                            "Use one of its forks: {}.",
                            forks
                                .iter()
                                .map(|f| f.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    ),
                    Some(b) if w != "standard" && !b.ways.contains_key(w) => out.push(
                        "end-unknown-way",
                        at,
                        format!("An ending turns on {f} going {w}, which it can't."),
                        format!(
                            "Use standard or one of its ways: {}.",
                            b.ways.keys().cloned().collect::<Vec<_>>().join(", ")
                        ),
                    ),
                    _ => {}
                }
            }
            if e.standard.is_some_and(|n| n > forks.len()) {
                out.push(
                    "end-counts-too-many",
                    format!("/ends/{i}/standard"),
                    "An ending counts more forks than there are.",
                    format!("It has {} forks.", forks.len()),
                );
            }
        }
        match self.ends.last() {
            Some(e) if e.standard.is_none() && e.ways.is_empty() => {}
            _ => out.push(
                "last-end-has-condition",
                format!("/ends/{}", self.ends.len().saturating_sub(1)),
                "The last ending must hold always.",
                "Take standard and ways out of the last ending, or add one after it with neither.",
            ),
        }
        out.done()
    }
}
