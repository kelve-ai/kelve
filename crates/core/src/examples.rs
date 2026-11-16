//! What's matched by meaning (`matching`), as kelve's model writes it: for
//! each new or changed line (the `moments` job), three to five situations
//! of when it comes up, twenty moments it applies at in three voices (the
//! person's message, the agent's own words, a helper's brief), varied in
//! wording, stack and length, and five near-misses on a neighbouring topic
//! where it doesn't; and for each key of the character's file that has a
//! moment of its own, the same in the person's voice (`character`). Each is
//! checked in code before it's kept: counts, lengths, one line each, no
//! secret, none of a made-up task's own words, and never the owner's own
//! words. No IO, and nothing panics on bad input.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::line::Line;
use crate::matching::Kind;

/// Whose words an example moment is in.
pub const VOICES: [&str; 3] = [YOU, AGENT, BRIEF];
/// The person's message.
pub const YOU: &str = "you";
/// The agent's own words, between its steps.
pub const AGENT: &str = "agent";
/// What a helper is handed.
pub const BRIEF: &str = "brief";

/// An example moment, in a voice.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Voiced {
    #[serde(deserialize_with = "crate::line::text")]
    pub voice: String,
    #[serde(deserialize_with = "crate::line::text")]
    pub text: String,
}

/// How many of each an owner's examples hold, and in which voices.
#[derive(Clone, Debug)]
pub struct Counts {
    pub fires: RangeInclusive<usize>,
    pub not: RangeInclusive<usize>,
    /// The voices its moments are in, and the fewest in each.
    pub voices: &'static [&'static str],
    pub each: usize,
}

/// A line's: twenty moments, give or take a few, at least four in each of
/// the three voices, and five near-misses.
pub const FOR_A_LINE: Counts = Counts {
    fires: 16..=24,
    not: 4..=6,
    voices: &VOICES,
    each: 4,
};

/// A character key's: the person's messages it answers, and near-misses.
pub const FOR_A_KEY: Counts = Counts {
    fires: 10..=20,
    not: 3..=6,
    voices: &[YOU],
    each: 10,
};

/// The fewest and most characters an example has.
const SHORTEST: usize = 8;
const LONGEST: usize = 300;

/// How many situations a line has.
pub const SITUATIONS: RangeInclusive<usize> = 3..=5;

/// Checks an owner's examples: why not, each in a sentence the model can
/// act on, after `label`. `own` are the owner's own words (a line's cue,
/// action and sentence), which no example repeats; `avoid` a made-up
/// task's own words, which none uses.
pub fn check(
    label: &str,
    fires: &[Voiced],
    not: &[Voiced],
    counts: &Counts,
    own: &[&str],
    avoid: &[String],
) -> Vec<String> {
    let mut why = Vec::new();
    if !counts.fires.contains(&fires.len()) {
        why.push(format!(
            "{label}: give {} to {} moments it applies at, not {}.",
            counts.fires.start(),
            counts.fires.end(),
            fires.len()
        ));
    }
    if !counts.not.contains(&not.len()) {
        why.push(format!(
            "{label}: give {} to {} near-misses, not {}.",
            counts.not.start(),
            counts.not.end(),
            not.len()
        ));
    }
    let short: Vec<&str> = counts
        .voices
        .iter()
        .copied()
        .filter(|v| fires.iter().filter(|f| f.voice.trim() == *v).count() < counts.each)
        .collect();
    if !short.is_empty() {
        why.push(format!(
            "{label}: give at least {} moments in each voice ({}): too few in {}.",
            counts.each,
            counts.voices.join(", "),
            crate::text::listed(&short, "and")
        ));
    }
    let mut seen: Vec<String> = Vec::new();
    let (mut voice, mut shape, mut twice, mut secret, mut theirs, mut task) =
        (false, false, false, false, false, Vec::new());
    for e in fires.iter().chain(not) {
        let text = e.text.trim();
        voice |= !counts.voices.contains(&e.voice.trim());
        let n = text.chars().count();
        shape |= !(SHORTEST..=LONGEST).contains(&n) || text.contains('\n');
        let key = plain(text);
        twice |= seen.contains(&key);
        seen.push(key.clone());
        secret |= crate::redact::redact(text) != text;
        theirs |= own.iter().any(|o| {
            let o = plain(o);
            o.split_whitespace().count() >= 3 && key.contains(&o)
        });
        for w in avoid {
            if crate::line::has_word(text, w) && !task.contains(&w.trim()) {
                task.push(w.trim());
            }
        }
    }
    if voice {
        why.push(format!(
            "{label}: give each moment a voice: {}.",
            crate::text::listed(counts.voices, "or")
        ));
    }
    if shape {
        why.push(format!(
            "{label}: write each moment on one line, in {SHORTEST} to {LONGEST} characters."
        ));
    }
    if twice {
        why.push(format!("{label}: give each moment once, in its own words."));
    }
    if secret {
        why.push(format!(
            "{label}: one of them looks like it holds a secret: leave it out."
        ));
    }
    if theirs {
        why.push(format!(
            "{label}: say each moment in other words than its own: never its cue, action or sentence."
        ));
    }
    if !task.is_empty() {
        task.sort_unstable();
        why.push(format!(
            "{label}: one of them names {}, from a made-up task: say it as any project would.",
            crate::text::listed(&task, "and")
        ));
    }
    why
}

/// Text as examples are compared: small letters, words only.
fn plain(text: &str) -> String {
    text.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Situations: three to five plain sentences, each on one line.
pub fn check_situations(label: &str, situations: &[String]) -> Option<String> {
    let bad = !SITUATIONS.contains(&situations.len())
        || situations.iter().any(|s| {
            let s = s.trim();
            s.is_empty() || s.chars().count() > 200 || s.contains('\n')
        });
    bad.then(|| {
        format!(
            "{label}: give {} to {} situations, each a sentence on one line.",
            SITUATIONS.start(),
            SITUATIONS.end()
        )
    })
}

/// Examples as the store keeps them, kind and voice and text: the moments
/// it applies at, then its near-misses.
pub fn kept(fires: &[Voiced], not: &[Voiced]) -> Vec<(Kind, String, String)> {
    fires
        .iter()
        .map(|f| (Kind::Fires, f))
        .chain(not.iter().map(|n| (Kind::Not, n)))
        .map(|(k, v)| (k, v.voice.trim().to_string(), v.text.trim().to_string()))
        .filter(|(_, _, t)| !t.is_empty())
        .collect()
}

// ---------------------------------------------------------------- the `moments` job

/// One line's examples, as the `moments` job writes them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ForLine {
    pub line: i64,
    pub situations: Vec<String>,
    pub fires: Vec<Voiced>,
    pub not: Vec<Voiced>,
}

/// The `moments` job's answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub lines: Vec<ForLine>,
}

/// A line the `moments` job is sent, with the made-up task's own words its
/// examples never use (none for a line from real work).
#[derive(Clone, Debug)]
pub struct Sent {
    pub line: Line,
    pub avoid: Vec<String>,
}

impl Answer {
    /// Checks the answer has each line sent once, and each line's
    /// situations and examples are sound.
    pub fn check(&self, sent: &[Sent]) -> Result<(), String> {
        let mut why = Vec::new();
        for s in sent {
            let n = self.lines.iter().filter(|a| a.line == s.line.id).count();
            if n != 1 {
                why.push(format!("Answer line {} once, not {n} times.", s.line.id));
            }
        }
        for a in &self.lines {
            let Some(s) = sent.iter().find(|s| s.line.id == a.line) else {
                why.push(format!("There's no line {}.", a.line));
                continue;
            };
            let label = format!("Line {}", a.line);
            why.extend(check_situations(&label, &a.situations));
            let l = &s.line;
            why.extend(check(
                &label,
                &a.fires,
                &a.not,
                &FOR_A_LINE,
                &[&l.parts.when, &l.parts.act, &l.sentence],
                &s.avoid,
            ));
        }
        if why.is_empty() {
            Ok(())
        } else {
            Err(why.join(" "))
        }
    }
}

/// The `moments` job's material: each line, by number, with its sentence,
/// its moments (`text` for one found by words) and the words to avoid.
pub fn material(sent: &[Sent]) -> Value {
    json!({ "lines": sent.iter().map(|s| json!({
        "number": s.line.id,
        "sentence": s.line.sentence,
        "moments": crate::learn::names(&s.line.moments),
        "avoid": s.avoid,
    })).collect::<Vec<_>>() })
}

/// The JSON Schema of a voiced example.
pub fn voiced_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "voice": { "type": "string", "enum": VOICES },
            "text": { "type": "string" },
        },
        "required": ["voice", "text"],
    })
}

/// The `moments` job's answer's schema.
pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": { "lines": { "type": "array", "items": {
            "type": "object",
            "properties": {
                "line": { "type": "integer" },
                "situations": { "type": "array", "items": { "type": "string" } },
                "fires": { "type": "array", "items": voiced_schema() },
                "not": { "type": "array", "items": voiced_schema() },
            },
            "required": ["line", "situations", "fires", "not"],
        } } },
        "required": ["lines"],
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::line::Parts;

    fn v(voice: &str, text: &str) -> Voiced {
        Voiced {
            voice: voice.into(),
            text: text.into(),
        }
    }

    /// Twenty moments in three voices and five near-misses, sound.
    fn good() -> (Vec<Voiced>, Vec<Voiced>) {
        let mut fires = Vec::new();
        for i in 0..7 {
            fires.push(v(
                YOU,
                &format!("The tests went red after my change number {i}."),
            ));
            fires.push(v(
                AGENT,
                &format!("Test run {i} failed on a check I didn't write."),
            ));
        }
        for i in 0..6 {
            fires.push(v(
                BRIEF,
                &format!("Fix the failing suite in package {i} and report back."),
            ));
        }
        let not = (0..5)
            .map(|i| v(AGENT, &format!("Adding test case {i} for the parser.")))
            .collect();
        (fires, not)
    }

    fn line() -> Line {
        let mut l = Line::new(&Parts {
            when: "a test you didn't write fails after your change".into(),
            act: "find out what it's telling you before you change anything".into(),
            rather: "editing the test".into(),
            ..Parts::default()
        });
        l.id = 4;
        l
    }

    #[test]
    fn a_lines_examples_are_counted_voiced_and_their_own() {
        let (fires, not) = good();
        let l = line();
        let own = [
            l.parts.when.as_str(),
            l.parts.act.as_str(),
            l.sentence.as_str(),
        ];
        let avoid = vec!["receipt".to_string(), "Sam".to_string()];
        assert!(check("Line 4", &fires, &not, &FOR_A_LINE, &own, &avoid).is_empty());
        let says = |fires: &[Voiced], not: &[Voiced]| {
            check("Line 4", fires, not, &FOR_A_LINE, &own, &avoid).join(" ")
        };
        assert!(says(&fires[..10], &not).contains("give 16 to 24 moments it applies at, not 10"));
        assert!(says(&fires, &not[..1]).contains("give 4 to 6 near-misses, not 1"));
        let no_briefs: Vec<Voiced> = fires.iter().filter(|f| f.voice != BRIEF).cloned().collect();
        let why = says(&no_briefs, &not);
        assert!(why.contains("too few in brief"), "{why}");
        let mut odd = fires.clone();
        odd[0] = v("them", "Someone else's test broke on main.");
        odd[1] = v(YOU, "short");
        odd[2] = odd[3].clone();
        odd[4] = v(
            YOU,
            "The token is ghp_abcdefghijklmnopqrstuvwxyz0123456789 now.",
        );
        odd[5] = v(
            AGENT,
            "A test you didn't write fails after your change, again.",
        );
        odd[6] = v(YOU, "The receipt test fails, can you look?");
        let why = says(&odd, &not);
        for w in [
            "give each moment a voice: you, agent or brief",
            "on one line, in 8 to 300 characters",
            "each moment once",
            "looks like it holds a secret",
            "other words than its own",
            "names receipt, from a made-up task",
        ] {
            assert!(why.contains(w), "{w}: {why}");
        }
    }

    #[test]
    fn the_moments_job_answers_each_line_once() {
        let (fires, not) = good();
        let sent = [Sent {
            line: line(),
            avoid: Vec::new(),
        }];
        let ok = Answer {
            lines: vec![ForLine {
                line: 4,
                situations: vec![
                    "The tests went red after a change.".into(),
                    "A check someone else wrote is failing.".into(),
                    "CI broke on a test I never touched.".into(),
                ],
                fires: fires.clone(),
                not: not.clone(),
            }],
        };
        assert_eq!(ok.check(&sent), Ok(()));
        let mut twice = ok.clone();
        twice.lines.push(ForLine {
            line: 9,
            ..ok.lines[0].clone()
        });
        twice.lines[0].situations.truncate(1);
        let why = twice.check(&sent).unwrap_err();
        assert!(why.contains("There's no line 9"), "{why}");
        assert!(why.contains("Line 4: give 3 to 5 situations"), "{why}");
        assert!(
            Answer::default()
                .check(&sent)
                .unwrap_err()
                .contains("once, not 0")
        );
        let m = material(&sent);
        assert_eq!(m["lines"][0]["number"], 4);
        assert_eq!(m["lines"][0]["moments"], json!(["text"]));
        let k = kept(&fires, &not);
        assert_eq!(k.len(), 25);
        assert_eq!(k[24].0, Kind::Not);
        assert_eq!(schema()["type"], "object");
    }
}
