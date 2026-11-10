//! Which past tasks a part is checked on, and what each asks for.
//!
//! A part is checked on past tasks where it's relevant, not on whichever
//! are newest: those that touched the kind of files the skill is for, and,
//! best, where what the person ended up with touches what the part's signal
//! looks for. The task the part was taught from is its origin: it screens,
//! and never decides.
//!
//! A task's request is what the person first asked, without what they said
//! as the work went on, which is where they corrected it (and taught the
//! part), and without commit bodies, which spell out the solution. Past
//! tasks come from git history too (`from_commit`), so a part has work to be
//! checked on from the first day: a commit's subject, without how it was
//! done. And whatever the request, a run is never told the part's own
//! answer (`without_the_answer`).

use super::compare::Line;
use super::signal::Signal;
use super::work::{WorkKind, kind_of};

/// A past task, as task picking reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate<'a> {
    pub id: i64,
    pub request: &'a str,
    /// The lines the person's change added and took out, with their files.
    pub lines: &'a [Line],
    pub at: i64,
}

/// What task picking needs of a part.
#[derive(Clone, Copy, Debug)]
pub struct Wanted<'a> {
    /// The kind of work its skill is for: none, or Everywhere, for any.
    pub work: Option<WorkKind>,
    pub heading: &'a str,
    pub body: &'a str,
    pub signal: Option<&'a Signal>,
    /// The task it was taught from, which only screens.
    pub origin: Option<i64>,
}

/// Words too common to say what a part is about.
const COMMON: [&str; 24] = [
    "about", "after", "always", "because", "before", "every", "never", "other", "should", "their",
    "there", "these", "thing", "those", "through", "under", "using", "where", "which", "while",
    "with", "without", "would", "your",
];

fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| w.chars().count() >= 4)
        .map(str::to_lowercase)
        .filter(|w| !COMMON.contains(&w.as_str()))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// How relevant a past task is to a part: None when it isn't, else higher
/// for more relevant. It must touch the kind of files the skill is for; it
/// counts most when the person's change touches what the signal looks for,
/// then when it touches the signal's files, then for the part's words in
/// what was asked and the files.
pub fn relevance(part: &Wanted<'_>, task: &Candidate<'_>) -> Option<u32> {
    if part.origin == Some(task.id) || task.lines.is_empty() {
        return None;
    }
    let kind = part.work.filter(|k| *k != WorkKind::Everywhere);
    if let Some(kind) = kind
        && !task.lines.iter().any(|l| kind_of(&l.path) == Some(kind))
    {
        return None;
    }
    let mut score = 1;
    if let Some(s) = part.signal {
        if s.touches(task.lines) {
            score += 6;
        } else if !s.files.is_empty() && task.lines.iter().any(|l| s.about(&l.path)) {
            score += 2;
        } else if !s.files.is_empty() {
            return None;
        }
    }
    let mut paths: Vec<&str> = task.lines.iter().map(|l| l.path.as_str()).collect();
    paths.dedup();
    let seen = words(&format!("{} {}", task.request, paths.join(" ")));
    let shared = words(&format!("{} {}", part.heading, part.body))
        .into_iter()
        .filter(|w| seen.binary_search(w).is_ok())
        .count();
    Some(score + shared.min(3) as u32)
}

/// The past tasks to check a part on, the most relevant first, then, as
/// relevant, the smallest change, which runs soonest, then the newest:
/// their ids.
pub fn pick(part: &Wanted<'_>, tasks: &[Candidate<'_>]) -> Vec<i64> {
    let mut scored: Vec<(u32, usize, i64, i64)> = tasks
        .iter()
        .filter_map(|t| relevance(part, t).map(|s| (s, t.lines.len(), t.at, t.id)))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(b.2.cmp(&a.2)));
    scored.into_iter().map(|(_, _, _, id)| id).collect()
}

/// What a past task asks for, cleaned: the person's first message in the
/// work, or, with none, what its commits say in their subjects alone.
pub fn clean_request(said: &[String], subjects: &[String]) -> String {
    if let Some(first) = said.iter().map(|s| s.trim()).find(|s| !s.is_empty()) {
        return first.to_string();
    }
    subjects
        .iter()
        .map(|s| s.lines().next().unwrap_or_default().trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Words that start how something was done, in a commit's subject: what
/// follows spells out the solution.
const HOW: [&str; 8] = [
    " with ",
    " using ",
    " via ",
    " by ",
    " through ",
    " instead of ",
    " rather than ",
    " in favour of ",
];

/// Subjects that aren't a task anyone asked for: merges, reverts, releases
/// and bumps.
const NOT_A_TASK: [&str; 7] = [
    "merge ", "revert ", "release", "bump ", "version ", "wip", "fixup!",
];

/// The fewest words left of a subject for it to still say what was asked.
const LEAST_ASKED: usize = 3;

/// Cuts how something was done out of a line: code in backticks, issue
/// numbers in brackets, and everything from the first word that starts how
/// it was done, while what's left still says what was asked.
fn what_not_how(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for c in line.chars() {
        match c {
            '`' => in_code = !in_code,
            _ if in_code => {}
            _ => out.push(c),
        }
    }
    let mut text = out;
    while let Some(open) = text.rfind(" (")
        && let Some(close) = text[open..].find(')')
    {
        text.replace_range(open..open + close + 1, "");
    }
    let lower = text.to_lowercase();
    let cut = HOW
        .iter()
        .filter_map(|w| lower.find(w))
        .filter(|at| text[..*at].split_whitespace().count() >= LEAST_ASKED)
        .min();
    if let Some(at) = cut {
        text.truncate(at);
    }
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches([',', ';', ':', '-', '—'])
        .to_string()
}

/// What a commit asks for, as a past task from git history: its subject,
/// without how it was done; none when it's no task anyone asked for, or too
/// little is left to say what was.
pub fn from_commit(subject: &str) -> Option<String> {
    let first = subject.lines().next().unwrap_or_default().trim();
    let lower = first.to_lowercase();
    let area_free = lower
        .split_once(':')
        .map_or(lower.as_str(), |(_, r)| r.trim());
    if first.is_empty()
        || NOT_A_TASK
            .iter()
            .any(|n| lower.starts_with(n) || area_free.starts_with(n))
    {
        return None;
    }
    let asked = what_not_how(first);
    let said = asked.split_once(':').map_or(asked.as_str(), |(_, r)| r);
    (said.split_whitespace().count() >= LEAST_ASKED).then_some(asked)
}

/// What gives a part's answer away in a request: the names in its code
/// (backticks) and the names its signal looks for, lowercased, of four
/// letters or more.
pub fn answer_words(body: &str, signal: Option<&Signal>) -> Vec<String> {
    let mut words = Vec::new();
    let mut add = |text: &str| {
        for w in text.split(|c: char| !c.is_alphanumeric() && c != '_') {
            if w.chars().count() >= 4 && !COMMON.contains(&w.to_lowercase().as_str()) {
                words.push(w.to_lowercase());
            }
        }
    };
    for (i, span) in body.split('`').enumerate() {
        if i % 2 == 1 {
            add(span);
        }
    }
    if let Some(s) = signal {
        add(&s.pattern);
    }
    words.sort();
    words.dedup();
    words
}

fn names_any(text: &str, words: &[String]) -> bool {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|w| words.binary_search(&w.to_lowercase()).is_ok())
}

/// A request as a run is given it: without the sentences that name the
/// part's answer (`answer_words`), or, where a sentence would still say
/// what was asked without how, that much of it. A request that's all
/// answer is kept as it was, but for the words themselves.
pub fn without_the_answer(request: &str, words: &[String]) -> String {
    if words.is_empty() || !names_any(request, words) {
        return request.to_string();
    }
    let mut kept = Vec::new();
    for line in request.lines() {
        let mut sentences = Vec::new();
        for sentence in line.split_inclusive(['.', '!', '?']) {
            if !names_any(sentence, words) {
                sentences.push(sentence.trim().to_string());
                continue;
            }
            let cut = what_not_how(sentence);
            if !names_any(&cut, words) && cut.split_whitespace().count() >= LEAST_ASKED {
                let end = if sentence.trim_end().ends_with(['.', '!', '?']) {
                    "."
                } else {
                    ""
                };
                sentences.push(format!("{cut}{end}"));
            }
        }
        let line = sentences.join(" ");
        if !line.trim().is_empty() {
            kept.push(line);
        }
    }
    let out = kept.join("\n");
    if out.trim().is_empty() {
        return request
            .split_inclusive(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|w| {
                let bare = w.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_');
                words.binary_search(&bare.to_lowercase()).is_err()
            })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
    }
    out
}

/// Words a sentence can't end on.
const DANGLING: [&str; 16] = [
    "because", "so", "and", "or", "but", "unless", "when", "with", "to", "the", "a", "an", "of",
    "for", "that", "which",
];

/// Why a part can't be checked as written, when it can't: it's cut off
/// mid-sentence, or too short to act on.
pub fn uncheckable(heading: &str, body: &str) -> Option<&'static str> {
    let text = if body.trim().is_empty() {
        heading
    } else {
        body
    };
    let text = text.trim_end();
    if text.split_whitespace().count() + heading.split_whitespace().count() < 3 {
        return Some("It’s too short to act on: say what to do, and why.");
    }
    // A code block or a list ends a part as it is.
    if text.ends_with("```")
        || text
            .lines()
            .last()
            .is_some_and(|l| l.trim_start().starts_with(['-', '*']))
    {
        return None;
    }
    let last = text
        .rsplit(|c: char| c.is_whitespace())
        .next()
        .unwrap_or_default();
    let bare = last
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    if last.ends_with([',', ':', ';', '(', '-', '—', '–'])
        || (!last.ends_with(['.', '!', '?', ')', '`', '"', '”', '’', '*'])
            && DANGLING.contains(&bare.as_str()))
    {
        return Some("It ends mid-sentence. Finish it, and it can be checked.");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::signal::SignalKind;

    fn lines(path: &str, text: &str) -> Vec<Line> {
        vec![Line::new(path, true, text)]
    }

    #[test]
    fn a_part_is_checked_on_tasks_where_it_is_relevant_not_the_newest() {
        let walk = Signal {
            kind: SignalKind::Adds,
            pattern: "WalkDir::new".into(),
            files: vec![".rs".into()],
        };
        let part = Wanted {
            work: Some(WorkKind::Rust),
            heading: "Walking directories",
            body: "`walkdir` with `max_depth`, for less code to get wrong.",
            signal: Some(&walk),
            origin: Some(1),
        };
        let css = lines("web/app.css", "color: red;");
        let rust = lines("src/fetch.rs", "let x = y?;");
        let walked = lines("src/scan.rs", "for e in WalkDir::new(root) {");
        let tasks = [
            Candidate {
                id: 1,
                request: "walk the folders",
                lines: &walked,
                at: 50,
            },
            Candidate {
                id: 2,
                request: "make it red",
                lines: &css,
                at: 40,
            },
            Candidate {
                id: 3,
                request: "fetch errors",
                lines: &rust,
                at: 30,
            },
            Candidate {
                id: 4,
                request: "scan directories",
                lines: &walked,
                at: 10,
            },
        ];
        // The origin screens only; CSS work isn't Rust work; the task where the
        // person walked directories comes first, though it's the oldest.
        assert_eq!(pick(&part, &tasks), [4, 3]);
        // Without a signal, Rust work all counts, the part's words first.
        let plain = Wanted {
            signal: None,
            origin: None,
            ..part
        };
        assert_eq!(pick(&plain, &tasks), [4, 1, 3]);
        // A skill for every kind of work takes any.
        let any = Wanted {
            work: Some(WorkKind::Everywhere),
            ..plain
        };
        assert_eq!(pick(&any, &tasks).len(), 4);
        // A task with no change to read isn't one.
        let empty = [Candidate {
            id: 9,
            request: "x",
            lines: &[],
            at: 1,
        }];
        assert!(pick(&any, &empty).is_empty());
        // As relevant, the smaller change first: it runs sooner.
        let big: Vec<Line> = (0..40)
            .map(|i| Line::new("src/fetch.rs", true, &format!("let x{i} = y?;")))
            .collect();
        let sized = [
            Candidate {
                id: 5,
                request: "fetch errors",
                lines: &big,
                at: 60,
            },
            Candidate {
                id: 6,
                request: "fetch errors",
                lines: &rust,
                at: 20,
            },
        ];
        assert_eq!(pick(&any, &sized), [6, 5]);
    }

    #[test]
    fn a_request_is_what_was_first_asked_without_corrections_or_commit_bodies() {
        let said = vec![
            " ".to_string(),
            "List the folders worked in lately.".to_string(),
            "No, use walkdir with max_depth.".to_string(),
        ];
        assert_eq!(
            clean_request(&said, &[]),
            "List the folders worked in lately."
        );
        let commits = vec![
            "earlier: the first debrief looks near\n\nTwo levels down, walkdir, spawn_blocking."
                .to_string(),
            "earlier: and in git's own files".to_string(),
        ];
        assert_eq!(
            clean_request(&[], &commits),
            "earlier: the first debrief looks near\nearlier: and in git's own files"
        );
    }

    #[test]
    fn a_commit_asks_for_what_it_did_not_how() {
        assert_eq!(
            from_commit("engine: walk the folders with `walkdir` and max_depth (#50)").as_deref(),
            Some("engine: walk the folders")
        );
        assert_eq!(
            from_commit("Retry failed downloads using the backoff crate\n\nThree tries.")
                .as_deref(),
            Some("Retry failed downloads")
        );
        // Kept whole when cutting would leave too little.
        assert_eq!(
            from_commit("fix: by hand").as_deref(),
            None,
            "too little is asked"
        );
        // Too little before the how to cut there.
        assert_eq!(
            from_commit("Read files with no blocking").as_deref(),
            Some("Read files with no blocking")
        );
        for not in [
            "Merge branch 'v2'",
            "release: 0.1.9 (#51)",
            "Revert \"x\"",
            "bump serde",
        ] {
            assert_eq!(from_commit(not), None, "{not}");
        }
    }

    #[test]
    fn a_run_is_never_told_the_parts_answer() {
        let walk = Signal {
            kind: SignalKind::Adds,
            pattern: "WalkDir::new".into(),
            files: vec![".rs".into()],
        };
        let words = answer_words(
            "Use `walkdir` with `max_depth`, for less code.",
            Some(&walk),
        );
        assert_eq!(words, ["max_depth", "walkdir"]);
        assert_eq!(
            without_the_answer("List the folders worked in lately, with walkdir.", &words),
            "List the folders worked in lately."
        );
        assert_eq!(
            without_the_answer(
                "List the folders worked in lately. Use WalkDir for it.",
                &words
            ),
            "List the folders worked in lately."
        );
        // Nothing of the answer: as it was.
        assert_eq!(
            without_the_answer("Add a --quiet flag.", &words),
            "Add a --quiet flag."
        );
        // All answer: the words go, the rest stays.
        assert_eq!(
            without_the_answer("walkdir everything", &words),
            "everything"
        );
    }

    #[test]
    fn a_part_cut_off_mid_sentence_cant_be_checked() {
        assert!(
            uncheckable(
                "Blocking work and caches in async code",
                "`spawn_blocking`, with a process-wide `static` behind a `Mutex`, because"
            )
            .is_some_and(|w| w.contains("mid-sentence"))
        );
        assert!(uncheckable("Walking", "Use `walkdir` with").is_some());
        assert!(uncheckable("Walking", "Use `walkdir`, and:").is_some());
        assert_eq!(
            uncheckable(
                "Walking directories",
                "`walkdir` with `max_depth`, for less code to get wrong."
            ),
            None
        );
        assert_eq!(
            uncheckable("Never unwrap outside tests", "Return the error instead"),
            None
        );
        assert_eq!(
            uncheckable("Errors", "- one enum\n- a message for each"),
            None
        );
        assert!(uncheckable("Walk", "").is_some_and(|w| w.contains("too short")));
    }
}
