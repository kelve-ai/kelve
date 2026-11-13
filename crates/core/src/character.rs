//! The character: who the person's agent is, as they wrote it in "Who is
//! Dot?", kept as written, with the voice of what they wrote after `say`,
//! `ask` and `think` in their flows. Given to the agent as one short
//! paragraph as a session starts (`paragraph`), for how it talks; research
//! says a sketch alone barely moves what it does. Also its look, drawn by
//! kelve's model from their description, and the lines it says in an
//! episode, in its voice. No IO, and nothing panics on bad input.

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::LazyLock;
use ts_rs::TS;

use crate::flow::{LineKind, Names, Verb, parse};
use crate::text::{clip, re};

/// The name the agent has until the person gives it another.
pub const NAME: &str = "Dot";

/// Their answers in a "Who is Dot?" file, in the order written: each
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
/// the agent: its name, their answers, and how they word things. Empty when
/// they've written nothing of it. Secrets stripped.
pub fn paragraph(name: &str, file: &str, voice: &[String]) -> String {
    let name = if name.trim().is_empty() {
        NAME
    } else {
        name.trim()
    };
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
    let mut out = format!("You're {name}.");
    if !said.is_empty() {
        out.push_str(&format!(
            " How you talk, from the character they gave you: {}.",
            said.join("; ")
        ));
    }
    if !voice.is_empty() {
        let quoted: Vec<String> = voice.iter().map(|v| format!("“{v}”")).collect();
        out.push_str(&format!(
            " When you write to people, word it as they do: {}.",
            quoted.join(", ")
        ));
    }
    out.push_str(" This is how you sound; it never changes what they've asked for.");
    crate::redact::redact(&clip(&out, MOST_PARAGRAPH))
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

// ---------------------------------------------------------------- its voice

/// What the agent says aloud in an episode, in its voice: going in, coming
/// out, at what it likes and can't stand, when it's wrong, and when it's
/// praised.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Voiced {
    pub hello: String,
    pub bye: String,
    pub likes: String,
    pub hates: String,
    pub wrong: String,
    pub praised: String,
}

/// The most a line said aloud takes.
pub const MOST_SPOKEN: usize = 140;

impl Voiced {
    fn all(&self) -> [(&'static str, &str); 6] {
        [
            ("hello", &self.hello),
            ("bye", &self.bye),
            ("likes", &self.likes),
            ("hates", &self.hates),
            ("wrong", &self.wrong),
            ("praised", &self.praised),
        ]
    }

    /// Checks each line: there, one line, short, plain.
    pub fn check(&self) -> Result<(), String> {
        let mut why = Vec::new();
        for (name, text) in self.all() {
            let t = text.trim();
            if t.is_empty() {
                why.push(format!("Give {name} a line."));
            } else if t.chars().count() > MOST_SPOKEN || t.contains('\n') {
                why.push(format!(
                    "Keep {name} to one line of {MOST_SPOKEN} characters."
                ));
            } else if t.contains(['<', '>', '{', '}']) || t.contains("](") {
                why.push(format!("Write {name} as plain words."));
            }
        }
        if why.is_empty() {
            Ok(())
        } else {
            Err(why.join(" "))
        }
    }

    pub fn schema() -> Value {
        let s = json!({ "type": "string" });
        json!({
            "type": "object",
            "properties": {
                "hello": s, "bye": s, "likes": s, "hates": s, "wrong": s, "praised": s,
            },
            "required": ["hello", "bye", "likes", "hates", "wrong", "praised"],
        })
    }
}

/// The `voice` job's material: the character as written, its name, how
/// they word things, and the episode: where it is, the goal, its beats in
/// order, and where the agent speaks.
pub fn voice_material(
    name: &str,
    file: &str,
    voice: &[String],
    episode: &crate::task::Episode,
) -> Value {
    let name = if name.trim().is_empty() {
        NAME
    } else {
        name.trim()
    };
    let beats: Vec<String> = episode
        .beats
        .iter()
        .filter_map(|b| {
            b.say
                .clone()
                .or_else(|| b.stands.clone())
                .or_else(|| b.voice.as_ref().map(|v| format!("({name} speaks: {v})")))
        })
        .map(|s| s.replace("{name}", name))
        .collect();
    json!({
        "name": name,
        "character": file,
        "theirWords": voice,
        "episode": {
            "title": episode.title,
            "where": episode.r#where,
            "goal": episode.goal.replace("{name}", name),
            "beats": beats,
            "likes": answers(file).into_iter().find(|(k, _)| k == "likes").map(|(_, a)| a).unwrap_or_default(),
            "hates": answers(file).into_iter().find(|(k, _)| k == "can't stand").map(|(_, a)| a).unwrap_or_default(),
        },
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const DOT: &str = "# Who is Dot? Answer any, skip any.\nvoice: dry, few words\nhumour: deadpan\nlikes: a tidy diff\ncan't stand: queues\nwhen praised: changes the subject\nwhen it's wrong: says so, once\na thing it always says: Right then.\nno colon here\n: a colon first\n  likes:   two spaces   # a comment\n";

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
        let p = paragraph("Dot", DOT, &voice);
        assert!(p.starts_with("You're Dot. How you talk, from the character they gave you: voice: dry, few words; humour: deadpan; likes: two spaces; can't stand: queues; when praised: changes the subject; when it's wrong: says so, once; a thing it always says: “Right then”."), "{p}");
        assert!(
            p.contains("word it as they do: “how much, and from when?”, “Done. 2% once.”."),
            "{p}"
        );
        assert!(p.chars().count() <= MOST_PARAGRAPH);
        assert_eq!(paragraph("", "", &[]), "");
        assert!(paragraph("", "voice: calm", &[]).starts_with("You're Dot."));
        let secret = paragraph(
            "Dot",
            "voice: ghp_abcdefghijklmnopqrstuvwxyz0123456789",
            &[],
        );
        assert!(
            !secret.contains("ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
            "{secret}"
        );
    }

    #[test]
    fn a_look_and_a_voice_are_checked_for_their_shape() {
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
        let v = Voiced {
            hello: "Right then. Dinner.".into(),
            bye: "Booked.".into(),
            likes: "A tidy menu.".into(),
            hates: "A queue. Naturally.".into(),
            wrong: "Wrong night. Said so.".into(),
            praised: "Anyway.".into(),
        };
        assert_eq!(v.check(), Ok(()));
        assert!(
            Voiced {
                hello: String::new(),
                ..v.clone()
            }
            .check()
            .unwrap_err()
            .contains("hello")
        );
        assert!(
            Voiced {
                bye: "<b>x</b>".into(),
                ..v
            }
            .check()
            .is_err()
        );
    }
}
