//! The first skill (docs/skills.md): the kind of work a person teaches their
//! agent first, and how far along the way to proving it that's got. Teach it,
//! see it change what the agent does on your past tasks, then score it
//! against a standard agent. Pure: kelve's server brings the counts.

use crate::skills::work::WorkKind;
use crate::views::{PathStage, WorkChoice};

/// How many parts must change what the agent does before a verified score
/// is worth its runs. A first guess, to set from real skills once they're
/// calibrated.
pub const ENOUGH_WORKING: u32 = 3;

/// The kinds of work with a verified benchmark: kelve.ai's secret tasks,
/// which a score is earned on. The one list of them: the first skill is
/// always one of these, and only these have a track to a score.
pub const VERIFIED: [WorkKind; 3] = [WorkKind::Rust, WorkKind::Python, WorkKind::TypeScript];

/// How many parts must hold in a skill for a verified score: the gate to
/// one (research/round-two-2026-11-09.md, 4).
pub const HOLDS_FOR_SCORE: u32 = 3;

/// What a skill's track says beside it: how many parts hold, and how many
/// more a verified score takes; a skill with no verified tasks says only
/// what holds. `scored` once it has a score.
pub fn track_line(holds: u32, has_tasks: bool, scored: bool) -> String {
    let hold = match holds {
        0 => "None hold yet.".to_string(),
        1 => "1 part holds.".to_string(),
        n => format!("{n} parts hold."),
    };
    if !has_tasks {
        return hold;
    }
    if scored {
        return hold.trim_end_matches('.').to_string();
    }
    match HOLDS_FOR_SCORE.saturating_sub(holds) {
        0 => format!("{hold} Ready for a verified score."),
        n if holds == 0 => format!("{hold} {n} for a verified score."),
        n => format!("{hold} {n} more for a verified score."),
    }
}

/// Whether kelve.ai has secret tasks for a kind of work.
pub fn has_tasks(work: WorkKind) -> bool {
    VERIFIED.contains(&work)
}

/// The kinds with a verified benchmark, as a sentence lists them: "Rust,
/// Python and TypeScript", or with `or`, "Rust, Python or TypeScript".
pub fn verified_said(or: bool) -> String {
    let labels: Vec<&str> = VERIFIED.iter().map(|w| w.label()).collect();
    crate::text::listed(&labels, if or { "or" } else { "and" })
}

/// The kinds offered first, before "Something else".
const COMMON: [WorkKind; 5] = [
    WorkKind::Rust,
    WorkKind::TypeScript,
    WorkKind::Python,
    WorkKind::Go,
    WorkKind::JavaScript,
];

/// What can be chosen: the kinds people mostly work in first. Everything
/// isn't a kind of work, and nobody sets out to get better at config.
pub fn choices() -> Vec<WorkChoice> {
    let of = |w: WorkKind, common: bool| WorkChoice {
        name: w.name().to_string(),
        label: w.label().to_string(),
        verified: has_tasks(w),
        common,
    };
    COMMON
        .iter()
        .map(|w| of(*w, true))
        .chain(
            WorkKind::ALL
                .iter()
                .filter(|w| {
                    !COMMON.contains(w) && !matches!(w, WorkKind::Everywhere | WorkKind::Config)
                })
                .map(|w| of(*w, false)),
        )
        .collect()
}

/// Whether a kind can be chosen, by its name.
pub fn choosable(name: &str) -> bool {
    choices().iter().any(|c| c.name == name)
}

/// What's known of how it's going.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub taught: u32,
    pub works: u32,
    /// Whether kelve.ai has tasks for it.
    pub has_tasks: bool,
    /// The latest verified run's result since it was chosen.
    pub scored: Option<bool>,
}

/// Where it's got to.
pub fn stage(f: Facts) -> PathStage {
    if let Some(verified) = f.scored {
        return if verified {
            PathStage::Scored
        } else {
            PathStage::NoClear
        };
    }
    if f.taught == 0 {
        PathStage::Teach
    } else if f.works < ENOUGH_WORKING {
        PathStage::Check
    } else if f.has_tasks {
        PathStage::Score
    } else {
        PathStage::Proven
    }
}

/// How many of the three steps are done.
pub fn done(stage: PathStage) -> u32 {
    match stage {
        PathStage::Teach => 0,
        PathStage::Check => 1,
        PathStage::Score | PathStage::Proven | PathStage::NoClear => 2,
        PathStage::Scored => 3,
    }
}

#[cfg(test)]
mod track_tests {
    use super::track_line;

    #[test]
    fn a_track_says_what_holds_and_how_many_more_a_score_takes() {
        assert_eq!(
            track_line(0, true, false),
            "None hold yet. 3 for a verified score."
        );
        assert_eq!(
            track_line(1, true, false),
            "1 part holds. 2 more for a verified score."
        );
        assert_eq!(
            track_line(2, true, false),
            "2 parts hold. 1 more for a verified score."
        );
        assert_eq!(
            track_line(3, true, false),
            "3 parts hold. Ready for a verified score."
        );
        assert_eq!(
            track_line(5, true, false),
            "5 parts hold. Ready for a verified score."
        );
        assert_eq!(track_line(3, true, true), "3 parts hold");
        assert_eq!(track_line(2, false, false), "2 parts hold.");
        assert_eq!(track_line(0, false, false), "None hold yet.");
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    #[test]
    fn the_first_skill_is_one_with_a_verified_benchmark() {
        assert!(has_tasks(WorkKind::Rust));
        assert!(has_tasks(WorkKind::Python));
        assert!(has_tasks(WorkKind::TypeScript));
        assert!(!has_tasks(WorkKind::Go));
        assert!(!has_tasks(WorkKind::Docs));
        assert_eq!(verified_said(true), "Rust, Python or TypeScript");
        assert_eq!(verified_said(false), "Rust, Python and TypeScript");
    }

    fn at(f: Facts) -> PathStage {
        stage(f)
    }

    #[test]
    fn it_goes_step_by_step_and_never_offers_a_score_too_soon() {
        let mut f = Facts {
            has_tasks: true,
            ..Facts::default()
        };
        assert_eq!(at(f), PathStage::Teach);
        f.taught = 4;
        f.works = 2;
        assert_eq!(at(f), PathStage::Check);
        f.works = 3;
        assert_eq!(at(f), PathStage::Score);
        assert_eq!(done(PathStage::Score), 2);
        f.scored = Some(false);
        assert_eq!(at(f), PathStage::NoClear);
        f.scored = Some(true);
        assert_eq!(at(f), PathStage::Scored);
        assert_eq!(done(PathStage::Scored), 3);
    }

    #[test]
    fn with_no_tasks_your_checks_are_the_proof() {
        let f = Facts {
            taught: 3,
            works: 3,
            has_tasks: false,
            scored: None,
        };
        assert_eq!(at(f), PathStage::Proven);
    }

    #[test]
    fn only_kinds_of_work_can_be_chosen_three_have_tasks_for_now() {
        assert!(choosable("rust"));
        assert!(choosable("swift"));
        assert!(!choosable("everywhere"));
        assert!(!choosable("config"));
        assert!(!choosable("<script>"));
        let all = choices();
        assert_eq!(all.iter().filter(|c| c.verified).count(), VERIFIED.len());
        assert_eq!(all[0].name, "rust");
        assert!(all[0].common);
    }
}
