//! `kelve-author episode check`: every persona through every fork of an
//! episode, how its endings spread, whether its words fill in, and the
//! house style.
//!
//! An episode is small enough to play in full: each fork goes one of its
//! named ways or Standard's, so "The same table", with four forks of three
//! ways and Standard's, has 4⁴ = 256 ways through. Each is played as
//! `Episode::end` plays it.

use crate::check;
use crate::disk::Disk;
use crate::lint;
use crate::report::{Finding, Findings, Severity, emit, misuse, text_of};
use kelve_core::task::{Episode, Problem};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

#[derive(clap::Subcommand, Debug)]
pub enum Cmd {
    /// Every way through every fork: the spread of endings, the words, the
    /// house style.
    #[command(
        after_help = "Examples:\n  kelve-author episode check\n  kelve-author episode check the-same-table --json\n\nExits 1 when an ending can't be reached, the all-Standard way doesn't end on Standard's ending, or a word doesn't fill in."
    )]
    Check {
        /// The episode; every made one when not given.
        id: Option<String>,
    },
}

/// An ending reached by few of the ways through, as a share.
pub const RARE: f64 = 0.02;
/// An ending reached by most of them.
pub const COMMON: f64 = 0.7;
/// The most ways through played in full.
const MOST: usize = 200_000;
/// Words a second, read aloud at an easy pace, and a second for each beat.
const WORDS_A_SECOND: f64 = 2.5;
const BEAT_SECONDS: f64 = 1.0;
/// How long a way through should take, in seconds.
const SHORTEST: f64 = 40.0;
const LONGEST: f64 = 90.0;

/// What `{…}` may hold in an episode's words: the character's name, and
/// what "Who is Dot?" told of it.
const FILLS: [&str; 6] = ["name", "says", "likes", "hates", "wrong", "praised"];

#[derive(Debug, Serialize)]
pub struct Spread {
    pub end: usize,
    pub say: String,
    pub plays: usize,
    pub share: f64,
}

#[derive(Debug, Serialize)]
pub struct Checked {
    pub episode: String,
    pub forks: Vec<(String, Vec<String>)>,
    pub ways_through: usize,
    pub spread: Vec<Spread>,
    /// How long a way through takes, read at an easy pace: the shortest and
    /// the longest, in seconds.
    pub seconds: (u32, u32),
}

/// Every way through: each fork's way, in fork order.
fn ways_through(forks: &[(String, Vec<String>)]) -> Vec<BTreeMap<String, String>> {
    let mut out = vec![BTreeMap::new()];
    for (fork, ways) in forks {
        let mut next = Vec::with_capacity(out.len() * ways.len());
        for w in &out {
            for way in ways {
                let mut m = w.clone();
                m.insert(fork.clone(), way.clone());
                next.push(m);
            }
            if next.len() > MOST {
                break;
            }
        }
        out = next;
    }
    out
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// How long one way through takes, read aloud.
fn seconds(e: &Episode, ways: &BTreeMap<String, String>) -> f64 {
    let mut w = 0;
    let mut beats = 0;
    for b in &e.beats {
        if let Some(fork) = &b.fork {
            let way = ways.get(fork).map_or("standard", String::as_str);
            let list = if way == "standard" {
                Some(&b.standard)
            } else {
                b.ways.get(way)
            };
            for x in list.into_iter().flatten() {
                w += x.say.as_deref().map_or(0, words);
                beats += 1;
            }
        } else if let Some(s) = &b.say {
            w += words(s);
            beats += 1;
        } else if let Some(v) = &b.voice {
            let line = match v.as_str() {
                "hello" => e.speaks.hello.values().map(|s| words(s)).max(),
                "bye" => e.speaks.bye.values().map(|s| words(s)).max(),
                "likes" => Some(words(&e.speaks.likes)),
                "hates" => Some(words(&e.speaks.hates)),
                "wrong" => Some(words(&e.speaks.wrong.does) + words(&e.speaks.wrong.says)),
                "praised" => Some(words(&e.speaks.praised.does) + words(&e.speaks.praised.says)),
                _ => None,
            };
            w += line.unwrap_or(0);
            beats += 1;
        }
    }
    if let Some(end) = e.end(ways) {
        w += words(&end.say);
        beats += 1;
    }
    w as f64 / WORDS_A_SECOND + beats as f64 * BEAT_SECONDS
}

/// One episode, played every way through.
pub fn check_episode(e: &Episode) -> (Checked, Vec<(Severity, Problem)>) {
    let file = format!("episodes/{}/episode.json", e.id);
    let mut problems: Vec<(Severity, Problem)> = Vec::new();
    let mut push = |sev: Severity, code: &'static str, at: String, says: String, fix: &str| {
        problems.push((
            sev,
            Problem {
                code,
                file: file.clone(),
                at,
                says,
                fix: fix.to_string(),
            },
        ));
    };
    let forks: Vec<(String, Vec<String>)> = e
        .forks()
        .filter_map(|b| {
            let mut ways: Vec<String> = b.ways.keys().cloned().collect();
            ways.push("standard".to_string());
            b.fork.clone().map(|f| (f, ways))
        })
        .collect();
    let all = ways_through(&forks);
    let n = all.len();
    let mut counts = vec![0usize; e.ends.len()];
    let mut short = f64::MAX;
    let mut long: f64 = 0.0;
    let mut changes: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for w in &all {
        let idx = e
            .end(w)
            .and_then(|end| e.ends.iter().position(|x| std::ptr::eq(x, end)));
        if let Some(i) = idx {
            counts[i] += 1;
            for (fork, way) in w {
                changes
                    .entry(format!("{fork}={way}"))
                    .or_default()
                    .insert(i);
            }
        }
        let s = seconds(e, w);
        short = short.min(s);
        long = long.max(s);
    }
    if n > MOST {
        push(
            Severity::Warning,
            "episode-too-many-ways",
            "/beats".to_string(),
            format!("It has more than {MOST} ways through; only the first were played."),
            "Fewer forks, or fewer ways at each.",
        );
    }
    let all_standard: BTreeMap<String, String> = forks
        .iter()
        .map(|(f, _)| (f.clone(), "standard".to_string()))
        .collect();
    let standard_end = e.ends.iter().position(|x| x.standard == Some(forks.len()));
    let got = e
        .end(&all_standard)
        .and_then(|end| e.ends.iter().position(|x| std::ptr::eq(x, end)));
    if standard_end.is_none() {
        push(
            Severity::Error,
            "episode-no-standard-end",
            "/ends".to_string(),
            "No ending is for every fork going Standard's way.".to_string(),
            "Add an ending with \"standard\" set to the number of forks: what a standard agent gets.",
        );
    } else if got != standard_end {
        push(
            Severity::Error,
            "episode-standard-misses-its-end",
            format!("/ends/{}", got.unwrap_or(0)),
            "With every fork going Standard's way, it doesn't end on Standard's ending."
                .to_string(),
            "Put Standard's ending first, or narrow the endings before it.",
        );
    }
    for (i, c) in counts.iter().enumerate() {
        let share = *c as f64 / n.max(1) as f64;
        let at = format!("/ends/{i}");
        let say = &e.ends[i].say;
        if *c == 0 {
            push(
                Severity::Error,
                "episode-end-unreached",
                at,
                format!("No way through ends on \"{say}\"."),
                "Loosen its standard count or ways, or the endings before it.",
            );
        } else if share < RARE && Some(i) != standard_end {
            push(
                Severity::Warning,
                "episode-end-rare",
                at,
                format!(
                    "Only {c} of {n} ways through end on \"{say}\" ({:.1}%).",
                    share * 100.0
                ),
                "Fine if it's meant to be rare; otherwise loosen what it needs.",
            );
        } else if share > COMMON {
            push(
                Severity::Warning,
                "episode-end-common",
                at,
                format!(
                    "{c} of {n} ways through end on \"{say}\" ({:.0}%): most people will only see this one.",
                    share * 100.0
                ),
                "Let more of what Dot learnt change how it ends.",
            );
        }
    }
    // A way that never changes the ending, whatever the rest do.
    for (fork, ways) in &forks {
        let ends: BTreeSet<&BTreeSet<usize>> = ways
            .iter()
            .filter_map(|w| changes.get(&format!("{fork}={w}")))
            .collect();
        if ends.len() == 1 && ways.len() > 1 {
            let i = e
                .beats
                .iter()
                .position(|b| b.fork.as_deref() == Some(fork))
                .unwrap_or(0);
            push(
                Severity::Warning,
                "episode-fork-changes-nothing",
                format!("/beats/{i}"),
                format!("However the fork {fork} goes, the same endings are reached."),
                "Fine if it only changes what's seen on the way; otherwise let an ending turn on it.",
            );
        }
    }
    // Every {…} fills in.
    for s in lint::episode_texts(e) {
        let mut rest = s.text;
        while let Some(open) = rest.find('{') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('}') else { break };
            let name = &after[..close];
            if !FILLS.contains(&name) {
                push(
                    Severity::Error,
                    "episode-unknown-fill",
                    s.at.clone(),
                    format!("\"{{{name}}}\" doesn't fill in."),
                    "Use one of {name}, {says}, {likes}, {hates}, {wrong} and {praised}.",
                );
            }
            rest = &after[close + 1..];
        }
    }
    for (kind, map) in [("hello", &e.speaks.hello), ("bye", &e.speaks.bye)] {
        if !map.contains_key("flat") {
            push(
                Severity::Error,
                "episode-no-flat-voice",
                format!("/speaks/{kind}"),
                format!("{kind} has no line for Dot with no character (flat)."),
                "Add \"flat\": what it says with no character.",
            );
        }
    }
    let (lo, hi) = if n == 0 { (0.0, 0.0) } else { (short, long) };
    if n > 0 && (lo < SHORTEST || hi > LONGEST) {
        push(
            Severity::Warning,
            "episode-length",
            "/beats".to_string(),
            format!("A way through takes {lo:.0} to {hi:.0} seconds, read at an easy pace."),
            "Aim for 40 to 90 seconds.",
        );
    }
    let spread = counts
        .iter()
        .enumerate()
        .map(|(i, c)| Spread {
            end: i,
            say: e.ends[i].say.clone(),
            plays: *c,
            share: (*c as f64 / n.max(1) as f64 * 1000.0).round() / 1000.0,
        })
        .collect();
    (
        Checked {
            episode: e.id.clone(),
            forks,
            ways_through: n,
            spread,
            seconds: (lo.round() as u32, hi.round() as u32),
        },
        problems,
    )
}

pub fn command(disk: &Disk, json: bool, c: Cmd) -> ExitCode {
    let Cmd::Check { id } = c;
    let content = match check::content(disk) {
        Ok(c) => c,
        Err(e) => {
            misuse(json, &e);
            return ExitCode::from(2);
        }
    };
    if let Some(id) = &id
        && content.episode(id).is_none()
    {
        let made: Vec<&str> = content.episodes.iter().map(|e| e.id.as_str()).collect();
        misuse(
            json,
            &format!(
                "There's no made episode called {id}. Made ones: {}.",
                made.join(", ")
            ),
        );
        return ExitCode::from(2);
    }
    let mut findings = Vec::new();
    let mut checked = Vec::new();
    for e in &content.episodes {
        if id.as_ref().is_some_and(|i| *i != e.id) {
            continue;
        }
        let (c, problems) = check_episode(e);
        findings.extend(problems.into_iter().map(|(s, p)| Finding::of(disk, s, p)));
        findings.extend(
            e.issues()
                .into_iter()
                .map(|p| Finding::of(disk, Severity::Error, p)),
        );
        findings.extend(check::episode(disk, e));
        checked.push(c);
    }
    let f = Findings::split(findings);
    let ok = f.errors.is_empty();
    emit(
        json,
        &serde_json::json!({ "ok": ok, "episodes": checked, "errors": f.errors, "warnings": f.warnings }),
        || {
            let mut out = Vec::new();
            for c in &checked {
                out.push(format!(
                    "{}: {} ways through, {} to {} seconds each",
                    c.episode, c.ways_through, c.seconds.0, c.seconds.1
                ));
                for s in &c.spread {
                    out.push(format!(
                        "  {:>5} ({:>5.1}%)  {}",
                        s.plays,
                        s.share * 100.0,
                        s.say
                    ));
                }
            }
            out.extend(f.errors.iter().chain(&f.warnings).map(text_of));
            out.join("\n")
        },
    );
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
