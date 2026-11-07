//! The first skill (docs/skills.md): the kind of work a person teaches their
//! agent first, and how far along the way to proving it that's got. Teach it,
//! see it change what the agent does, pick it blind on your own work, then
//! score it against a standard agent. Pure: kelve's server brings the counts.

use crate::skills::work::WorkKind;
use crate::views::{FirstSkillView, PathStage, WorkChoice};

/// How many parts must change what the agent does before a blind test is
/// worth its runs. A first guess, to set from real skills once they're
/// calibrated.
pub const ENOUGH_WORKING: u32 = 3;
/// How many blind picks say something.
pub const ENOUGH_PICKS: u32 = 3;

/// Whether kelve.ai has secret tasks for a kind of work.
pub fn has_tasks(work: WorkKind) -> bool {
    work == WorkKind::Rust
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
    /// Blind picks since it was chosen: how many were the agent, of how many.
    pub picked: u32,
    pub of: u32,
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
        return PathStage::Teach;
    }
    if f.works < ENOUGH_WORKING {
        return PathStage::Check;
    }
    if f.of < ENOUGH_PICKS {
        return PathStage::Pick;
    }
    if f.picked * 2 <= f.of {
        return PathStage::NotShowing;
    }
    if f.has_tasks {
        PathStage::Score
    } else {
        PathStage::Proven
    }
}

/// How many of the four steps are done.
pub fn done(stage: PathStage) -> u32 {
    match stage {
        PathStage::Teach => 0,
        PathStage::Check => 1,
        PathStage::Pick | PathStage::NotShowing => 2,
        PathStage::Score | PathStage::Proven | PathStage::NoClear => 3,
        PathStage::Scored => 4,
    }
}

/// A count of things taught.
fn things(n: u32) -> String {
    if n == 1 {
        "1 thing".to_string()
    } else {
        format!("{n} things")
    }
}

/// What the agent asks, with where its button leads, if it has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Next {
    pub text: String,
    pub action: Option<&'static str>,
    pub to: Option<String>,
}

/// What the agent says about it, and asks.
pub fn words(v: &FirstSkillView) -> (String, Option<Next>) {
    let label = &v.label;
    match v.stage {
        PathStage::Teach => (
            format!(
                "So far I’m a standard agent. Give me something to do, and you can teach me about {label} in its debrief."
            ),
            None,
        ),
        PathStage::Check => (
            format!(
                "You’ve taught me {} about {label} that a standard agent was never told.",
                things(v.taught)
            ),
            None,
        ),
        PathStage::Pick => (
            format!(
                "{} you taught me change what I do. Want to find out if you’d pick me?",
                things(v.works)
            ),
            Some(Next {
                text: "I redo some of your past tasks twice, with your skills and as a standard agent. You pick, without knowing which is which.".into(),
                action: Some("Test me"),
                to: Some("agent/fits".into()),
            }),
        ),
        PathStage::NotShowing => (
            format!(
                "You picked the standard agent in {} of {}. What you’ve taught me isn’t showing yet.",
                v.of - v.picked,
                v.of
            ),
            Some(Next {
                text: "Next debrief, look for what I get wrong that you’d correct. Corrections make the strongest parts.".into(),
                action: None,
                to: None,
            }),
        ),
        PathStage::Score => (
            format!(
                "You picked me in {} of {} blind tests. Now you know. Want a score you can show anyone?",
                v.picked, v.of
            ),
            Some(Next {
                text: "My runs on secret tasks, against a standard agent. You see what goes first.".into(),
                action: Some("Get a verified score"),
                to: Some("agent/score/new".into()),
            }),
        ),
        PathStage::Proven => (
            format!(
                "You picked me in {} of {} blind tests on your {label}. There are no verified scores for {label} yet, so that’s your proof.",
                v.picked, v.of
            ),
            Some(Next {
                text: format!("Keep going with {label}, or pick what I get better at next."),
                action: Some("Pick what’s next"),
                to: Some("agent/first".into()),
            }),
        ),
        PathStage::NoClear => (
            "No clear difference from a standard agent, on these tasks. They test what any expert would agree on, not your own way of working.".to_string(),
            Some(Next {
                text: "Keep teaching me, and try again when you’ve taught more.".into(),
                action: v.run.is_some().then_some("See the score"),
                to: v.run.as_ref().map(|r| format!("agent/score/{r}")),
            }),
        ),
        PathStage::Scored => (
            format!(
                "Better than a standard agent on {} of {} {label} tasks. What should I get better at next?",
                v.better, v.tasks
            ),
            Some(Next {
                text: format!("Go deeper on {label}, or start on something new. What I know stays."),
                action: Some("Pick what’s next"),
                to: Some("agent/first".into()),
            }),
        ),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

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
        assert_eq!(at(f), PathStage::Pick);
        f.of = 2;
        f.picked = 2;
        assert_eq!(at(f), PathStage::Pick, "two picks say too little");
        f.of = 5;
        f.picked = 4;
        assert_eq!(at(f), PathStage::Score);
        f.scored = Some(false);
        assert_eq!(at(f), PathStage::NoClear);
        f.scored = Some(true);
        assert_eq!(at(f), PathStage::Scored);
        assert_eq!(done(PathStage::Scored), 4);
    }

    #[test]
    fn with_no_tasks_your_own_picks_are_the_proof_and_a_tie_isnt() {
        let f = Facts {
            taught: 3,
            works: 3,
            picked: 4,
            of: 5,
            has_tasks: false,
            scored: None,
        };
        assert_eq!(at(f), PathStage::Proven);
        assert_eq!(
            at(Facts {
                picked: 2,
                of: 4,
                ..f
            }),
            PathStage::NotShowing
        );
    }

    #[test]
    fn only_kinds_of_work_can_be_chosen_rust_alone_has_tasks_for_now() {
        assert!(choosable("rust"));
        assert!(choosable("swift"));
        assert!(!choosable("everywhere"));
        assert!(!choosable("config"));
        assert!(!choosable("<script>"));
        let all = choices();
        assert_eq!(all.iter().filter(|c| c.verified).count(), 1);
        assert_eq!(all[0].name, "rust");
        assert!(all[0].common);
    }

    #[test]
    fn what_it_says_names_no_model_and_counts_plainly() {
        let v = FirstSkillView {
            work: "rust".into(),
            label: "Rust".into(),
            skill: Some("rust".into()),
            taught: 1,
            works: 0,
            checking: 0,
            stage: PathStage::Check,
            done: 1,
            picked: 0,
            of: 0,
            has_tasks: true,
            better: 0,
            tasks: 0,
            run: None,
        };
        let (say, next) = words(&v);
        assert!(say.contains("1 thing about Rust"));
        assert!(next.is_none());
        assert!(!say.contains("model"));
    }
}
