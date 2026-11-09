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
//! part), and without commit bodies, which spell out the solution.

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

/// The past tasks to check a part on, the most relevant first, then the
/// newest: their ids.
pub fn pick(part: &Wanted<'_>, tasks: &[Candidate<'_>]) -> Vec<i64> {
    let mut scored: Vec<(u32, i64, i64)> = tasks
        .iter()
        .filter_map(|t| relevance(part, t).map(|s| (s, t.at, t.id)))
        .collect();
    scored.sort_by(|a, b| b.cmp(a));
    scored.into_iter().map(|(_, _, id)| id).collect()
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
