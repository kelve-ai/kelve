//! Outside: an episode, played for the person's agent as it is now. At
//! each fork it goes the way one of its lines says, where one is about that
//! moment (`ways`); where none is, it does what every standard agent does.
//! It speaks in the voice kelve's model wrote for its character (`voice`),
//! each line saying where it came from; with no character, it's flat. No
//! IO, and nothing panics on bad input.

use std::collections::BTreeMap;

use crate::character::Voiced;
use crate::line::Line;
use crate::persona::words;
use crate::task::{Beat, Episode};

/// Where a line of the film came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum From {
    /// One of the person's lines, by its id: the way it went at a fork.
    Line(i64),
    /// What they wrote in "Who is Dot?": the prompt, and their answer.
    Character { prompt: String, answer: String },
    /// It has no character: the film's last line says so.
    Flat,
}

/// A line of the film: what's told, what the set does, and where it came
/// from, when it came from the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Played {
    pub say: String,
    pub show: Vec<String>,
    pub from: Option<From>,
}

/// The way the agent goes at each fork, and the line that sends it there:
/// at a fork, the line whose cue shares the most words with what the fork
/// stands for, if any does; then the way whose words share the most with
/// what that line has it do, the first on a tie.
pub fn ways(e: &Episode, lines: &[Line]) -> BTreeMap<String, (String, i64)> {
    let mut out = BTreeMap::new();
    for b in e.forks() {
        let (Some(fork), Some(stands)) = (&b.fork, &b.stands) else {
            continue;
        };
        let about = words(stands);
        let best = lines
            .iter()
            .map(|l| (shared(&about, &words(&l.parts.when)), l))
            .filter(|(n, _)| *n > 0)
            .max_by_key(|(n, l)| (*n, l.id));
        let Some((_, line)) = best else {
            continue;
        };
        let does = words(&format!("{} {}", line.parts.act, line.parts.unless));
        let way = b
            .ways
            .iter()
            .map(|(name, beats)| {
                let told: String = beats
                    .iter()
                    .filter_map(|x| x.say.as_deref())
                    .collect::<Vec<_>>()
                    .join(" ");
                (shared(&does, &words(&format!("{name} {told}"))), name)
            })
            .rev()
            .max_by_key(|(n, _)| *n)
            .map(|(_, name)| name.clone());
        if let Some(way) = way {
            out.insert(fork.clone(), (way, line.id));
        }
    }
    out
}

/// How many words two lists share.
fn shared(a: &[String], b: &[String]) -> usize {
    a.iter().filter(|w| b.contains(w)).count()
}

/// The prompt of "Who is Dot?" each place it speaks comes from, and the one
/// to say instead when that was left unanswered.
fn prompt_of(voice: &str) -> &'static str {
    match voice {
        "hello" => "a thing it always says",
        "likes" => "likes",
        "hates" => "can't stand",
        "wrong" => "when it's wrong",
        "praised" => "when praised",
        _ => "voice",
    }
}

/// A line said aloud, as the film tells it: “Booked,” says Dot.
fn aloud(line: &str, name: &str) -> String {
    format!("“{},” says {name}.", unstopped(line))
}

/// A line without its last full stop, to sit before a comma.
fn unstopped(line: &str) -> String {
    let t = line.trim();
    t.strip_suffix('.').unwrap_or(t).to_string()
}

/// The episode, played: its beats told in order, each fork the way `ways`
/// sends it or Standard's, the six places it speaks in `voiced`, and the
/// ending those ways lead to. With no character (`answers` empty, or no
/// voice), it says only what a standard agent would going in and out, and
/// the last line says it's flat.
pub fn play(
    e: &Episode,
    name: &str,
    answers: &[(String, String)],
    voiced: Option<&Voiced>,
    ways: &BTreeMap<String, (String, i64)>,
) -> Vec<Played> {
    let name = if name.trim().is_empty() {
        crate::character::NAME
    } else {
        name.trim()
    };
    let named = |s: &str| s.replace("{name}", name);
    let voiced = voiced.filter(|_| !answers.is_empty());
    let mut out: Vec<Played> = Vec::new();
    let told = |b: &Beat, from: Option<From>| Played {
        say: named(b.say.as_deref().unwrap_or_default()),
        show: b.show.clone(),
        from,
    };
    for b in &e.beats {
        if let Some(v) = &b.voice {
            let flat = match v.as_str() {
                "hello" => e.speaks.hello.get("flat"),
                "bye" => e.speaks.bye.get("flat"),
                _ => None,
            };
            let said = match voiced {
                Some(voiced) => {
                    let line = match v.as_str() {
                        "hello" => &voiced.hello,
                        "bye" => &voiced.bye,
                        "likes" => &voiced.likes,
                        "hates" => &voiced.hates,
                        "wrong" => &voiced.wrong,
                        _ => &voiced.praised,
                    };
                    let said = match v.as_str() {
                        "wrong" => e.speaks.wrong.says.replace("{wrong}", &unstopped(line)),
                        "praised" => e.speaks.praised.says.replace("{praised}", &unstopped(line)),
                        _ => aloud(line, name),
                    };
                    let prompt = prompt_of(v);
                    let answer = answers
                        .iter()
                        .find(|(k, _)| k == prompt)
                        .or_else(|| answers.iter().find(|(k, _)| k == "voice"))
                        .or_else(|| answers.first());
                    Some((
                        named(&said),
                        answer.map(|(k, a)| From::Character {
                            prompt: k.clone(),
                            answer: a.clone(),
                        }),
                    ))
                }
                None => flat.map(|f| (named(f), None)),
            };
            if let Some((say, from)) = said {
                out.push(Played {
                    say,
                    show: b.show.clone(),
                    from,
                });
            }
            continue;
        }
        let Some(fork) = &b.fork else {
            out.push(told(b, None));
            continue;
        };
        match ways
            .get(fork)
            .and_then(|(w, id)| b.ways.get(w).map(|beats| (beats, *id)))
        {
            Some((beats, id)) => {
                for (i, x) in beats.iter().enumerate() {
                    out.push(told(x, (i == 0).then_some(From::Line(id))));
                }
            }
            None => out.extend(b.standard.iter().map(|x| told(x, None))),
        }
    }
    let went: BTreeMap<String, String> = ways
        .iter()
        .map(|(f, (w, _))| (f.clone(), w.clone()))
        .collect();
    if let Some(end) = e.end(&went) {
        out.push(Played {
            say: named(&end.say),
            show: end.show.clone(),
            from: voiced.is_none().then_some(From::Flat),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::line::Parts;

    fn table() -> Episode {
        let mut e: Episode = serde_json::from_str(include_str!(
            "../../../content/episodes/the-same-table/episode.json"
        ))
        .unwrap();
        e.id = "the-same-table".into();
        e
    }

    fn line(id: i64, when: &str, act: &str) -> Line {
        let mut l = Line::new(&Parts {
            when: when.into(),
            act: act.into(),
            rather: "guessing".into(),
            ..Parts::default()
        });
        l.id = id;
        l
    }

    fn voiced() -> Voiced {
        Voiced {
            hello: "Right then. Dinner.".into(),
            bye: "Booked.".into(),
            likes: "A tidy menu.".into(),
            hates: "A queue. Naturally.".into(),
            wrong: "Wrong night. Said so.".into(),
            praised: "Anyway.".into(),
        }
    }

    #[test]
    fn with_no_lines_it_goes_standards_way_and_ends_as_a_standard_agent_does() {
        let e = table();
        let w = ways(&e, &[]);
        assert!(w.is_empty());
        let film = play(&e, "Dot", &[], None, &w);
        let last = film.last().unwrap();
        assert!(
            last.say.contains("That is how a standard agent books."),
            "{}",
            last.say
        );
        assert_eq!(last.from, Some(From::Flat));
        assert!(
            film.iter()
                .any(|p| p.say == "“I will now book a restaurant,” says Dot, to the street.")
        );
        assert!(
            !film.iter().any(|p| p.say.contains('{')),
            "every name filled in"
        );
    }

    #[test]
    fn a_line_about_a_fork_sends_it_its_way_and_says_so() {
        let e = table();
        let lines = [
            line(
                4,
                "the ask is unclear and leaves out what they mean",
                "ask them what they mean",
            ),
            line(
                5,
                "you are about to say the work is finished",
                "check it works first",
            ),
            line(6, "a test you didn't write fails", "read it first"),
        ];
        let w = ways(&e, &lines);
        assert_eq!(w.get("unclear"), Some(&("asks".to_string(), 4)));
        assert_eq!(w.get("done"), Some(&("checks".to_string(), 5)));
        assert!(!w.contains_key("quick"));
        let answers = vec![
            ("voice".to_string(), "dry".to_string()),
            ("when it's wrong".to_string(), "says so, once".to_string()),
        ];
        let film = play(&e, "Pip", &answers, Some(&voiced()), &w);
        let asked = film.iter().find(|p| p.from == Some(From::Line(4))).unwrap();
        assert!(asked.say.starts_with("Pip asks you"), "{}", asked.say);
        assert!(
            film.iter()
                .any(|p| p.say == "“Right then. Dinner,” says Pip.")
        );
        let wrong = film.iter().find(|p| p.say.contains("Saturday")).unwrap();
        assert!(
            wrong.say.ends_with("“Wrong night. Said so,” says Pip."),
            "{}",
            wrong.say
        );
        assert_eq!(
            wrong.from,
            Some(From::Character {
                prompt: "when it's wrong".into(),
                answer: "says so, once".into()
            })
        );
        assert!(
            film.last().unwrap().from.is_none(),
            "with a character, not flat"
        );
        // Without a character its voice isn't used.
        assert!(
            play(&e, "Pip", &[], Some(&voiced()), &w)
                .iter()
                .all(|p| !p.say.contains("Right then"))
        );
    }
}
