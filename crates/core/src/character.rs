//! The character: who the person's agent is, its name as they gave it and
//! its character as they wrote it in its file ("Who is …?"), kept as
//! written, with the voice of what they wrote after `say`, `ask` and
//! `think` in their flows. Compiled by kelve's model into a core and
//! phrases for each key (`Compiled`), and given as the file asks
//! (`Spoken`): the core as a session or a helper starts, a line in its
//! voice at the person's message and with a hold at the turn's end, and a
//! key's line at its moment; until it's compiled, one short paragraph from
//! the file (`paragraph`). Research says a sketch alone barely moves what
//! it does. Also its look, drawn by kelve's model from their description.
//! No IO, and nothing panics on bad input.

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::LazyLock;
use ts_rs::TS;

use crate::flow::{LineKind, Names, Verb, parse};
use crate::moments::Moment;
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

// ---------------------------------------------------------------- compiled

/// A key of the character's file that has a moment of its own: its
/// prompt, what matching knows it by (`matching::Owner::Character`), the
/// moments it's for, and whether the words of what's said find it (the
/// person's message praising the work, or saying it's wrong), with example
/// moments written as it's compiled. The other keys (voice, humour, likes,
/// can't stand) are the core.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyAt {
    pub prompt: &'static str,
    pub key: &'static str,
    pub moments: &'static [Moment],
    pub by_words: bool,
}

/// The keys with moments of their own.
pub const KEYS_AT: [KeyAt; 3] = [
    KeyAt {
        prompt: "when praised",
        key: "when_praised",
        moments: &[Moment::Message],
        by_words: true,
    },
    KeyAt {
        prompt: "when it's wrong",
        key: "when_wrong",
        moments: &[Moment::Message, Moment::TestFails { not_mine: false }],
        by_words: true,
    },
    KeyAt {
        prompt: "a thing it always says",
        key: "always_says",
        moments: &[Moment::AboutToFinish],
        by_words: false,
    },
];

/// The key a prompt is, if it has a moment of its own.
pub fn key_at(prompt: &str) -> Option<&'static KeyAt> {
    let p = prompt.trim().to_lowercase().replace('’', "'");
    KEYS_AT.iter().find(|k| k.prompt == p)
}

/// The character as kelve's model compiled it from the person's file when
/// it was saved (the `character` job): its core, one or two sentences said
/// to the agent, and for each key they filled, a few short phrases in its
/// voice. Their file stays beside it as they wrote it: nothing they wrote
/// is lost.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Compiled {
    pub core: String,
    pub keys: Vec<Phrases>,
    /// The file it was compiled from, as written.
    pub from: String,
}

/// A key's phrases in the character's voice, by its prompt.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Phrases {
    #[serde(deserialize_with = "crate::line::text")]
    pub key: String,
    pub phrases: Vec<String>,
}

/// One key, as the `character` job answers it: its phrases, and for a key
/// the words of what's said find, the moments it answers and near-misses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyAnswer {
    #[serde(deserialize_with = "crate::line::text")]
    pub key: String,
    pub phrases: Vec<String>,
    pub fires: Vec<crate::examples::Voiced>,
    pub not: Vec<crate::examples::Voiced>,
}

/// The `character` job's answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompileAnswer {
    #[serde(deserialize_with = "crate::line::text")]
    pub core: String,
    pub keys: Vec<KeyAnswer>,
}

/// The most characters the core takes.
pub const MOST_CORE: usize = 320;
/// How many phrases a key has, and the most characters in each.
pub const PHRASES: std::ops::RangeInclusive<usize> = 3..=5;
pub const MOST_PHRASE: usize = 120;

static SENTENCE_END: LazyLock<Regex> = LazyLock::new(|| re(r"[.?!](\s|$)"));
static TO_THE_AGENT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\byou"));

impl CompileAnswer {
    /// Checks the answer against the file it's compiled from: why not, in
    /// sentences the model can act on.
    ///
    /// - The core: one or two sentences on one line, said to the agent, no
    ///   secret, and no exclamation marks.
    /// - Each key they filled answered once, and only those: three to five
    ///   phrases, each short, on one line, different, with no secret.
    /// - A key the words of what's said find (`KEYS_AT`): the person's
    ///   messages it answers and near-misses, as `examples::check` holds
    ///   them.
    pub fn check(&self, file: &str) -> Result<(), String> {
        let mut why = Vec::new();
        let core = self.core.trim();
        let sentences = SENTENCE_END.find_iter(core).count();
        if core.is_empty()
            || core.chars().count() > MOST_CORE
            || core.contains('\n')
            || !(1..=2).contains(&sentences)
        {
            why.push(format!(
                "Give core: one or two sentences, on one line, in {MOST_CORE} characters or fewer."
            ));
        }
        if !core.is_empty() && !TO_THE_AGENT.is_match(core) {
            why.push("Say the core to the agent, as you: \"You talk like this: …\".".into());
        }
        if core.contains('!') || crate::redact::redact(core) != core {
            why.push(
                "Write the core plainly, with no exclamation marks and nothing secret.".into(),
            );
        }
        let filled: Vec<String> = answers(file).into_iter().map(|(k, _)| k).collect();
        let same =
            |a: &str, b: &str| a.trim().to_lowercase().replace('’', "'") == b.replace('’', "'");
        for k in &filled {
            let n = self.keys.iter().filter(|a| same(&a.key, k)).count();
            if n != 1 {
                why.push(format!("Answer {k} once, not {n} times."));
            }
        }
        for a in &self.keys {
            let Some(k) = filled.iter().find(|k| same(&a.key, k)) else {
                why.push(format!(
                    "They didn't fill {}: answer only {}.",
                    a.key.trim(),
                    crate::text::listed(
                        &filled.iter().map(String::as_str).collect::<Vec<_>>(),
                        "and"
                    )
                ));
                continue;
            };
            let phrases: Vec<&str> = a.phrases.iter().map(|p| p.trim()).collect();
            let mut distinct = phrases.clone();
            distinct.sort_unstable();
            distinct.dedup();
            if !PHRASES.contains(&phrases.len())
                || distinct.len() != phrases.len()
                || phrases.iter().any(|p| {
                    p.is_empty()
                        || p.chars().count() > MOST_PHRASE
                        || p.contains('\n')
                        || crate::redact::redact(p) != *p
                })
            {
                why.push(format!(
                    "{k}: give {} to {} phrases in its voice, each different, on one line and under {MOST_PHRASE} characters.",
                    PHRASES.start(),
                    PHRASES.end()
                ));
            }
            if key_at(k).is_some_and(|at| at.by_words) {
                why.extend(crate::examples::check(
                    k,
                    &a.fires,
                    &a.not,
                    &crate::examples::FOR_A_KEY,
                    &[],
                    &[],
                ));
            }
        }
        if why.is_empty() {
            Ok(())
        } else {
            Err(why.join(" "))
        }
    }

    /// What's kept of the answer: the core and each key's phrases, with the
    /// file it came from.
    pub fn compiled(&self, file: &str) -> Compiled {
        Compiled {
            core: self.core.trim().to_string(),
            keys: self
                .keys
                .iter()
                .map(|k| Phrases {
                    key: k.key.trim().to_lowercase().replace('’', "'"),
                    phrases: k.phrases.iter().map(|p| p.trim().to_string()).collect(),
                })
                .collect(),
            from: file.to_string(),
        }
    }
}

/// The `character` job's material: their answers, by key, and the keys
/// whose moments the words of what's said find. Secrets stripped.
pub fn compile_material(file: &str) -> Value {
    let answers = answers(file);
    json!({
        "answers": answers.iter().map(|(k, a)| json!({
            "key": k,
            "answer": crate::redact::redact(a),
        })).collect::<Vec<_>>(),
        "byWords": answers.iter().filter_map(|(k, _)| key_at(k).filter(|at| at.by_words).map(|at| at.prompt)).collect::<Vec<_>>(),
    })
}

/// The `character` job's answer's schema.
pub fn compile_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "core": { "type": "string" },
            "keys": { "type": "array", "items": {
                "type": "object",
                "properties": {
                    "key": { "type": "string" },
                    "phrases": { "type": "array", "items": { "type": "string" } },
                    "fires": { "type": "array", "items": crate::examples::voiced_schema() },
                    "not": { "type": "array", "items": crate::examples::voiced_schema() },
                },
                "required": ["key", "phrases"],
            } },
        },
        "required": ["core", "keys"],
    })
}

// ---------------------------------------------------------------- given

/// The character as it's given to the agent (`persona::stage`): its core,
/// said as a session starts, after it compacts and as a helper starts; the
/// voice in a few words, with phrases in it, for the one-line reminder at
/// the person's message and as the agent is about to say it's done; and
/// each key with a moment of its own that they filled, with its phrases,
/// for its moment. Empty when they've written nothing of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spoken {
    /// The core, as said: its name, what's compiled (or, until it's
    /// compiled from the file as it is, the paragraph from the file), and
    /// that it never changes what they asked for.
    pub core: String,
    /// Their voice in a few words, as they wrote it.
    pub voice: String,
    /// Phrases in its voice, from what's compiled of the core's keys.
    pub phrases: Vec<String>,
    /// Each key with a moment of its own they filled: the key, their
    /// answer, and its phrases.
    pub keys: Vec<(&'static KeyAt, String, Vec<String>)>,
}

/// The keys of the file that make the core.
const CORE_KEYS: [&str; 4] = ["voice", "humour", "likes", "can't stand"];

impl Spoken {
    /// The character as it's given, from the agent's name, their file,
    /// what's compiled of it, and how they word things in their flows
    /// (`voice`, for the paragraph until it's compiled). What's compiled is
    /// used only while it's of the file as it is now.
    pub fn of(name: &str, file: &str, compiled: Option<&Compiled>, flows: &[String]) -> Spoken {
        let answers = answers(file);
        if answers.is_empty() && flows.is_empty() {
            return Spoken::default();
        }
        let compiled = compiled.filter(|c| c.from == file && !c.core.trim().is_empty());
        let core = match compiled {
            Some(c) => {
                let mut parts = Vec::new();
                if !name.trim().is_empty() {
                    parts.push(format!("You're {}.", name.trim()));
                }
                parts.push(c.core.trim().to_string());
                parts.push(
                    "This is how you sound; it never changes what they've asked for.".to_string(),
                );
                crate::redact::redact(&clip(&parts.join(" "), MOST_PARAGRAPH))
            }
            None => paragraph(name, file, flows),
        };
        let phrases_of = |key: &str| -> Vec<String> {
            compiled
                .and_then(|c| c.keys.iter().find(|k| k.key == key))
                .map(|k| k.phrases.clone())
                .unwrap_or_default()
        };
        let answer = |key: &str| {
            answers
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, a)| a.trim().to_string())
                .unwrap_or_default()
        };
        let phrases: Vec<String> = CORE_KEYS.iter().flat_map(|k| phrases_of(k)).collect();
        let keys = KEYS_AT
            .iter()
            .filter_map(|k| {
                let a = answer(k.prompt);
                (!a.is_empty()).then(|| (k, a, phrases_of(k.prompt)))
            })
            .collect();
        Spoken {
            core,
            voice: answer("voice"),
            phrases,
            keys,
        }
    }

    /// The one-line reminder of its voice: the voice in a few words, as
    /// they wrote it, with one phrase in it, the `n`th (so each time it's
    /// another). None when there's neither.
    pub fn reminder(&self, n: usize) -> Option<String> {
        let said = match (bare(&self.voice), pick(&self.phrases, n)) {
            ("", None) => return None,
            (voice, None) => format!("Your voice, from the character they gave you: {voice}."),
            ("", Some(p)) => format!("Your voice, from the character they gave you, as in “{p}”"),
            (voice, Some(p)) => {
                format!("Your voice, from the character they gave you: {voice}, as in “{p}”")
            }
        };
        Some(crate::redact::redact(&said))
    }

    /// A key's line at its moment, with the `n`th of its phrases: none when
    /// they didn't fill it.
    pub fn key(&self, key: &str, n: usize) -> Option<String> {
        let (at, answer, phrases) = self.keys.iter().find(|(k, _, _)| k.key == key)?;
        let answer = bare(answer);
        let as_in = pick(phrases, n).map_or_else(|| ".".into(), |p| format!(", as in “{p}”"));
        let said = match at.key {
            "when_praised" => format!(
                "If that was praise for the work, how you take it, from the character they gave you: {answer}{as_in}"
            ),
            "when_wrong" => format!(
                "If you got it wrong, how you take it, from the character they gave you: {answer}{as_in}"
            ),
            _ => format!(
                "A thing you always say, from the character they gave you: “{answer}”. Say it, or one like it, as you hand back."
            ),
        };
        Some(crate::redact::redact(&said))
    }
}

/// The `n`th of some phrases, round again past the last: none for none.
fn pick(phrases: &[String], n: usize) -> Option<&str> {
    let live: Vec<&str> = phrases
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    (!live.is_empty()).then(|| live[n % live.len()])
}

/// An answer without the full stop it may end with.
fn bare(answer: &str) -> &str {
    answer.trim().trim_end_matches('.').trim_end()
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

    /// A key's answer: three phrases, and the person's messages it
    /// answers when the words of what's said find it.
    fn key(k: &str, by_words: bool) -> KeyAnswer {
        let you = |t: String| crate::examples::Voiced {
            voice: "you".into(),
            text: t,
        };
        KeyAnswer {
            key: k.into(),
            phrases: vec!["Right then.".into(), "Noted.".into(), "On it.".into()],
            fires: if by_words {
                (0..12)
                    .map(|i| you(format!("That's lovely work, thank you {i}.")))
                    .collect()
            } else {
                Vec::new()
            },
            not: if by_words {
                (0..4)
                    .map(|i| you(format!("Can you look at bug number {i}?")))
                    .collect()
            } else {
                Vec::new()
            },
        }
    }

    #[test]
    fn the_character_compiles_to_a_core_and_phrases_for_each_key_filled() {
        let file = "voice: dry, few words\nwhen praised: changes the subject\na thing it always says: Right then.";
        let good = CompileAnswer {
            core: "You talk like this: dry, in few words. You change the subject when praised."
                .into(),
            keys: vec![
                key("voice", false),
                key("when praised", true),
                key("a thing it always says", false),
            ],
        };
        assert_eq!(good.check(file), Ok(()));
        let c = good.compiled(file);
        assert_eq!((c.keys.len(), c.from.as_str()), (3, file));
        assert_eq!(key_at("When it’s wrong").map(|k| k.key), Some("when_wrong"));
        assert_eq!(key_at("voice"), None);
        assert!(KEYS_AT.iter().all(|k| !k.moments.is_empty()));
        let m = compile_material(file);
        assert_eq!(m["answers"].as_array().unwrap().len(), 3);
        assert_eq!(m["byWords"], json!(["when praised"]));
        let fails = |a: CompileAnswer, why: &str| {
            let got = a.check(file).unwrap_err();
            assert!(got.contains(why), "{why}: {got}");
        };
        fails(
            CompileAnswer {
                core: "Dry. Brief. Calm. Kind.".into(),
                ..good.clone()
            },
            "one or two sentences",
        );
        fails(
            CompileAnswer {
                core: "Talks dry and brief.".into(),
                ..good.clone()
            },
            "to the agent, as you",
        );
        fails(
            CompileAnswer {
                core: "You talk like this: dry!".into(),
                ..good.clone()
            },
            "no exclamation marks",
        );
        fails(
            CompileAnswer {
                keys: vec![key("voice", false), key("humour", false)],
                ..good.clone()
            },
            "Answer when praised once, not 0 times.",
        );
        let mut no_examples = good.clone();
        no_examples.keys[1] = key("when praised", false);
        fails(no_examples, "when praised: give 10 to 20 moments");
        let mut few = good.clone();
        few.keys[0].phrases.truncate(1);
        fails(few, "voice: give 3 to 5 phrases");
        fails(
            CompileAnswer {
                keys: vec![key("humour", false)],
                ..good
            },
            "They didn't fill humour",
        );
        assert!(compile_schema()["properties"]["keys"].is_object());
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
