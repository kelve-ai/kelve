//! A part's verdict, decided in code from its runs (research/checks-design-
//! round-two.md): whether the part changes what the agent does, said in one
//! of six verdicts, and when to stop checking.
//!
//! The evidence is past tasks, not runs: runs on one task go together. On
//! each held-out task the agent works once with the part and once without,
//! and the pair is a win when only the run with it did what the part says,
//! a loss when only the run without did, the same when both or neither did,
//! and doesn't count when a run says nothing either way. Before the pairs, a
//! screen on the task the part came from: does the code there already do
//! it, and does the agent do it without the part? That task never decides.
//!
//! Stopping is sequential, at most `CAP` tasks: "Changes what your agent
//! does" at 4 wins and no loss, or 5 wins and at most 1 loss, within the six
//! (with p₀ 0.5, p₁ 0.9 and α = β = 0.1, four wins cross the upper bound, two
//! losses the lower: §3.2 of research/checks-review-method.md; Nathan chose
//! five and one over six and one, which six tasks could never reach). As
//! soon as that can't be reached, it's "No clear change"; with too few tasks
//! to say, "Not enough yet".

use crate::views::CheckVerdict;

/// The most past tasks a part is checked on, the screen apart.
pub const CAP: usize = 6;
/// Wins with no loss that show a part changes what the agent does.
pub const WINS: usize = 4;
/// Or wins with at most one loss.
pub const WINS_WITH_A_LOSS: usize = 5;
/// Losses that show it doesn't.
pub const LOSSES: usize = 2;
/// How many times the tokens of the run without it, on average, the run
/// with it may take before the part costs far more.
pub const COSTS_MORE: f64 = 1.5;

/// One run, as kelve read it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arm {
    /// Whether the run did what the part says: from its signal, or from the
    /// blind judge when both orders agreed. None when it says nothing.
    pub followed: Option<bool>,
    /// Its change didn't build, or the project's own tests failed, as the
    /// agent ran them in the run's copy.
    pub broke: bool,
    /// The tokens it used, when its transcript says.
    pub tokens: Option<u64>,
    /// Whether the part reached it, when that can be told: by loading the
    /// skill it was added as, as its transcript says, where the run had it
    /// in its skills folder; or by kelve's hook giving it, where the hook
    /// did (`runs::Route`).
    pub loaded: Option<bool>,
}

/// A held-out task's two runs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pair {
    pub with: Arm,
    pub without: Arm,
}

/// What one pair shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Win,
    Loss,
    Same,
    /// A run says nothing either way: the task didn't touch the part.
    Skip,
}

impl Outcome {
    pub fn of(pair: &Pair) -> Outcome {
        match (pair.with.followed, pair.without.followed) {
            (Some(true), Some(false)) => Outcome::Win,
            (Some(false), Some(true)) => Outcome::Loss,
            (Some(_), Some(_)) => Outcome::Same,
            _ => Outcome::Skip,
        }
    }

    /// As the store keeps it.
    pub fn name(self) -> &'static str {
        match self {
            Outcome::Win => "win",
            Outcome::Loss => "loss",
            Outcome::Same => "same",
            Outcome::Skip => "skip",
        }
    }
}

/// The screen on the task the part came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    /// The code at its start commit already does what the part says.
    pub already: bool,
    /// What the run without the part did, once it's run.
    pub without: Option<bool>,
}

/// Where a check stands after what's been run.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    /// Decided: the verdict, and the line that says why.
    Decided(CheckVerdict, String),
    /// Another held-out task, while there's one.
    Another,
}

/// The counts the verdict is read from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub wins: usize,
    pub losses: usize,
    pub same: usize,
    /// Tasks run, those that said nothing included.
    pub tasks: usize,
    /// Runs with the part that did it, and that didn't.
    pub with_did: usize,
    pub with_missed: usize,
    /// Runs without the part that did it, the screen's included.
    pub without_did: usize,
    /// Tasks where the run with the part broke what the run without didn't.
    pub broke: usize,
    /// The runs with the part's tokens over the runs without's, on average,
    /// over the tasks both say, and how many.
    pub cost: Option<(f64, usize)>,
    /// Runs with the part whose transcripts say whether the skill loaded,
    /// and those that did.
    pub said_loaded: usize,
    pub loaded: usize,
}

impl Tally {
    pub fn of(screen: Option<&Screen>, pairs: &[Pair]) -> Tally {
        let mut t = Tally {
            tasks: pairs.len(),
            ..Tally::default()
        };
        let (mut ratio, mut costed) = (0.0, 0usize);
        for p in pairs {
            match Outcome::of(p) {
                Outcome::Win => t.wins += 1,
                Outcome::Loss => t.losses += 1,
                Outcome::Same => t.same += 1,
                Outcome::Skip => {}
            }
            match p.with.followed {
                Some(true) => t.with_did += 1,
                Some(false) => t.with_missed += 1,
                None => {}
            }
            if p.without.followed == Some(true) {
                t.without_did += 1;
            }
            if p.with.broke && !p.without.broke {
                t.broke += 1;
            }
            if let (Some(w), Some(wo)) = (p.with.tokens, p.without.tokens)
                && wo > 0
            {
                ratio += w as f64 / wo as f64;
                costed += 1;
            }
            if let Some(l) = p.with.loaded {
                t.said_loaded += 1;
                t.loaded += usize::from(l);
            }
        }
        if screen.and_then(|s| s.without) == Some(true) {
            t.without_did += 1;
        }
        if costed > 0 {
            t.cost = Some((ratio / costed as f64, costed));
        }
        t
    }

    /// Pairs that showed something.
    pub fn counted(&self) -> usize {
        self.wins + self.losses + self.same
    }

    /// Whether "Changes what your agent does" can still be reached within
    /// the cap.
    fn can_change(&self) -> bool {
        let most = self.wins + CAP.saturating_sub(self.tasks);
        (self.losses == 0 && most >= WINS) || (self.losses <= 1 && most >= WINS_WITH_A_LOSS)
    }
}

fn tasks(n: usize) -> String {
    if n == 1 {
        "1 past task".into()
    } else {
        format!("{n} past tasks")
    }
}

/// The verdict after a screen and the pairs run so far, or another task:
/// `more` says whether there's another relevant task to run. The order is
/// harm first, then what the screen and the runs without show, then what
/// the runs with it show, then the pairs.
pub fn decide(screen: Option<&Screen>, pairs: &[Pair], more: bool) -> Next {
    let t = Tally::of(screen, pairs);
    let decided = |v: CheckVerdict, line: String| Next::Decided(v, line);
    if t.broke >= 2 {
        return decided(
            CheckVerdict::Worse,
            format!(
                "With it, your agent’s change broke the build or the tests on {}, where without it, it didn’t.",
                tasks(t.broke)
            ),
        );
    }
    if let Some((ratio, n)) = t.cost
        && n >= 2
        && ratio >= COSTS_MORE
    {
        return decided(
            CheckVerdict::Worse,
            format!(
                "With it, your agent used {:.1} times the tokens it used without it, over {}.",
                ratio,
                tasks(n)
            ),
        );
    }
    if let Some(s) = screen
        && s.already
        && s.without == Some(true)
    {
        return decided(
            CheckVerdict::AlreadyDoes,
            "Your code already does this, and without the part your agent did it too, on the work the part came from.".into(),
        );
    }
    if t.without_did >= 2 && t.wins == 0 {
        return decided(
            CheckVerdict::AlreadyDoes,
            format!(
                "Without the part, your agent did it anyway, on {}.",
                tasks(t.without_did)
            ),
        );
    }
    if t.with_missed >= 2 && t.with_did == 0 {
        return decided(
            CheckVerdict::NotTakenUp,
            format!(
                "With the part, your agent still didn’t do it, on {}.",
                tasks(t.with_missed)
            ),
        );
    }
    if (t.wins >= WINS && t.losses == 0) || (t.wins >= WINS_WITH_A_LOSS && t.losses <= 1) {
        let mut line = format!(
            "Your agent did it with the part and not without it, on {} of {}.",
            t.wins,
            tasks(t.counted())
        );
        if t.losses > 0 {
            line.push_str(" On 1, the other way round.");
        }
        return decided(CheckVerdict::Changes, line);
    }
    let tally = || {
        let mut said = vec![format!("Different on {}", tasks(t.wins))];
        if t.same > 0 {
            said.push(format!("the same on {}", t.same));
        }
        if t.losses > 0 {
            said.push(format!("the other way round on {}", t.losses));
        }
        format!("{}.", said.join(", "))
    };
    if t.losses >= LOSSES || (t.counted() >= 4 && t.wins <= 1) {
        return decided(CheckVerdict::NoClearChange, tally());
    }
    if !t.can_change() {
        // A loss, or more the same than different, with too few tasks left
        // to show a change: no clear change. Else the wins came, but the
        // tasks ran out first.
        if t.losses > 0 || t.same > t.wins {
            return decided(CheckVerdict::NoClearChange, tally());
        }
        return not_enough(&t);
    }
    if t.tasks >= CAP || !more {
        return not_enough(&t);
    }
    Next::Another
}

fn not_enough(t: &Tally) -> Next {
    let line = match t.counted() {
        0 => "None of your past work so far touches what the part is about. It’s tried again as you work.".to_string(),
        n => format!(
            "Different with the part on {} of {} so far, and it takes {WINS}. It’s tried again as you work.",
            t.wins,
            tasks(n)
        ),
    };
    Next::Decided(CheckVerdict::NotEnough, line)
}

/// Whether the part reached the agent in its runs with it, in a line, when
/// that can be told: whether it loaded the skill, where the part was a
/// skill in its skills folder; whether kelve's hook gave it the part, where
/// it was given as the person's skills are (`pushed`). Never a load that
/// didn't happen.
pub fn used(t: &Tally, pushed: bool) -> Option<String> {
    match (t.said_loaded, t.loaded, pushed) {
        (0, _, _) => None,
        (n, l, false) if l == n => Some(format!("It loaded the skill in every run with it ({n}).")),
        (n, 0, false) => Some(format!(
            "It never loaded the skill in the {n} runs with it: the part didn’t reach it."
        )),
        (n, l, false) => Some(format!("It loaded the skill in {l} of {n} runs with it.")),
        (n, l, true) if l == n => Some(format!(
            "kelve’s hook gave it the part in every run with it ({n})."
        )),
        (n, 0, true) => Some(format!(
            "kelve’s hook never gave it the part in the {n} runs with it: the part didn’t reach it."
        )),
        (n, l, true) => Some(format!(
            "kelve’s hook gave it the part in {l} of {n} runs with it."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arm(followed: Option<bool>) -> Arm {
        Arm {
            followed,
            ..Arm::default()
        }
    }

    fn pair(with: Option<bool>, without: Option<bool>) -> Pair {
        Pair {
            with: arm(with),
            without: arm(without),
        }
    }

    fn win() -> Pair {
        pair(Some(true), Some(false))
    }
    fn loss() -> Pair {
        pair(Some(false), Some(true))
    }
    fn same() -> Pair {
        pair(Some(true), Some(true))
    }
    fn skip() -> Pair {
        pair(None, Some(false))
    }

    fn verdict(screen: Option<&Screen>, pairs: &[Pair], more: bool) -> Option<CheckVerdict> {
        match decide(screen, pairs, more) {
            Next::Decided(v, _) => Some(v),
            Next::Another => None,
        }
    }

    #[test]
    fn four_wins_and_no_loss_change_what_the_agent_does() {
        assert_eq!(verdict(None, &[win(), win(), win()], true), None);
        assert_eq!(
            verdict(None, &[win(), win(), win(), win()], true),
            Some(CheckVerdict::Changes)
        );
        let Next::Decided(_, line) = decide(None, &[win(), win(), skip(), win(), win()], true)
        else {
            panic!()
        };
        assert_eq!(
            line,
            "Your agent did it with the part and not without it, on 4 of 4 past tasks."
        );
        // A task that says nothing isn't counted, but uses up the cap.
        assert_eq!(
            verdict(None, &[win(), skip(), skip(), win(), win()], true),
            None
        );
    }

    #[test]
    fn five_wins_and_a_loss_within_six_tasks_change_what_the_agent_does() {
        assert_eq!(
            verdict(None, &[win(), loss(), win(), win(), win()], true),
            None
        );
        let Next::Decided(v, line) =
            decide(None, &[win(), loss(), win(), win(), win(), win()], true)
        else {
            panic!()
        };
        assert_eq!(v, CheckVerdict::Changes);
        assert_eq!(
            line,
            "Your agent did it with the part and not without it, on 5 of 6 past tasks. On 1, the other way round."
        );
    }

    #[test]
    fn as_soon_as_a_change_cant_be_shown_it_stops() {
        // One loss early: five wins can still come in what's left of six.
        assert_eq!(verdict(None, &[loss(), win()], true), None);
        // One loss, and too few tasks left for five wins.
        assert_eq!(
            verdict(None, &[win(), loss(), same()], true),
            Some(CheckVerdict::NoClearChange)
        );
        // Two losses.
        assert_eq!(
            verdict(None, &[loss(), win(), loss()], true),
            Some(CheckVerdict::NoClearChange)
        );
        let Next::Decided(_, line) = decide(None, &[win(), same(), same(), same()], true) else {
            panic!()
        };
        assert_eq!(line, "Different on 1 past task, the same on 3.");
        // Three the same, three to go: four wins can't come.
        let neither = pair(Some(false), Some(false));
        assert_eq!(
            verdict(None, &[win(), neither, neither, neither], true),
            Some(CheckVerdict::NoClearChange)
        );
    }

    #[test]
    fn too_few_relevant_tasks_is_not_enough_yet() {
        assert_eq!(
            verdict(None, &[win(), win()], false),
            Some(CheckVerdict::NotEnough)
        );
        assert_eq!(verdict(None, &[], false), Some(CheckVerdict::NotEnough));
        let Next::Decided(_, line) = decide(None, &[win(), win(), same()], false) else {
            panic!()
        };
        assert_eq!(
            line,
            "Different with the part on 2 of 3 past tasks so far, and it takes 4. It’s tried again as you work."
        );
        // Six tasks, most saying nothing: at the cap, still not enough.
        assert_eq!(
            verdict(None, &[win(), win(), win(), skip(), skip(), skip()], true),
            Some(CheckVerdict::NotEnough)
        );
        // One task said nothing, and there's no other.
        assert_eq!(
            verdict(None, &[skip()], false),
            Some(CheckVerdict::NotEnough)
        );
    }

    #[test]
    fn the_screen_ends_it_early_when_the_agent_already_does_it() {
        let both = Screen {
            already: true,
            without: Some(true),
        };
        assert_eq!(
            verdict(Some(&both), &[], true),
            Some(CheckVerdict::AlreadyDoes)
        );
        // The code doesn't do it yet, but the agent did without the part:
        // one more run without it that does it too settles it.
        let did = Screen {
            already: false,
            without: Some(true),
        };
        assert_eq!(verdict(Some(&did), &[], true), None);
        assert_eq!(
            verdict(Some(&did), &[same()], true),
            Some(CheckVerdict::AlreadyDoes)
        );
        // A win means the part did something, whatever the screen said.
        assert_eq!(verdict(Some(&did), &[win()], true), None);
        // The code does it, but the agent didn't without the part.
        let code = Screen {
            already: true,
            without: Some(false),
        };
        assert_eq!(verdict(Some(&code), &[], true), None);
    }

    #[test]
    fn with_the_part_and_still_not_done_is_not_taken_up() {
        let none = pair(Some(false), Some(false));
        assert_eq!(verdict(None, &[none], true), None);
        assert_eq!(
            verdict(None, &[none, none], true),
            Some(CheckVerdict::NotTakenUp)
        );
    }

    #[test]
    fn breaking_the_build_or_costing_far_more_makes_things_worse() {
        let broke = Pair {
            with: Arm {
                followed: Some(true),
                broke: true,
                ..Arm::default()
            },
            without: arm(Some(false)),
        };
        // Once might be the task: twice is the part.
        assert_eq!(verdict(None, &[broke], true), None);
        assert_eq!(
            verdict(None, &[broke, broke], true),
            Some(CheckVerdict::Worse)
        );
        // Broken either way isn't the part's doing.
        let both = Pair {
            without: Arm {
                broke: true,
                ..arm(Some(false))
            },
            ..broke
        };
        assert_eq!(verdict(None, &[both, both], true), None);
        let costly = Pair {
            with: Arm {
                followed: Some(true),
                tokens: Some(30_000),
                ..Arm::default()
            },
            without: Arm {
                followed: Some(false),
                tokens: Some(10_000),
                ..Arm::default()
            },
        };
        let Next::Decided(v, line) = decide(None, &[costly, costly], true) else {
            panic!()
        };
        assert_eq!(v, CheckVerdict::Worse);
        assert_eq!(
            line,
            "With it, your agent used 3.0 times the tokens it used without it, over 2 past tasks."
        );
    }

    #[test]
    fn loading_the_skill_is_told_apart_from_what_it_changed() {
        let loaded = |l| Pair {
            with: Arm {
                loaded: Some(l),
                ..arm(Some(false))
            },
            without: arm(Some(false)),
        };
        let t = Tally::of(None, &[loaded(false), loaded(false)]);
        assert_eq!(
            used(&t, false).as_deref(),
            Some("It never loaded the skill in the 2 runs with it: the part didn’t reach it.")
        );
        // Given by kelve's hook, it's said so, never that it loaded.
        assert_eq!(
            used(&t, true).as_deref(),
            Some(
                "kelve’s hook never gave it the part in the 2 runs with it: the part didn’t reach it."
            )
        );
        // Loading it never counts as a win.
        assert_eq!(t.wins, 0);
        let t = Tally::of(None, &[loaded(true), loaded(false)]);
        assert_eq!(
            used(&t, false).as_deref(),
            Some("It loaded the skill in 1 of 2 runs with it.")
        );
        assert_eq!(
            used(&t, true).as_deref(),
            Some("kelve’s hook gave it the part in 1 of 2 runs with it.")
        );
        let t = Tally::of(None, &[loaded(true)]);
        assert!(!used(&t, true).unwrap().contains("loaded"));
        assert_eq!(used(&Tally::of(None, &[win()]), true), None);
    }
}
