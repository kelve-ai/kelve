//! The day's sitting (docs/skills.md, "Once a day"): one debrief of the day's
//! work, its choices from every debrief waiting, the most worth teaching
//! first. Ranked in plain code, so it can be said why one comes before
//! another: what kind of choice it is, how much of the work it's about,
//! whether it's the kind of work the agent is getting better at first,
//! whether it's new today, and whether a skill already says it. Two choices
//! that ask the same of different pieces of work, by the words of their
//! questions, are one. What isn't reached fades after three days, and the
//! one most worth it may come back once, ranked with the new; nothing counts
//! what was missed.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use chrono::NaiveDate;
use regex::Regex;

use crate::text::re;

/// How many days a choice stays in the sitting: the day it's first offered,
/// and the two after.
pub const FRESH_DAYS: i64 = 3;

/// How much a faded choice must be worth to come back, once.
pub const WORTH_BACK: i32 = 4;

/// Where a choice comes from, as it ranks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The person corrected their agent, or changed its work: theirs, said
    /// already, and the surest to teach.
    Correction,
    /// A call the agent made of its own.
    Own,
    /// A part of their skills the agent didn't follow.
    NotFollowed,
    /// A call the agent says was the person's.
    Person,
}

/// A choice waiting in a debrief, as the sitting ranks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub debrief: i64,
    /// What it's taught under in its debrief.
    pub key: String,
    /// Its question for the person, or its title when it has none: what
    /// near-duplicates are found by.
    pub question: String,
    /// Whether the agent asked a question of its own.
    pub asks: bool,
    /// The kind of work it's in, as skills name kinds: `rust`.
    pub kind: String,
    /// How many lines it's about.
    pub size: u32,
    pub source: Source,
    /// A part of the person's skills says it already.
    pub covered: bool,
    /// The day it was first offered.
    pub first: NaiveDate,
    /// The day it came back, once it has.
    pub back: Option<NaiveDate>,
    /// When the person went past it in a sitting, and on which day.
    pub reached: Option<(NaiveDate, i64)>,
    /// When its debrief was written: newer first, on a tie.
    pub made: i64,
    /// Its place in its debrief.
    pub at: usize,
}

impl Choice {
    fn age(&self, today: NaiveDate) -> i64 {
        (today - self.first).num_days()
    }

    /// Not reached, and offered for fewer than three days.
    fn fresh(&self, today: NaiveDate) -> bool {
        self.reached.is_none() && self.age(today) < FRESH_DAYS
    }

    fn reached_on(&self, day: NaiveDate) -> bool {
        self.reached.is_some_and(|(d, _)| d == day)
    }

    /// One choice in two pieces of work can be one: the agent's own calls
    /// and the person's, never what they corrected, which is about the
    /// lines they changed.
    fn mergeable(&self) -> bool {
        matches!(self.source, Source::Own | Source::Person)
    }
}

/// How much a choice is worth teaching from, as a number, and why: its
/// source, its own question, its size, the agent's first kind of work, new
/// today, and a skill that says it already.
pub fn worth(c: &Choice, first: Option<&str>, today: NaiveDate) -> i32 {
    let mut w = match c.source {
        Source::Correction => 4,
        Source::Own => 3,
        Source::NotFollowed => 2,
        Source::Person => 1,
    };
    if c.asks {
        w += 1;
    }
    w += match c.size {
        20.. => 2,
        6.. => 1,
        _ => 0,
    };
    if first.is_some_and(|f| f == c.kind) {
        w += 2;
    }
    if c.first == today {
        w += 1;
    }
    if c.covered {
        w -= 3;
    }
    w
}

/// Words that say nothing of what a question is about.
const STOP: &[&str] = &[
    "about", "all", "and", "any", "are", "but", "can", "could", "did", "does", "doing", "for",
    "from", "had", "has", "have", "here", "how", "its", "into", "just", "more", "most", "not",
    "one", "only", "other", "our", "out", "should", "some", "than", "that", "the", "their", "them",
    "then", "there", "these", "they", "this", "those", "use", "using", "was", "way", "were",
    "what", "when", "where", "whether", "which", "who", "why", "will", "with", "would", "you",
    "your",
];

/// The words of a question that say what it's about: lower case, three
/// letters or more, a plural's `s` taken off.
pub fn words(text: &str) -> BTreeSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 3 && !STOP.contains(w))
        .map(|w| match w.strip_suffix('s') {
            Some(one) if one.len() > 3 && !one.ends_with('s') => one.to_string(),
            _ => w.to_string(),
        })
        .collect()
}

/// Whether two questions ask much the same: at least two words of what
/// they're about in common, and at least half the words of the shorter.
pub fn near(a: &str, b: &str) -> bool {
    let (a, b) = (words(a), words(b));
    let shared = a.intersection(&b).count();
    let fewer = a.len().min(b.len());
    shared >= 2 && shared * 2 >= fewer
}

/// A choice in the sitting: the one shown, the same choice in other pieces
/// of work, and what it's worth. Each is an index into what was planned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sat {
    pub at: usize,
    pub also: Vec<usize>,
    pub worth: i32,
}

/// The day's sitting: its choices in order, and the one that came back
/// today, to be kept as having come back.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Plan {
    pub choices: Vec<Sat>,
    pub back: Option<usize>,
}

impl Plan {
    /// The choices not reached yet, as the sitting counts them.
    pub fn left(&self, all: &[Choice]) -> usize {
        self.choices
            .iter()
            .filter(|s| all[s.at].reached.is_none())
            .count()
    }

    /// The debriefs the choices not reached yet are from, each once.
    pub fn works(&self, all: &[Choice]) -> Vec<i64> {
        let mut out: Vec<i64> = Vec::new();
        for s in self.choices.iter().filter(|s| all[s.at].reached.is_none()) {
            for i in std::iter::once(&s.at).chain(&s.also) {
                if !out.contains(&all[*i].debrief) {
                    out.push(all[*i].debrief);
                }
            }
        }
        out
    }
}

/// The day's sitting from every choice waiting: those reached today first,
/// as they were reached, then the fresh ones and the one come back, the most
/// worth teaching first, each near-duplicate in another piece of work one
/// choice with it. A faded choice comes back only beside fresh ones, one a
/// day at most, and only once.
pub fn plan(all: &[Choice], first: Option<&str>, today: NaiveDate) -> Plan {
    let worths: Vec<i32> = all.iter().map(|c| worth(c, first, today)).collect();
    let mut back = all
        .iter()
        .position(|c| c.reached.is_none() && c.back == Some(today));
    let came_back_now = back.is_none() && all.iter().any(|c| c.fresh(today));
    if came_back_now {
        back = all
            .iter()
            .enumerate()
            .filter(|(_, c)| c.reached.is_none() && c.back.is_none() && c.age(today) >= FRESH_DAYS)
            .filter(|(i, _)| worths[*i] >= WORTH_BACK)
            .max_by(|(i, a), (j, b)| {
                worths[*i]
                    .cmp(&worths[*j])
                    .then(a.made.cmp(&b.made))
                    .then(b.at.cmp(&a.at))
            })
            .map(|(i, _)| i);
    }
    let mut ins: Vec<usize> = (0..all.len())
        .filter(|i| {
            let c = &all[*i];
            c.reached_on(today) || c.fresh(today) || Some(*i) == back
        })
        .collect();
    // The most worth first; newer work, then the debrief's own order, on a tie.
    ins.sort_by(|i, j| {
        worths[*j]
            .cmp(&worths[*i])
            .then(all[*j].made.cmp(&all[*i].made))
            .then(all[*i].debrief.cmp(&all[*j].debrief))
            .then(all[*i].at.cmp(&all[*j].at))
    });
    // Near-duplicates join the first of them.
    let mut groups: Vec<Sat> = Vec::new();
    for i in ins {
        let c = &all[i];
        let twin = groups.iter_mut().find(|g| {
            let p = &all[g.at];
            c.mergeable()
                && p.mergeable()
                && std::iter::once(&g.at)
                    .chain(&g.also)
                    .all(|x| all[*x].debrief != c.debrief)
                && (p.kind == c.kind || p.kind == "everywhere" || c.kind == "everywhere")
                && near(&p.question, &c.question)
        });
        match twin {
            Some(g) => g.also.push(i),
            None => groups.push(Sat {
                at: i,
                also: Vec::new(),
                worth: worths[i],
            }),
        }
    }
    // The same choice in more than one piece of work is worth more.
    for g in &mut groups {
        if !g.also.is_empty() {
            g.worth += 1;
        }
    }
    let reached_at = |g: &Sat| {
        std::iter::once(&g.at)
            .chain(&g.also)
            .filter_map(|i| all[*i].reached.filter(|(d, _)| *d == today))
            .map(|(_, at)| at)
            .min()
    };
    groups.sort_by(|a, b| match (reached_at(a), reached_at(b)) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => b.worth.cmp(&a.worth),
    });
    Plan {
        choices: groups,
        back: back.filter(|_| came_back_now),
    }
}

/// A link in markdown to lines of a file, as a debrief's phrases lead to
/// its code: `[a few lines](src/retry.rs:26-31)`.
static LINK: LazyLock<Regex> = LazyLock::new(|| re(r"\]\(([^()\s]+)\)"));

/// A piece of work's markdown in the sitting, its phrases leading to its
/// files under the work's own folder: `src/retry.rs:26-31` becomes
/// `12/src/retry.rs:26-31`. Links to the web stay as they are.
pub fn led(folder: &str, markdown: &str) -> String {
    LINK.replace_all(markdown, |c: &regex::Captures<'_>| {
        let target = &c[1];
        if target.contains("://") || !target.contains(':') {
            c[0].to_string()
        } else {
            format!("]({folder}/{target})")
        }
    })
    .into_owned()
}

/// About how long a sitting of `n` choices takes, in minutes.
pub fn minutes(n: usize) -> usize {
    (n * 6).div_ceil(5).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, d).unwrap_or_default()
    }

    fn choice(debrief: i64, key: &str, question: &str) -> Choice {
        Choice {
            debrief,
            key: key.into(),
            question: question.into(),
            asks: true,
            kind: "rust".into(),
            size: 4,
            source: Source::Own,
            covered: false,
            first: day(8),
            back: None,
            reached: None,
            made: debrief,
            at: 0,
        }
    }

    fn keys(p: &Plan, all: &[Choice]) -> Vec<String> {
        p.choices.iter().map(|s| all[s.at].key.clone()).collect()
    }

    #[test]
    fn questions_alike_are_near_and_others_are_not() {
        assert!(near(
            "When is a crate worth it, rather than a few lines by hand?",
            "Is a progress crate worth it, rather than drawing the bar by hand?"
        ));
        assert!(!near(
            "When is a crate worth it, rather than a few lines by hand?",
            "How soon should something try again?"
        ));
        // One word in common isn't enough.
        assert!(!near("Which crate?", "Which crate for logging?"));
        assert_eq!(
            words("Which failures are worth trying again?"),
            ["again", "failure", "trying", "worth"]
                .into_iter()
                .map(String::from)
                .collect()
        );
    }

    #[test]
    fn the_most_worth_teaching_comes_first() {
        let mut big = choice(1, "big", "How should errors be shown?");
        big.size = 24;
        let small = choice(2, "small", "Which names read best?");
        let mut covered = choice(3, "covered", "When should it retry?");
        covered.covered = true;
        let mut caught = choice(4, "caught", "use a loop here");
        caught.source = Source::Correction;
        caught.asks = false;
        let mut said = choice(5, "said", "Which port?");
        said.source = Source::Person;
        let all = vec![small, covered, said, big, caught];
        let p = plan(&all, None, day(8));
        assert_eq!(
            keys(&p, &all),
            ["big", "caught", "small", "said", "covered"]
        );
        // The kind of work the agent is getting better at first comes first.
        let mut ts = choice(6, "typescript", "Which state library?");
        ts.kind = "typescript".into();
        let all = vec![choice(1, "rust", "How should errors be shown?"), ts];
        let p = plan(&all, Some("typescript"), day(8));
        assert_eq!(keys(&p, &all), ["typescript", "rust"]);
        // On a tie, the newer work first.
        let all = vec![
            choice(1, "older", "Which names?"),
            choice(2, "newer", "Which ports?"),
        ];
        assert_eq!(keys(&plan(&all, None, day(8)), &all), ["newer", "older"]);
    }

    #[test]
    fn the_same_choice_in_two_pieces_of_work_is_one() {
        let all = vec![
            choice(
                1,
                "retry",
                "When is a crate worth it, rather than a few lines by hand?",
            ),
            choice(
                2,
                "progress",
                "Is a progress crate worth it, rather than a bar by hand?",
            ),
            choice(2, "other", "How soon should something try again?"),
        ];
        let p = plan(&all, None, day(8));
        assert_eq!(p.choices.len(), 2);
        let first = &p.choices[0];
        assert_eq!(
            all[first.at].key, "progress",
            "the newer work's comes first"
        );
        assert_eq!(first.also, vec![0]);
        assert_eq!(p.left(&all), 2);
        assert_eq!(p.works(&all), vec![2, 1]);
        // Never two of one debrief, and never what the person corrected.
        let mut caught = choice(3, "caught", "When is a crate worth it, by hand?");
        caught.source = Source::Correction;
        let all = vec![
            choice(1, "a", "When is a crate worth it, rather than by hand?"),
            choice(1, "b", "When is a crate worth it, by hand?"),
            caught,
        ];
        assert_eq!(plan(&all, None, day(8)).choices.len(), 3);
        // Nor across kinds of work.
        let mut ts = choice(2, "ts", "When is a crate worth it, rather than by hand?");
        ts.kind = "typescript".into();
        let all = vec![
            choice(1, "rs", "When is a crate worth it, rather than by hand?"),
            ts,
        ];
        assert_eq!(plan(&all, None, day(8)).choices.len(), 2);
    }

    #[test]
    fn what_isnt_reached_fades_after_three_days_and_may_come_back_once() {
        let mut old = choice(1, "old", "When is a crate worth it?");
        old.first = day(5);
        let mut weak = choice(1, "weak", "Which names read best?");
        weak.first = day(5);
        weak.asks = false;
        weak.source = Source::Person;
        // Two days on, it's still there.
        let all = vec![old.clone()];
        assert_eq!(plan(&all, None, day(7)).choices.len(), 1);
        // Three days on, alone, it's gone: never a backlog.
        assert!(plan(&all, None, day(8)).choices.is_empty());
        // Beside a new choice, the one worth it comes back, ranked with it.
        let all = vec![
            old.clone(),
            weak.clone(),
            choice(2, "new", "How soon to try again?"),
        ];
        let p = plan(&all, None, day(8));
        assert_eq!(keys(&p, &all), ["new", "old"]);
        assert_eq!(p.back, Some(0));
        // That day, it stays, and nothing else comes back.
        let mut back = old.clone();
        back.back = Some(day(8));
        let all = vec![
            back.clone(),
            weak.clone(),
            choice(2, "new", "How soon to try again?"),
        ];
        let p = plan(&all, None, day(8));
        assert_eq!(keys(&p, &all), ["new", "old"]);
        assert_eq!(p.back, None, "it's kept as come back already");
        // The day after, it's gone for good.
        let all = vec![back, weak, choice(2, "new", "How soon to try again?")];
        assert_eq!(keys(&plan(&all, None, day(9)), &all), ["new"]);
    }

    #[test]
    fn what_was_reached_today_stays_first_and_isnt_counted() {
        let mut done = choice(1, "done", "Which names read best?");
        done.reached = Some((day(8), 100));
        done.asks = false;
        let mut yesterday = choice(1, "yesterday", "Which port?");
        yesterday.reached = Some((day(7), 50));
        let all = vec![choice(2, "new", "How soon to try again?"), done, yesterday];
        let p = plan(&all, None, day(8));
        assert_eq!(keys(&p, &all), ["done", "new"]);
        assert_eq!(p.left(&all), 1);
        assert_eq!(p.works(&all), vec![2]);
    }

    #[test]
    fn phrases_lead_to_the_works_own_files() {
        assert_eq!(
            led(
                "12",
                "**The waiting is [a few lines](src/retry.rs:26-31)**, see [the RFC](https://example.com/rfc:1)."
            ),
            "**The waiting is [a few lines](12/src/retry.rs:26-31)**, see [the RFC](https://example.com/rfc:1)."
        );
    }

    #[test]
    fn a_sitting_takes_about_a_minute_a_choice() {
        assert_eq!(minutes(5), 6);
        assert_eq!(minutes(3), 4);
        assert_eq!(minutes(1), 2);
        assert_eq!(minutes(0), 1);
    }
}
