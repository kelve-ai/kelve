//! The one-question loop (round two): which question kelve asks next, from
//! every skill's pile, and when one drops out, in plain code so it can be
//! said why. Questions for a skill that can be checked and scored come
//! before How you work's, which can't be, whatever they're from. Then what
//! the person corrected comes first, in their own words;
//! then choices that recur across tasks or touch the most code; then areas
//! with a verified benchmark; then the newer. A question drops out when the
//! code it's about has changed or gone, when a part already covers it, once
//! it's been let go twice, or after two weeks unseen; near-duplicates are
//! one. Nothing here is ever counted on screen.
//!
//! And the one question under a part (board PartHintsAsk): kelve's own
//! checks of a part as it's written, each with the question it asks.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::skills::work::WorkKind;
use crate::text::re;

/// How long a question waits unseen before it drops out, in ms: two weeks.
pub const UNSEEN_MS: i64 = 14 * 24 * 60 * 60 * 1000;

/// How many times a question can be let go before it drops out.
pub const SKIPS: u32 = 2;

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

/// A question waiting in a skill's pile, as kelve ranks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    /// The debrief it's in, and its key there.
    pub debrief: i64,
    pub key: String,
    /// The skill whose pile it's in, by name.
    pub skill: String,
    /// Its question, and its heading: what near-duplicates and the parts
    /// that cover it are found by.
    pub question: String,
    pub heading: String,
    /// The person corrected the agent, or changed its work: theirs.
    pub corrected: bool,
    /// How many lines it's about.
    pub size: u32,
    /// Its area has a verified benchmark.
    pub benchmarked: bool,
    /// When its debrief was written, in ms.
    pub made: i64,
    /// When it was last shown, in ms.
    pub seen: Option<i64>,
    /// How often it was let go.
    pub skipped: u32,
    /// The code it's about has changed or gone.
    pub code_gone: bool,
}

/// Why a question dropped out, or None while it waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dropped {
    CodeGone,
    Covered,
    Skipped,
    Unseen,
}

/// Whether a question has dropped out, given the headings of the parts its
/// skill has now, and the time.
pub fn dropped(q: &Waiting, parts: &[String], now: i64) -> Option<Dropped> {
    if q.code_gone {
        return Some(Dropped::CodeGone);
    }
    if covered(q, parts) {
        return Some(Dropped::Covered);
    }
    if q.skipped >= SKIPS {
        return Some(Dropped::Skipped);
    }
    if now - q.seen.unwrap_or(q.made).max(q.made) > UNSEEN_MS {
        return Some(Dropped::Unseen);
    }
    None
}

/// Whether a part already says it: one with the same heading, or one whose
/// heading asks much the same as the question or its heading.
pub fn covered(q: &Waiting, parts: &[String]) -> bool {
    let same = |a: &str, b: &str| crate::skills::normalise(a) == crate::skills::normalise(b);
    parts.iter().any(|p| {
        same(p, &q.heading)
            || (!q.heading.is_empty() && near(p, &q.heading))
            || (!q.question.is_empty() && near(p, &q.question))
    })
}

/// How far a question reaches: across tasks, or over the most code.
fn reach(recurs: usize, size: u32) -> u8 {
    let tasks = match recurs {
        0 | 1 => 0,
        2 => 2,
        _ => 3,
    };
    let lines = match size {
        40.. => 2,
        12.. => 1,
        _ => 0,
    };
    tasks.max(lines)
}

/// A question as asked: the one shown, and the same question in other
/// pieces of work. Indexes into what was ranked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ranked {
    pub at: usize,
    pub also: Vec<usize>,
}

impl Ranked {
    /// How many pieces of work it came up in.
    pub fn recurs(&self) -> usize {
        1 + self.also.len()
    }
}

/// The questions still waiting, the next to ask first, each near-duplicate
/// in another piece of work one question with it. `parts` gives each
/// skill's part headings, by the skill's name.
pub fn rank(all: &[Waiting], parts: &dyn Fn(&str) -> Vec<String>, now: i64) -> Vec<Ranked> {
    let mut ins: Vec<usize> = (0..all.len())
        .filter(|i| dropped(&all[*i], &parts(&all[*i].skill), now).is_none())
        .collect();
    // Within a group, the one shown is what was corrected, then the newest.
    ins.sort_by(|i, j| {
        let (a, b) = (&all[*i], &all[*j]);
        b.corrected.cmp(&a.corrected).then(b.made.cmp(&a.made))
    });
    let mut groups: Vec<Ranked> = Vec::new();
    for i in ins {
        let q = &all[i];
        let twin = groups.iter_mut().find(|g| {
            let p = &all[g.at];
            p.skill == q.skill
                && std::iter::once(&g.at)
                    .chain(&g.also)
                    .all(|x| all[*x].debrief != q.debrief)
                && (near(&p.question, &q.question)
                    || (!p.heading.is_empty() && near(&p.heading, &q.heading)))
        });
        match twin {
            Some(g) => g.also.push(i),
            None => groups.push(Ranked {
                at: i,
                also: Vec::new(),
            }),
        }
    }
    let key = |g: &Ranked| {
        let size = std::iter::once(&g.at)
            .chain(&g.also)
            .map(|i| all[*i].size)
            .max()
            .unwrap_or(0);
        let q = &all[g.at];
        (
            // How you work comes after every skill that can be checked and
            // scored: a correction is first within its own skill, never
            // ahead of theirs for being one.
            !WorkKind::how_you_work(&q.skill),
            std::iter::once(&g.at)
                .chain(&g.also)
                .any(|i| all[*i].corrected),
            reach(g.recurs(), size),
            q.benchmarked,
            q.made,
        )
    };
    groups.sort_by_key(|g| std::cmp::Reverse(key(g)));
    groups
}

/// Whether an area has a verified benchmark, by its skill's name.
pub fn benchmarked(skill: &str) -> bool {
    WorkKind::of(skill).is_some_and(crate::first_skill::has_tasks)
}

/// What came of a part's check, in a line, as the next hand-over and home
/// tell it, in its verdict's own words, then what showed it: "Your “Walk
/// folders with walkdir” part: changes what your agent does. With it, your
/// agent walked folders with walkdir on 3 past tasks." `state` is as the
/// store keeps it, and `verdict` what the check decided, in the six
/// verdicts, when it did; `note`, what showed it. None for a part not
/// settled, and for Not enough yet, which isn't news.
pub fn result_line(
    heading: &str,
    state: &str,
    verdict: Option<&str>,
    note: &str,
) -> Option<String> {
    use crate::views::CheckVerdict;
    // A check from before the six verdicts reads as its state.
    let v = verdict.and_then(CheckVerdict::of).or(match state {
        "works" => Some(CheckVerdict::Changes),
        "no_difference" => Some(CheckVerdict::AlreadyDoes),
        "failed" => Some(CheckVerdict::NotTakenUp),
        _ => None,
    })?;
    if v == CheckVerdict::NotEnough {
        return None;
    }
    let said = {
        let words = v.words();
        let mut c = words.chars();
        c.next()
            .map(|f| f.to_lowercase().chain(c).collect::<String>())
            .unwrap_or_default()
    };
    let shown = {
        let note = note.trim().trim_end_matches('.');
        let mut c = note.chars();
        c.next()
            .map(|f| format!(" {}{}.", f.to_uppercase(), c.as_str()))
            .unwrap_or_default()
    };
    Some(format!("Your “{}” part: {said}.{shown}", heading.trim()))
}

/// Why kelve asks a question under a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// It ends on a word that needs more after it.
    Hanging,
    /// Too short to act on.
    Short,
    /// About code, with no code in it to show what to do.
    Example,
    /// About code, and names nothing to use or do: no code, command, type,
    /// flag or value.
    Vague,
    /// A check found it changed nothing.
    Nothing,
    /// A check found an agent didn't follow it.
    Missed,
}

impl Reason {
    pub const ALL: [Reason; 6] = [
        Reason::Hanging,
        Reason::Short,
        Reason::Example,
        Reason::Vague,
        Reason::Nothing,
        Reason::Missed,
    ];

    /// How the store keeps it.
    pub fn name(self) -> &'static str {
        match self {
            Reason::Hanging => "hanging",
            Reason::Short => "short",
            Reason::Example => "example",
            Reason::Vague => "vague",
            Reason::Nothing => "nothing",
            Reason::Missed => "missed",
        }
    }

    pub fn of(name: &str) -> Option<Reason> {
        Reason::ALL.into_iter().find(|r| r.name() == name)
    }

    /// Whether the agent asks the question, from what the check found:
    /// kelve's own words stand until it has.
    pub fn agent_asks(self) -> bool {
        matches!(self, Reason::Nothing | Reason::Missed)
    }

    /// kelve's question: for a part a check found wanting, until the agent
    /// asks a sharper one; for a part as it's written, the one it asks. A
    /// part left hanging is asked about its last word (`of_part`).
    pub fn asked(self) -> &'static str {
        match self {
            Reason::Short => {
                "When does it apply? A part that says when, and why, usually changes what your agent does."
            }
            Reason::Example => {
                "What does it look like in code? A part with an example of what to do usually changes what your agent does."
            }
            Reason::Vague => {
                "What exactly should your agent use, or do? A part that names it usually changes what your agent does."
            }
            Reason::Nothing => "Your agent already does this. What should it do that it doesn’t?",
            Reason::Missed => {
                "Your agent didn’t do this. When does it apply, and what does it look like?"
            }
            Reason::Hanging => "",
        }
    }

    /// What kelve tells the agent drafting the answer of why it asks.
    pub fn why(self) -> &'static str {
        match self {
            Reason::Hanging => "The part ends on a word with nothing after it.",
            Reason::Short => "The part is too short for an agent to act on.",
            Reason::Example => "The part is about code, and has no code to show what to do.",
            Reason::Vague => {
                "The part is about code, and names nothing for an agent to use or do: no library, command, type, flag or value."
            }
            Reason::Nothing => "A check on the person's past work found the part changed nothing.",
            Reason::Missed => {
                "A check on the person's past work found an agent didn't follow the part."
            }
        }
    }
}

/// The fewest words a part's body says what to do in.
pub const LEAST_WORDS: usize = 6;

/// What, in a part's words, names something for an agent to use or do: a
/// code span, a number, a flag, or a name written as code (`std::fs`,
/// `read_dir()`, `spawn_blocking`, `WalkDir`, `isReady`, `Cargo.toml`), or
/// in capitals (`HTTP`, `JSON`).
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?x)
        `
      | \d
      | (?:^|\s) --? [A-Za-z]
      | \w :: \w | \w \(\) | [A-Za-z0-9] _ [A-Za-z0-9]
      | \b [a-z]+ [A-Z] \w*
      | \b [A-Z] [a-z0-9]+ [A-Z] \w*
      | \b \w{2,} \. [a-z]{2,5} \b
      | \b [A-Z]{2,} \b
    ")
});

/// A word with a capital at its start.
static CAPITAL: LazyLock<Regex> = LazyLock::new(|| re(r"\b[A-Z][a-z]+\b"));

/// A word said to be a library, a command or the like: "the clap derive",
/// "the walkdir crate", "the package requests".
static KIND: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        \b([a-z][\w-]*)\s+(?:crate|library|package|module|command|gem|derive|macro|plugin)\b
      | \b(?:crate|library|package|module|command|gem)\s+([a-z][\w-]*)
    ")
});

/// Words before or after "library" and the like that aren't its name.
const NOT_NAMES: &[&str] = &[
    "a", "an", "the", "this", "that", "its", "their", "your", "our", "my", "one", "any", "some",
    "every", "each", "no", "another", "other", "own", "new", "whole", "same", "single", "or",
    "and", "to", "for", "of", "in", "is", "it", "once", "when", "with",
];

/// Whether a part's words name something for an agent to use or do: as
/// `NAMED` says, a word said to be a library or a command ("the clap
/// derive"), or a name with a capital where no sentence starts (Postgres,
/// Tokio, `Duration`). A name written as a plain word in lower case with
/// nothing to say what it is ("use thiserror") can't be told from a word,
/// so it isn't one here.
pub fn names_something(text: &str) -> bool {
    NAMED.is_match(text)
        || KIND.captures_iter(text).any(|c| {
            c.get(1)
                .or(c.get(2))
                .is_some_and(|w| !NOT_NAMES.contains(&w.as_str().to_lowercase().as_str()))
        })
        || CAPITAL.find_iter(text).any(|m| {
            let before = text[..m.start()].trim_end_matches([' ', '\t']);
            !(before.is_empty()
                || before.ends_with([
                    '.', '!', '?', ':', ';', '\n', '#', '-', '*', '>', '“', '"', '(',
                ]))
        })
}

/// What kelve's own checks find of a part as it's written: why to ask, and
/// kelve's question. The first that holds: left hanging, then too short,
/// then, in a skill about code, naming nothing for an agent to use or do,
/// then no code at all to show what to do. None when it reads as a part
/// that can hold.
pub fn of_part(heading: &str, body: &str, skill: &str) -> Option<(Reason, String)> {
    if let Some(word) = crate::learn::unfinished(body) {
        return Some((
            Reason::Hanging,
            format!("It ends on “{word}”. What comes after it?"),
        ));
    }
    if crate::md::words(body) < LEAST_WORDS {
        return Some((Reason::Short, Reason::Short.asked().into()));
    }
    let code = WorkKind::of(skill).is_some_and(|k| {
        !matches!(
            k,
            WorkKind::Everywhere | WorkKind::Docs | WorkKind::Words | WorkKind::Config
        )
    });
    if code && !names_something(&format!("{heading}\n{body}")) {
        return Some((Reason::Vague, Reason::Vague.asked().into()));
    }
    if code && !body.contains('`') {
        return Some((Reason::Example, Reason::Example.asked().into()));
    }
    None
}

/// A line of an answer that starts with `?`: a question for the person's
/// agent, which looks into it, never part of the answer. Its question, when
/// the line is one.
pub fn asked(line: &str) -> Option<&str> {
    line.trim_start()
        .strip_prefix('?')
        .map(str::trim)
        .filter(|q| !q.is_empty())
}

/// An answer as it goes into a skill: without its `?` lines, outside code,
/// and without the blank lines they leave.
pub fn without_asked(answer: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut fence = false;
    for line in answer.lines() {
        let plain = line.trim_start();
        if plain.starts_with("```") || plain.starts_with("~~~") {
            fence = !fence;
        }
        if !fence && asked(line).is_some() {
            continue;
        }
        if line.trim().is_empty() && out.last().is_none_or(|l| l.trim().is_empty()) {
            continue;
        }
        out.push(line);
    }
    out.join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 24 * 60 * 60 * 1000;

    fn q(debrief: i64, question: &str) -> Waiting {
        Waiting {
            debrief,
            key: format!("approach:{question}"),
            skill: "rust".into(),
            question: question.into(),
            heading: String::new(),
            corrected: false,
            size: 4,
            benchmarked: false,
            made: debrief * DAY,
            seen: None,
            skipped: 0,
            code_gone: false,
        }
    }

    fn order(all: &[Waiting], parts: &[&str], now: i64) -> Vec<String> {
        let parts: Vec<String> = parts.iter().map(|p| p.to_string()).collect();
        rank(all, &|_| parts.clone(), now)
            .iter()
            .map(|r| all[r.at].question.clone())
            .collect()
    }

    #[test]
    fn what_was_corrected_comes_first_then_what_reaches_furthest_then_benchmarks_then_the_newer() {
        let now = 10 * DAY;
        let mut corrected = q(1, "How should I walk a folder?");
        corrected.corrected = true;
        let mut big = q(2, "Where should an index go?");
        big.size = 60;
        let mut bench = q(3, "Which lock in async code?");
        bench.benchmarked = true;
        let newer = q(5, "When should a retry be a loop by hand?");
        let older = q(4, "Which failures are worth trying again?");
        let all = [newer, bench, older, big, corrected];
        assert_eq!(
            order(&all, &[], now),
            [
                "How should I walk a folder?",
                "Where should an index go?",
                "Which lock in async code?",
                "When should a retry be a loop by hand?",
                "Which failures are worth trying again?",
            ]
        );
    }

    #[test]
    fn how_you_works_questions_come_after_every_other_skills_and_a_correction_is_first_within_its_own()
     {
        let now = 10 * DAY;
        let how = |debrief: i64, question: &str, corrected: bool| Waiting {
            skill: "everywhere".into(),
            corrected,
            ..q(debrief, question)
        };
        // A correction about how to work, the newest of all; a choice kept
        // there from before; and two for a skill that can be scored, one a
        // correction.
        let style = how(9, "When should I stop and ask first?", true);
        let kept = how(8, "How much should one commit hold?", false);
        let choice = q(2, "Where should an index go?");
        let mut corrected = q(1, "How should I walk a folder?");
        corrected.corrected = true;
        let all = [style, kept, choice, corrected];
        assert_eq!(
            order(&all, &[], now),
            [
                // The skill that can be scored first, its correction first.
                "How should I walk a folder?",
                "Where should an index go?",
                // Then How you work, its correction first.
                "When should I stop and ask first?",
                "How much should one commit hold?",
            ]
        );
        // With nothing else waiting, its own are asked.
        assert_eq!(
            order(&all[..2], &[], now),
            [
                "When should I stop and ask first?",
                "How much should one commit hold?"
            ]
        );
    }

    #[test]
    fn the_same_question_in_two_pieces_of_work_is_one_and_reaches_further() {
        let now = 10 * DAY;
        let a = q(1, "When should blocking file work leave the async runtime?");
        let b = q(2, "When should blocking file work leave the runtime?");
        let mut big = q(3, "Where should an index go?");
        big.size = 20;
        let all = [a, b, big];
        let ranked = rank(&all, &|_| Vec::new(), now);
        assert_eq!(ranked.len(), 2);
        // Twice is further than a dozen lines; the newer of the two shows.
        assert_eq!(all[ranked[0].at].debrief, 2);
        assert_eq!(ranked[0].recurs(), 2);
        // In the same piece of work, two are two.
        let c = q(1, "When should blocking file work leave the async runtime?");
        let d = q(1, "When should blocking file work leave the runtime?");
        assert_eq!(rank(&[c, d], &|_| Vec::new(), now).len(), 2);
    }

    #[test]
    fn a_question_drops_out_when_its_code_is_gone_a_part_covers_it_it_was_let_go_twice_or_two_weeks_unseen()
     {
        let now = 20 * DAY;
        let fresh = q(19, "How should I walk a folder?");
        assert_eq!(dropped(&fresh, &[], now), None);
        let mut gone = fresh.clone();
        gone.code_gone = true;
        assert_eq!(dropped(&gone, &[], now), Some(Dropped::CodeGone));
        let mut headed = fresh.clone();
        headed.heading = "Walk folders with walkdir".into();
        assert_eq!(
            dropped(&headed, &["Walk folders with walkdir".into()], now),
            Some(Dropped::Covered)
        );
        assert_eq!(
            dropped(&fresh, &["How to walk a folder".into()], now),
            Some(Dropped::Covered)
        );
        assert_eq!(dropped(&fresh, &["Errors are one enum".into()], now), None);
        let mut once = fresh.clone();
        once.skipped = 1;
        assert_eq!(dropped(&once, &[], now), None);
        once.skipped = 2;
        assert_eq!(dropped(&once, &[], now), Some(Dropped::Skipped));
        let old = q(5, "How should I walk a folder?");
        assert_eq!(dropped(&old, &[], now), Some(Dropped::Unseen));
        // Seen lately, it stays.
        let mut seen = old.clone();
        seen.seen = Some(18 * DAY);
        assert_eq!(dropped(&seen, &[], now), None);
        assert_eq!(
            order(&[old, fresh], &[], now),
            ["How should I walk a folder?"]
        );
    }

    #[test]
    fn kelve_asks_under_a_part_left_hanging_too_short_vague_or_with_no_code_in_a_skill_about_code()
    {
        let ask =
            |heading: &str, body: &str, skill: &str| of_part(heading, body, skill).map(|(r, _)| r);
        assert_eq!(
            of_part("Walk folders with walkdir", "Use walkdir, because", "rust"),
            Some((
                Reason::Hanging,
                "It ends on “because”. What comes after it?".into()
            ))
        );
        // A finished sentence is never asked what comes after it.
        assert_eq!(
            ask(
                "Libraries or code by hand",
                "By hand while it fits on a screen; a library once it would need more than that.",
                "everywhere"
            ),
            None
        );
        assert_eq!(
            ask("Walk folders", "Use walkdir.", "rust"),
            Some(Reason::Short)
        );
        // Naming something, but with no code to show it.
        assert_eq!(
            ask(
                "Walk folders with WalkDir",
                "With a max depth, never a function that calls itself.",
                "rust"
            ),
            Some(Reason::Example)
        );
        assert_eq!(
            ask(
                "Walk folders with walkdir",
                "Use `walkdir` with a `max_depth`, never a function that calls itself.",
                "rust"
            ),
            None
        );
        // Words need no code, and nothing named.
        assert_eq!(
            ask(
                "Say what to do next",
                "Say what happens, then what to do next, in plain words.",
                "words"
            ),
            None
        );
        for r in Reason::ALL {
            assert_eq!(Reason::of(r.name()), Some(r));
        }
    }

    #[test]
    fn a_part_that_names_nothing_is_asked_what_exactly_and_one_that_names_anything_never_is() {
        let vague = Some((
            Reason::Vague,
            "What exactly should your agent use, or do? A part that names it usually changes what your agent does."
                .to_string(),
        ));
        for (heading, body) in [
            (
                "Handle errors properly",
                "Errors should be handled carefully and reported in a useful way.",
            ),
            (
                "Keep functions small",
                "A function should do one thing, so it's easy to read and test.",
            ),
            (
                "Write good tests",
                "Tests should cover what matters and fail when something breaks.",
            ),
            (
                "Be careful with concurrency",
                "Shared state is hard to get right, so think before you share it.",
            ),
            (
                "Libraries or code by hand",
                "By hand while it fits on a screen; a library once it would need more than that.",
            ),
        ] {
            assert_eq!(of_part(heading, body, "rust"), vague, "{heading}");
            assert_eq!(of_part(heading, body, "typescript"), vague, "{heading}");
        }
        // Real parts that name something: never asked what exactly.
        for (heading, body) in [
            (
                "Walk folders with walkdir",
                "Don't recurse over `read_dir` by hand; use `walkdir`, because it won't loop on a symlink.",
            ),
            (
                "Retry timeouts and 5xx, never a 4xx",
                "Retry only timeouts and server errors; a 4xx won't change by asking again, except a 429.",
            ),
            (
                "Bad arguments exit 2",
                "Exit 2 for bad arguments and 1 for the tool's own failures, so scripts can tell them apart.",
            ),
            (
                "Run clippy before handing over",
                "Run cargo clippy --all-targets before handing over, and fix every warning it gives.",
            ),
            (
                "Errors are one enum",
                "A library's errors are one enum, made with the thiserror derive, because callers match on Error variants.",
            ),
            (
                "Blocking work off the runtime",
                "Walking a folder goes in spawn_blocking, because it blocks the thread the runtime needs.",
            ),
            (
                "Paths are PathBuf, never String",
                "A path someone gives you may not be valid UTF-8, so keep it as the type that holds any path.",
            ),
            (
                "A duration is a Duration",
                "Never a bare number of seconds, because the unit is lost the moment it's passed on.",
            ),
            (
                "Store money as integers",
                "Keep amounts in the smallest unit, as Postgres bigint, so sums never round.",
            ),
            (
                "Speak JSON at the edges",
                "Everything that leaves the service goes out as JSON, so every client reads it the same way.",
            ),
            (
                "Pin versions in the manifest",
                "Each dependency's version is pinned in Cargo.toml, so a build next year builds the same.",
            ),
            (
                "Keep async state small",
                "Hold the lock only while you read, and use std::sync where nothing awaits under it.",
            ),
            (
                "Parse arguments once",
                "Parse arguments at the start with the clap derive, and pass the struct down, never the raw list.",
            ),
            (
                "Name booleans as questions",
                "Name a flag isReady or hasChildren, so a reader knows it's true or false without looking.",
            ),
        ] {
            assert!(names_something(&format!("{heading}\n{body}")), "{heading}");
            assert_ne!(
                of_part(heading, body, "rust").map(|(r, _)| r),
                Some(Reason::Vague),
                "{heading}"
            );
        }
        // How you work and words are never asked this, however vague.
        for skill in ["everywhere", "words", "docs"] {
            assert_eq!(
                of_part(
                    "Ask before going further",
                    "Ask before changing anything I didn't ask for, however small it looks.",
                    skill
                ),
                None,
                "{skill}"
            );
        }
        // Too short and left hanging come first.
        assert_eq!(
            of_part("Handle errors", "Handle them well.", "rust").map(|(r, _)| r),
            Some(Reason::Short)
        );
    }

    #[test]
    fn what_came_of_a_check_is_one_line_in_its_verdicts_words() {
        assert_eq!(
            result_line(
                "Walk folders with walkdir",
                "works",
                Some("changes"),
                "with it, your agent walked folders with walkdir on 3 past tasks"
            )
            .as_deref(),
            Some(
                "Your “Walk folders with walkdir” part: changes what your agent does. With it, your agent walked folders with walkdir on 3 past tasks."
            )
        );
        assert_eq!(
            result_line("Walk folders", "no_difference", Some("already_does"), "").as_deref(),
            Some("Your “Walk folders” part: your agent already does this.")
        );
        assert_eq!(
            result_line("Walk folders", "no_difference", Some("no_clear_change"), "").as_deref(),
            Some("Your “Walk folders” part: no clear change.")
        );
        // From before the six verdicts: its state, in a verdict's words.
        assert_eq!(
            result_line("Walk folders", "failed", None, "").as_deref(),
            Some("Your “Walk folders” part: not taken up.")
        );
        assert_eq!(
            result_line(
                "Walk folders",
                "failed",
                Some("worse"),
                "With it, the tests broke on 2 past tasks."
            )
            .as_deref(),
            Some(
                "Your “Walk folders” part: makes things worse. With it, the tests broke on 2 past tasks."
            )
        );
        // Not news: not enough yet, or nothing settled.
        assert_eq!(
            result_line("Walk folders", "unchecked", Some("not_enough"), "x"),
            None
        );
        assert_eq!(result_line("Walk folders", "running", None, ""), None);
        // Never "better".
        for v in crate::views::CheckVerdict::ALL {
            let l = result_line("A", "works", Some(v.name()), "").unwrap_or_default();
            assert!(!l.contains("better"), "{l}");
        }
    }

    #[test]
    fn only_areas_with_a_verified_benchmark_rank_as_such() {
        assert!(benchmarked("rust"));
        assert!(!benchmarked("words"));
        assert!(!benchmarked("my-own"));
    }

    #[test]
    fn a_question_for_the_agent_never_goes_into_the_skill() {
        assert_eq!(
            asked("? does walkdir follow links"),
            Some("does walkdir follow links")
        );
        assert_eq!(asked("  ?Why"), Some("Why"));
        assert_eq!(asked("?"), None);
        assert_eq!(asked("Why?"), None);
        let answer = "Use walkdir.\n? does it follow links\n\nIt doesn't, by default.\n\n```sh\n? not a question in code\n```";
        assert_eq!(
            without_asked(answer),
            "Use walkdir.\n\nIt doesn't, by default.\n\n```sh\n? not a question in code\n```"
        );
        assert_eq!(without_asked("? only a question"), "");
    }
}
