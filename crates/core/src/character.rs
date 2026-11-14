//! The character: who the person's agent is, its name as they gave it and
//! its character as they wrote it in its file ("Who is …?"), kept as
//! written, with the voice of what they wrote after `say`, `ask` and
//! `think` in their flows. Given to the agent as one short paragraph as a
//! session starts (`paragraph`), for how it talks; research says a sketch
//! alone barely moves what it does. Also its look, drawn by kelve's model
//! from their description. No IO, and nothing panics on bad input.

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::LazyLock;
use ts_rs::TS;

use crate::flow::{LineKind, Names, Verb, parse};
use crate::text::{clip, re};

/// What kelve calls the agent: the name the person gave it, or, until
/// they've given one, "your agent". It has no name of its own.
pub fn called(name: &str) -> &str {
    match name.trim() {
        "" => "your agent",
        n => n,
    }
}

/// `{name}` in kelve's words, filled with what the agent is called
/// ([`called`]): "Your agent" where it starts a sentence or a comment.
pub fn fill(text: &str, name: &str) -> String {
    let called = called(name);
    let mut out = String::with_capacity(text.len());
    for (i, part) in text.split("{name}").enumerate() {
        if i > 0 {
            let before = out.trim_end();
            let starts = before.is_empty() || before.ends_with(['.', '?', '#', '"', '“']);
            if starts && name.trim().is_empty() {
                out.push_str("Your agent");
            } else {
                out.push_str(called);
            }
        }
        out.push_str(part);
    }
    out
}

/// Their answers in its file, in the order written: each
/// prompt, in small letters, and its answer. A prompt answered twice keeps
/// its place and the last answer; one with no answer is left out.
pub fn answers(file: &str) -> Vec<(String, String)> {
    let names = Names::new(&[], &[], None, true);
    let flow = parse(file, &names);
    let mut out: Vec<(String, String)> = Vec::new();
    for l in &flow.lines {
        let (Some(key), words) = (&l.key, l.words.trim()) else {
            continue;
        };
        let words = crate::flow::uncommented(words).trim();
        if l.kind != LineKind::Key || words.is_empty() {
            continue;
        }
        match out.iter_mut().find(|(k, _)| k == key) {
            Some(had) => had.1 = words.to_string(),
            None => out.push((key.clone(), words.to_string())),
        }
    }
    out
}

/// The most of their own words given as their voice, and how long each.
const MOST_VOICE: usize = 4;
const VOICE_LEN: usize = 120;

/// What they wrote after `say`, `ask` and `think` in their flows, word for
/// word, the latest flows first: how they word things to people. Each once.
pub fn voice(flows: &[&str]) -> Vec<String> {
    let names = Names::default();
    let mut out: Vec<String> = Vec::new();
    for text in flows {
        for l in parse(text, &names).lines {
            if l.kind != LineKind::Step
                || l.inferred
                || !matches!(l.verb, Some(Verb::Say | Verb::Ask | Verb::Think))
            {
                continue;
            }
            let w = l.words.split_whitespace().collect::<Vec<_>>().join(" ");
            if w.chars().count() >= 3 && !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out.truncate(MOST_VOICE);
    out.iter().map(|w| clip(w, VOICE_LEN)).collect()
}

/// The most the paragraph takes, in characters.
pub const MOST_PARAGRAPH: usize = 600;

/// The character as one short paragraph for the session's start, said to
/// the agent: its name, once they've given it one, their answers, and how
/// they word things. Empty when they've written nothing of it. Secrets
/// stripped.
pub fn paragraph(name: &str, file: &str, voice: &[String]) -> String {
    let answers = answers(file);
    let said: Vec<String> = answers
        .iter()
        .map(|(k, a)| {
            if k == "a thing it always says" {
                format!("{k}: “{}”", a.trim_end_matches('.'))
            } else {
                format!("{k}: {a}")
            }
        })
        .collect();
    if said.is_empty() && voice.is_empty() {
        return String::new();
    }
    let mut parts = Vec::new();
    if !name.trim().is_empty() {
        parts.push(format!("You're {}.", name.trim()));
    }
    if !said.is_empty() {
        parts.push(format!(
            "How you talk, from the character they gave you: {}.",
            said.join("; ")
        ));
    }
    if !voice.is_empty() {
        let quoted: Vec<String> = voice.iter().map(|v| format!("“{v}”")).collect();
        parts.push(format!(
            "When you write to people, word it as they do: {}.",
            quoted.join(", ")
        ));
    }
    parts.push("This is how you sound; it never changes what they've asked for.".to_string());
    crate::redact::redact(&clip(&parts.join(" "), MOST_PARAGRAPH))
}

// ---------------------------------------------------------------- its look

/// How the agent looks: a small figure, as the art draws one. An 11 by 11
/// grid (`.` nothing, `#` its body, `d` darker, `l` light), the three
/// colours of body, dark and light, and where its eyes sit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Look {
    pub rows: Vec<String>,
    pub colours: Vec<String>,
    pub eye_row: u8,
    pub eye_columns: Vec<u8>,
}

/// The size of a look's grid.
pub const GRID: usize = 11;

static COLOUR: LazyLock<Regex> = LazyLock::new(|| re(r"^#[0-9a-fA-F]{6}$"));

impl Look {
    /// Checks a look's shape: why not, in a sentence the model can act on.
    pub fn check(&self) -> Result<(), String> {
        if self.rows.len() != GRID
            || self.rows.iter().any(|r| {
                r.chars().count() != GRID || !r.chars().all(|c| matches!(c, '.' | '#' | 'd' | 'l'))
            })
        {
            return Err(format!(
                "Give rows: {GRID} strings of {GRID} characters, each one of . # d l."
            ));
        }
        if self.colours.len() != 3 || !self.colours.iter().all(|c| COLOUR.is_match(c)) {
            return Err("Give colours: three, each #rrggbb.".into());
        }
        let row = usize::from(self.eye_row);
        let body = |r: usize, c: usize| {
            self.rows
                .get(r)
                .and_then(|s| s.chars().nth(c))
                .is_some_and(|ch| ch != '.')
        };
        let fits = self.eye_columns.len() == 2
            && self.eye_columns[0] != self.eye_columns[1]
            && self.eye_columns.iter().all(|&c| body(row, usize::from(c)));
        if !fits {
            return Err(
                "Put the eyes on its body: eyeRow a row of the grid, and eyeColumns two columns where that row is filled."
                    .into(),
            );
        }
        if self
            .rows
            .iter()
            .flat_map(|r| r.chars())
            .filter(|c| *c != '.')
            .count()
            < 20
        {
            return Err("Fill more of the grid: the figure is too small to see.".into());
        }
        Ok(())
    }

    pub fn schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "rows": { "type": "array", "items": { "type": "string" } },
                "colours": { "type": "array", "items": { "type": "string" } },
                "eyeRow": { "type": "integer" },
                "eyeColumns": { "type": "array", "items": { "type": "integer" } },
            },
            "required": ["rows", "colours", "eyeRow", "eyeColumns"],
        })
    }
}

/// The `look` job's material: their description of the agent.
pub fn look_material(description: &str) -> Value {
    json!({ "description": clip(description.trim(), 500) })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const DOT: &str = "# Who is Pip? Answer any, skip any.\nvoice: dry, few words\nhumour: deadpan\nlikes: a tidy diff\ncan't stand: queues\nwhen praised: changes the subject\nwhen it's wrong: says so, once\na thing it always says: Right then.\nno colon here\n: a colon first\n  likes:   two spaces   # a comment\n";

    #[test]
    fn the_file_is_read_as_written() {
        let a = answers(DOT);
        assert_eq!(a[0], ("voice".to_string(), "dry, few words".to_string()));
        assert_eq!(
            a.iter().find(|(k, _)| k == "likes").unwrap().1,
            "two spaces",
            "the last answer stands, its comment left out"
        );
        assert!(!a.iter().any(|(k, _)| k.is_empty()));
        assert!(answers("").is_empty());
    }

    #[test]
    fn the_paragraph_says_who_it_is_and_how_they_word_things() {
        let voice = voice(&[
            "read terms.md\nask Sam: how much, and from when?\nsay: Done. 2% once.\nfix it\nthink: hm",
            "say: Done. 2% once.",
        ]);
        assert_eq!(voice, ["how much, and from when?", "Done. 2% once."]);
        let p = paragraph("Pip", DOT, &voice);
        assert!(p.starts_with("You're Pip. How you talk, from the character they gave you: voice: dry, few words; humour: deadpan; likes: two spaces; can't stand: queues; when praised: changes the subject; when it's wrong: says so, once; a thing it always says: “Right then”."), "{p}");
        assert!(
            p.contains("word it as they do: “how much, and from when?”, “Done. 2% once.”."),
            "{p}"
        );
        assert!(p.chars().count() <= MOST_PARAGRAPH);
        assert_eq!(paragraph("", "", &[]), "");
        // Before it has a name, it's told none.
        assert!(
            paragraph("", "voice: calm", &[]).starts_with("How you talk, from the character"),
            "{}",
            paragraph("", "voice: calm", &[])
        );
        let secret = paragraph(
            "Pip",
            "voice: ghp_abcdefghijklmnopqrstuvwxyz0123456789",
            &[],
        );
        assert!(
            !secret.contains("ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
            "{secret}"
        );
    }

    #[test]
    fn a_look_is_checked_for_its_shape() {
        let rows: Vec<String> = [
            "...........",
            "...#####...",
            "..#l#####..",
            ".#l#######.",
            ".#########.",
            ".#########.",
            ".#########.",
            ".#########.",
            "..ddddddd..",
            "..dd...dd..",
            "...........",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let look = Look {
            rows: rows.clone(),
            colours: vec!["#e8684a".into(), "#c44d33".into(), "#f6a48d".into()],
            eye_row: 4,
            eye_columns: vec![3, 7],
        };
        assert_eq!(look.check(), Ok(()));
        assert!(
            Look {
                eye_columns: vec![0, 7],
                ..look.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            Look {
                eye_row: 200,
                ..look.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            Look {
                colours: vec!["red".into()],
                ..look.clone()
            }
            .check()
            .is_err()
        );
        let mut bad = rows;
        bad[0] = "x".into();
        assert!(Look { rows: bad, ..look }.check().is_err());
    }

    #[test]
    fn the_agent_is_called_by_its_name_or_your_agent() {
        assert_eq!(called(" Pip "), "Pip");
        assert_eq!(called(""), "your agent");
        assert_eq!(
            fill("Give {name} a character.", "Pip"),
            "Give Pip a character."
        );
        assert_eq!(
            fill("Give {name} a character.", ""),
            "Give your agent a character."
        );
        assert_eq!(fill("Who is {name}?", ""), "Who is your agent?");
        assert_eq!(
            fill("# {name} does what you write. {name} reads.", ""),
            "# Your agent does what you write. Your agent reads."
        );
        assert_eq!(fill("{name}'s room", "Pip"), "Pip's room");
    }
}
