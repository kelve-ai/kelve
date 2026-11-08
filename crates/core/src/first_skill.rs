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
/// The fewest blind picks that say anything at all.
pub const FEWEST_PICKS: u32 = 3;
/// How sure to be that the person really prefers their agent before a
/// verified score is offered: nine in ten. Two picks of three is met by a
/// coin toss half the time; three of three, five of six or six of eight
/// isn't (research/benchmarks-and-loop.md, §1.2).
pub const ENOUGH_SURE: f64 = 0.9;

/// How sure it is that the person really prefers their agent, from `picked`
/// blind picks for it of `of`, taking any preference as equally likely to
/// begin with: the chance a fair coin tossed `of + 1` times comes up heads
/// at most `picked` times. Half when the picks are even, 0.94 at three of
/// three, 0.69 at two of three.
pub fn preferred(picked: u32, of: u32) -> f64 {
    let picked = picked.min(of);
    let n = of + 1;
    // The binomial's mass, one term at a time, so it needs no big numbers.
    let mut term = 0.5f64.powi(i32::try_from(n).unwrap_or(i32::MAX));
    let mut sum = 0.0;
    for i in 0..=picked {
        sum += term;
        term *= f64::from(n - i) / f64::from(i + 1);
    }
    sum.clamp(0.0, 1.0)
}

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
    /// Blind picks since it was chosen: how many were the agent, of how
    /// many. "About the same" says nothing either way, and isn't counted.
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
    if f.of < FEWEST_PICKS {
        return PathStage::Pick;
    }
    let sure = preferred(f.picked, f.of);
    if sure < 0.5 {
        return PathStage::NotShowing;
    }
    if sure < ENOUGH_SURE {
        return PathStage::Pick;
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

/// A count, as a word when it's small: "One more".
fn more(n: u32) -> String {
    match n {
        1 => "One more".to_string(),
        2 => "Two more".to_string(),
        n => format!("{n} more"),
    }
}

/// A count of parts.
fn parts(n: u32) -> String {
    if n == 1 {
        "1 part".to_string()
    } else {
        format!("{n} parts")
    }
}

/// How far it's come, in a line beside the agent on home: what was taught,
/// what held, and what that opens.
pub fn meter(v: &FirstSkillView) -> String {
    let label = &v.label;
    let so_far = format!("{} taught, {} work.", parts(v.taught), v.works);
    match v.stage {
        PathStage::Teach => format!("Nothing taught yet. Teach me about {label} in a debrief."),
        PathStage::Check if v.works == 0 && v.taught == 1 => {
            "1 part taught. Check it, and it starts to count.".to_string()
        }
        PathStage::Check if v.works == 0 => format!(
            "{} taught. Check them, and they start to count.",
            parts(v.taught)
        ),
        PathStage::Check => format!(
            "{so_far} {} and you can test me.",
            more(ENOUGH_WORKING.saturating_sub(v.works))
        ),
        PathStage::Pick if v.of == 0 => format!("{so_far} You can test me now."),
        PathStage::Pick => {
            // One more pick for the agent would settle it, or it takes a few.
            let next = if preferred(v.picked + 1, v.of + 1) >= ENOUGH_SURE {
                "One more"
            } else {
                "A few more"
            };
            format!(
                "You picked me in {} of {}. {next} and we’ll know.",
                v.picked, v.of
            )
        }
        PathStage::NotShowing => format!(
            "You picked the standard agent in {} of {}. Teach me what I get wrong.",
            v.of - v.picked,
            v.of
        ),
        PathStage::Score => format!(
            "You picked me in {} of {}. Next, a score you can show anyone.",
            v.picked, v.of
        ),
        PathStage::Proven => format!(
            "You picked me in {} of {}. There are no verified scores for {label} yet, so that’s your proof.",
            v.picked, v.of
        ),
        PathStage::NoClear => {
            "No clear difference from a standard agent on these tasks. Keep teaching me."
                .to_string()
        }
        PathStage::Scored => format!(
            "Better than a standard agent on {} of {} {label} tasks.",
            v.better, v.tasks
        ),
    }
}

/// The next thing to do for it, when there's one: a heading written as
/// what the person would do, a line on what it is, and where it leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Next {
    pub title: String,
    pub sub: String,
    pub to: String,
}

/// What's next for it on home, when it's the person's to do.
pub fn next(v: &FirstSkillView) -> Option<Next> {
    let label = &v.label;
    let next = |title: String, sub: &str, to: String| {
        Some(Next {
            title,
            sub: sub.to_string(),
            to,
        })
    };
    match v.stage {
        PathStage::Teach | PathStage::Check | PathStage::NotShowing => None,
        PathStage::Pick => next(
            "Test me on your own work".into(),
            "I redo some of your past tasks twice, with your skills and without. You pick the one you’d keep, without knowing which is which.",
            "agent/fits".into(),
        ),
        PathStage::Score => next(
            format!("Get a verified score for {label}"),
            "Secret tasks, done by me and by a standard agent. Hidden tests check both. You see what goes first.",
            "agent/score/new".into(),
        ),
        PathStage::Proven => next(
            "Pick what I get better at next".into(),
            &format!("Keep going with {label}, or start on something new. What I know stays."),
            "agent/first".into(),
        ),
        PathStage::NoClear => v.run.as_ref().and_then(|r| {
            next(
                "See the score".into(),
                "The tasks test what any expert would agree on, not your own way of working. Keep teaching me, and try again when a new model comes out.",
                format!("agent/score/{r}"),
            )
        }),
        PathStage::Scored => next(
            "Pick what I get better at next".into(),
            &format!("Go deeper on {label}, or start on something new. What I know stays."),
            "agent/first".into(),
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
        f.of = 3;
        f.picked = 2;
        assert_eq!(
            at(f),
            PathStage::Pick,
            "two of three is a coin toss half the time"
        );
        f.of = 5;
        f.picked = 4;
        assert_eq!(
            at(f),
            PathStage::Pick,
            "four of five is 0.89 sure: not quite"
        );
        f.of = 6;
        f.picked = 5;
        assert_eq!(at(f), PathStage::Score);
        f.of = 3;
        f.picked = 3;
        assert_eq!(at(f), PathStage::Score, "three of three is 0.94 sure");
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
            picked: 5,
            of: 6,
            has_tasks: false,
            scored: None,
        };
        assert_eq!(at(f), PathStage::Proven);
        // Even picks say nothing yet; more against than for says it isn't showing.
        assert_eq!(
            at(Facts {
                picked: 2,
                of: 4,
                ..f
            }),
            PathStage::Pick
        );
        assert_eq!(
            at(Facts {
                picked: 1,
                of: 4,
                ..f
            }),
            PathStage::NotShowing
        );
    }

    #[test]
    fn how_sure_a_run_of_picks_is() {
        let close = |a: f64, b: f64| (a - b).abs() < 0.005;
        assert!(close(preferred(0, 0), 0.5));
        assert!(close(preferred(3, 3), 0.9375));
        assert!(close(preferred(2, 3), 0.6875));
        assert!(close(preferred(1, 3), 0.3125));
        assert!(close(preferred(4, 5), 0.89));
        assert!(close(preferred(5, 6), 0.9375));
        assert!(close(preferred(6, 8), 0.91));
        assert!(close(preferred(2, 4), 0.5));
        // More picks than there were count as all of them.
        assert!(close(preferred(9, 3), preferred(3, 3)));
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
            held: 0,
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
        let line = meter(&v);
        assert_eq!(line, "1 part taught. Check it, and it starts to count.");
        assert!(
            next(&v).is_none(),
            "checking is offered where it was taught"
        );
        let v = FirstSkillView {
            taught: 4,
            works: 2,
            held: 0,
            ..v
        };
        assert_eq!(
            meter(&v),
            "4 parts taught, 2 work. One more and you can test me."
        );
        let v = FirstSkillView {
            works: 3,
            held: 0,
            stage: PathStage::Pick,
            ..v
        };
        assert_eq!(meter(&v), "4 parts taught, 3 work. You can test me now.");
        assert_eq!(next(&v).map(|n| n.to).as_deref(), Some("agent/fits"));
        let picking = FirstSkillView {
            picked: 2,
            of: 3,
            ..v.clone()
        };
        assert_eq!(
            meter(&picking),
            "You picked me in 2 of 3. A few more and we’ll know."
        );
        let picking = FirstSkillView {
            picked: 4,
            of: 5,
            ..v.clone()
        };
        assert_eq!(
            meter(&picking),
            "You picked me in 4 of 5. One more and we’ll know."
        );
        for s in [
            PathStage::Teach,
            PathStage::Check,
            PathStage::Pick,
            PathStage::Score,
            PathStage::Scored,
        ] {
            let line = meter(&FirstSkillView {
                stage: s,
                of: 5,
                picked: 4,
                ..v.clone()
            });
            assert!(!line.contains("model") && !line.contains('!'), "{line}");
        }
    }
}
