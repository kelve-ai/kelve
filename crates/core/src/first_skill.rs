//! The first skill (docs/skills.md): the kind of work a person teaches their
//! agent first, and how far along the way to proving it that's got. Teach it,
//! see it change what the agent does on your past tasks, then score it
//! against a standard agent. Pure: kelve's server brings the counts.

use crate::skills::work::WorkKind;
use crate::views::PathStage;

/// How many parts must change what the agent does before a verified score
/// is worth its runs. A first guess, to set from real skills once they're
/// calibrated.
pub const ENOUGH_WORKING: u32 = 3;

/// The kinds of work with a verified benchmark: kelve.ai's secret tasks,
/// which a score is earned on. The one list of them: the first skill is
/// always one of these, and only these have a track to a score.
pub const VERIFIED: [WorkKind; 3] = [WorkKind::Rust, WorkKind::Python, WorkKind::TypeScript];

/// The ones among [`VERIFIED`] kelve.ai has a bank of tasks for today, as
/// its offer lists them: Rust. Python and TypeScript are coming: Your
/// agent lists them, but starts no skill for them until their banks are.
pub const BANKED: [WorkKind; 1] = [WorkKind::Rust];

/// Whether kelve.ai has a bank of tasks for a kind of work today.
pub fn has_bank(work: WorkKind) -> bool {
    BANKED.contains(&work)
}

/// How many parts must hold in a skill for a verified score: the gate to
/// one (research/round-two-2026-11-09.md, 4).
pub const HOLDS_FOR_SCORE: u32 = 3;

/// What a skill's track says beside it: how many parts hold, and how many
/// more a verified score takes; a skill with no verified tasks says only
/// what holds. `scored` once it has a score. Holding is on a model: the
/// one its parts were checked with, named when kelve knows it ("2 parts
/// hold on Sonnet 5.5.").
pub fn track_line(holds: u32, has_tasks: bool, scored: bool, model: Option<&str>) -> String {
    let on = model.map(|m| format!(" on {m}")).unwrap_or_default();
    let hold = match holds {
        0 => "None hold yet.".to_string(),
        1 => format!("1 part holds{on}."),
        n => format!("{n} parts hold{on}."),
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
            track_line(0, true, false, None),
            "None hold yet. 3 for a verified score."
        );
        assert_eq!(
            track_line(1, true, false, None),
            "1 part holds. 2 more for a verified score."
        );
        assert_eq!(
            track_line(2, true, false, None),
            "2 parts hold. 1 more for a verified score."
        );
        assert_eq!(
            track_line(3, true, false, None),
            "3 parts hold. Ready for a verified score."
        );
        assert_eq!(
            track_line(5, true, false, None),
            "5 parts hold. Ready for a verified score."
        );
        assert_eq!(track_line(3, true, true, None), "3 parts hold");
        assert_eq!(track_line(2, false, false, None), "2 parts hold.");
        assert_eq!(track_line(0, false, false, None), "None hold yet.");
        // On the model they were checked with, when kelve knows it.
        assert_eq!(
            track_line(2, true, false, Some("Sonnet 5.5")),
            "2 parts hold on Sonnet 5.5. 1 more for a verified score."
        );
        assert_eq!(
            track_line(1, false, false, Some("Opus 5.5")),
            "1 part holds on Opus 5.5."
        );
        assert_eq!(
            track_line(3, true, true, Some("Sonnet 5.5")),
            "3 parts hold on Sonnet 5.5"
        );
        assert_eq!(
            track_line(0, true, false, Some("Sonnet 5.5")),
            "None hold yet. 3 for a verified score."
        );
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
        // Every bank is for a kind on the list; the rest of the list is coming.
        assert!(BANKED.iter().all(|w| has_tasks(*w)));
        assert!(has_bank(WorkKind::Rust));
        assert!(!has_bank(WorkKind::Python));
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
}
