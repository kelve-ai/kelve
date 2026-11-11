//! Checking a part of a skill on the person's past work (docs/skills.md, "Each
//! part is checked"): reading the changes its runs made, and what a blind
//! judge answered. kelve prepares each run, starts it headless inside its
//! agent's own sandbox, and reads the run's folder itself: the change, from
//! the copy against the commit it started from, the transcript, and how the
//! build and the tests went (`runs`). Whether a run did what the part says is the
//! part's signal's to say (`signal`), or a blind judge's, and the verdict is
//! kelve's, in code (`verdict`). How close a run came to what the person kept
//! decides nothing: what they kept is often other work, and a part that
//! corrects the agent moves its work away from it.

use serde::Deserialize;

use crate::views::CheckStage;

/// A line a change added or took out, in a file.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Line {
    pub path: String,
    pub added: bool,
    /// The line's words, its spaces made single and trimmed: indenting it
    /// again doesn't make it another line.
    pub text: String,
}

impl Line {
    pub fn new(path: &str, added: bool, text: &str) -> Line {
        Line {
            path: path.trim().to_string(),
            added,
            text: text.split_whitespace().collect::<Vec<_>>().join(" "),
        }
    }
}

/// Which of two changes a blind judge says does what the part says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Does {
    A,
    B,
    Both,
    Neither,
    /// It can't tell.
    Unclear,
}

impl Does {
    pub fn name(self) -> &'static str {
        match self {
            Does::A => "a",
            Does::B => "b",
            Does::Both => "both",
            Does::Neither => "neither",
            Does::Unclear => "unclear",
        }
    }

    pub fn of(name: &str) -> Option<Does> {
        [Does::A, Does::B, Does::Both, Does::Neither, Does::Unclear]
            .into_iter()
            .find(|d| d.name() == name.trim().to_lowercase())
    }

    /// Whether each change did it, as (a, b): None when it can't tell.
    fn as_pair(self) -> Option<(bool, bool)> {
        match self {
            Does::A => Some((true, false)),
            Does::B => Some((false, true)),
            Does::Both => Some((true, true)),
            Does::Neither => Some((false, false)),
            Does::Unclear => None,
        }
    }
}

/// What the blind judge found, both ways round: in the first order the run
/// with the part was A, in the second it was B. Whether each run did what
/// the part says, as (with, without), counts only when both orders agree;
/// otherwise neither says.
pub fn judged(with_first: Does, with_second: Does) -> (Option<bool>, Option<bool>) {
    match (with_first.as_pair(), with_second.as_pair()) {
        (Some((w1, wo1)), Some((wo2, w2))) if w1 == w2 && wo1 == wo2 => (Some(w1), Some(wo1)),
        _ => (None, None),
    }
}

/// One check of a part on a past task, as kelve's running of it stands:
/// what the skills page says of a check while it runs is worked out from
/// these alone (`progress`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckJob {
    /// The runs of the agent it takes: one for a screen, else two.
    pub runs: u32,
    /// kelve has what it found.
    pub done: bool,
    /// An agent holds its job, or has handed its answer in.
    pub taken: bool,
    /// The agent handed its answer in, and kelve is reading it.
    pub answered: bool,
    /// Runs the agent said it started, and finished.
    pub started: u32,
    pub finished: u32,
    /// Taken so lately the agent hasn't had time to start a run.
    pub fresh: bool,
    /// The agent said something of it once, and then went quiet.
    pub heard: bool,
}

impl CheckJob {
    /// An agent is at it: a run started and not finished, or one about to.
    fn going(&self) -> bool {
        !self.done
            && self.taken
            && !self.answered
            && self.finished < self.runs
            && (self.started > 0 || self.fresh)
    }

    /// Every run is done, and the agent, or kelve, is comparing them.
    fn comparing(&self) -> bool {
        !self.done && self.taken && (self.answered || self.finished >= self.runs)
    }
}

/// How far a check has got: its stage, the runs done of how many, and
/// whether an agent took some of it and went quiet. Only what the agent
/// said counts as under way: a job taken and set aside is waiting.
pub fn progress(jobs: &[CheckJob]) -> (CheckStage, u32, u32, bool) {
    let all: u32 = jobs.iter().map(|j| j.runs).sum();
    let done: u32 = jobs
        .iter()
        .map(|j| {
            if j.done || j.answered {
                j.runs
            } else if j.taken {
                j.finished.min(j.runs)
            } else {
                0
            }
        })
        .sum();
    // Comparing once every run is done; while some are and others wait, the
    // agent is between them, still checking.
    let open: Vec<&CheckJob> = jobs.iter().filter(|j| !j.done).collect();
    let stage = if !open.is_empty() && open.iter().all(|j| j.comparing()) {
        CheckStage::Comparing
    } else if open.iter().any(|j| j.going() || j.comparing()) {
        CheckStage::Checking
    } else {
        CheckStage::Waiting
    };
    let quiet = stage == CheckStage::Waiting
        && jobs
            .iter()
            .any(|j| !j.done && (j.heard || (j.taken && !j.answered && !j.fresh)));
    (stage, done, all, quiet)
}
