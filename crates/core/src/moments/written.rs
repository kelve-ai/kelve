//! Where what's written falls in kelve's vocabulary of moments: each step
//! and block of a person's flow, from the flow's structure, and a line of a
//! real session as the log reads it, from the lines before it. Lines are
//! made from these, so the moments a line is given at in real work are the
//! ones its steps were written for. No IO, and nothing panics on bad input.

use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use super::Moment::{self, *};
use crate::command::{self, Intent, Scripts};
use crate::flow::{Block, Flow, Keyword, Node, Verb, norm};
use crate::line::Triggers;
use crate::text::re;

/// Where a line of a flow falls.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Placed {
    /// The line, from 1.
    pub line: u32,
    /// Its moments, most specific first: none for a line found only by the
    /// words of what's said.
    pub moments: Vec<Moment>,
}

/// The moments each step and block of a flow falls at, in the order
/// written, worked out from the flow's structure as the hook will see the
/// same moments in real work:
///
/// - A `when` or `before` block at the moment its words name, where they
///   name one of kelve's (`of_cue`), and each step under it there too; an
///   `if` or `otherwise` where the block it's in is.
/// - At the top, the steps before the first `edit` before the first
///   change, and those before the first `run` before the first command; a
///   `run` at what its words say it does (`run the tests`: `run/tests`);
///   `plan` at a plan; the last `say` about to finish.
/// - `hand`, anywhere, as work is handed off.
/// - The rest (`ask`, `say` and `think` with nothing round them that's a
///   moment, and cues in free words: "when the request is unclear"): none,
///   for the words of what's said to find.
///
/// Blank lines and comments have no place.
pub fn in_flow(flow: &Flow) -> Vec<Placed> {
    let first = |verb: Verb| {
        flow.tree
            .iter()
            .filter_map(|n| match n {
                Node::Step(s) if flow.line(s.line).and_then(|l| l.verb) == Some(verb) => {
                    Some(s.line)
                }
                _ => None,
            })
            .min()
    };
    let (first_edit, first_run) = (first(Verb::Edit), first(Verb::Run));
    let last_say = flow.tree.iter().rev().find_map(|n| match n {
        Node::Step(s) => Some((s.line, flow.line(s.line).and_then(|l| l.verb))),
        Node::Block(_) => None,
    });
    let mut out = Vec::new();
    for node in &flow.tree {
        match node {
            Node::Step(s) => {
                let verb = flow.line(s.line).and_then(|l| l.verb);
                let mut at = Vec::new();
                if first_edit.is_some_and(|e| s.line < e) {
                    at.push(BeforeFirstChange);
                }
                if first_run.is_some_and(|r| s.line < r) {
                    at.push(BeforeFirstRun);
                }
                match verb {
                    Some(Verb::Run) => {
                        at.extend(ran(flow.line(s.line).map_or("", |l| l.words.as_str())))
                    }
                    Some(Verb::Plan) => at.push(Plan),
                    Some(Verb::Say) if last_say == Some((s.line, Some(Verb::Say))) => {
                        at.push(AboutToFinish)
                    }
                    _ => {}
                }
                place(flow, s.line, verb, at, &mut out);
                for stage in &s.stages {
                    place(flow, *stage, None, vec![Plan], &mut out);
                }
            }
            Node::Block(b) => block(flow, b, &[], &mut out),
        }
    }
    out
}

/// A block and everything under it: at the moment its words name, or
/// where the block it's in is.
fn block(flow: &Flow, b: &Block, around: &[Moment], out: &mut Vec<Placed>) {
    let own = match b.keyword {
        Keyword::When | Keyword::Before | Keyword::After => of_cue(&b.condition, b.keyword),
        Keyword::If | Keyword::Otherwise => Vec::new(),
    };
    let at = if own.is_empty() { around.to_vec() } else { own };
    place(flow, b.line, None, at.clone(), out);
    for n in &b.body {
        match n {
            Node::Step(s) => {
                let verb = flow.line(s.line).and_then(|l| l.verb);
                place(flow, s.line, verb, at.clone(), out);
                for stage in &s.stages {
                    place(flow, *stage, None, at.clone(), out);
                }
            }
            Node::Block(inner) => block(flow, inner, &at, out),
        }
    }
    if let Some(o) = &b.otherwise {
        block(flow, o, around, out);
    }
}

/// A line's place, its own moments added: `hand` hands work off wherever
/// it is.
fn place(flow: &Flow, line: u32, verb: Option<Verb>, mut at: Vec<Moment>, out: &mut Vec<Placed>) {
    let Some(l) = flow.line(line) else {
        return;
    };
    if l.raw.trim().is_empty() || l.kind == crate::flow::LineKind::Note {
        return;
    }
    if verb == Some(Verb::Hand) {
        at.push(HandOff);
    }
    at.sort_by_key(|m| std::cmp::Reverse(m.specificity()));
    at.dedup();
    out.push(Placed { line, moments: at });
}

/// What a `run` step's words say it does, as `run/<intent>` moments: a
/// command written as one (`run: cargo test`) read as the hook reads one,
/// else plain words (`run the tests`). None for what's neither (`try one
/// by hand`).
fn ran(words: &str) -> Vec<Moment> {
    let mut intents: Vec<Intent> = command::intents(words, &Scripts::default())
        .into_iter()
        .filter(|i| *i != Intent::Other)
        .collect();
    if intents.is_empty() {
        let w = norm(words).to_lowercase();
        intents = RUN_WORDS
            .iter()
            .filter(|(_, r)| r.is_match(&w))
            .map(|(i, _)| *i)
            .collect();
    }
    intents.into_iter().map(Run).collect()
}

/// What a command said in plain words does.
static RUN_WORDS: LazyLock<Vec<(Intent, Regex)>> = LazyLock::new(|| {
    [
        (Intent::Tests, r"\btests?\b|\btest suite\b|\bspecs?\b"),
        (Intent::Build, r"\b(build|compile)"),
        (Intent::Lint, r"\b(lint|type.?check|clippy)"),
        (Intent::Format, r"\bformat"),
        (
            Intent::Install,
            r"\binstall|\badd(ing)? (a |the )?(dependency|package|library|crate|gem)",
        ),
        (Intent::Commit, r"\bcommit"),
        (Intent::Push, r"\bpush"),
        (Intent::History, r"\b(rebase|reset|force.?push|amend)"),
        (
            Intent::Delete,
            r"\b(delete|remove|drop|truncate|wipe|clear (out )?the)\b",
        ),
        (Intent::Migrate, r"\bmigrat"),
        (Intent::Deploy, r"\b(deploy|publish|release|ship)"),
        (Intent::Network, r"\b(curl|wget|download|fetch)\b"),
    ]
    .into_iter()
    .map(|(i, p)| (i, re(p)))
    .collect()
});

/// A test, failing.
static FAILS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\btests?\b.*\b(fail|red|break|broke)|\b(fail|red|break|broke)\w*\b.*\btests?\b|goes red|turns red|go red",
    )
});
/// Someone else's, not the agent's own.
static NOT_MINE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(didn.?t|did not|don.?t|do not|never|wasn.?t|not) (write|wrote|written|mine|yours|make|made|touch)|someone else|somebody else|another person|other people|isn.?t (mine|yours)|already there|existing test",
    )
});
/// The same thing failing again.
static SAME: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\bsame (error|failure|problem|test|thing)\b|\b(error|failure|it|that)\b.*\b(comes back|again)\b|\bfails? again\b|\bagain and again\b|\bstill fail",
    )
});

/// What a `when` block's words can name.
static WHEN: LazyLock<Vec<(Moment, Regex)>> = LazyLock::new(|| {
    [
        (ReportBack, r"\b(helpers?|subagents?|agents?)\b.*\b(reports?|comes? back|finish|is done|are done|hands? back)|\breports? back"),
        (HandOff, r"\bhand(ing)?\b.*\b(off|over|out)\b|\bdelegat|\b(give|giving|pass|passing)\b.*\b(helpers?|subagents?)\b"),
        (Run(Intent::Push), r"\bpush"),
        (Run(Intent::Commit), r"\bcommit"),
        (Run(Intent::Deploy), r"\b(deploy|publish|release)"),
        (Run(Intent::Install), r"\b(install|add(ing)? (a |the )?(dependency|package|library|crate))"),
        (Run(Intent::Migrate), r"\bmigrat"),
        (Run(Intent::Delete), r"\b(delete|deleting|drop|dropping|truncate|wipe)\b"),
        (AboutToFinish, r"\b(about to|before you|ready to) (say|report|hand)|\bsaying (it.?s |you.?re )?done\b|\b(you.?re|it.?s|you are|it is) (done|finished)\b"),
        (SessionStart, r"\b(you )?(start|begin)(s|ning|ing)?\b(?:.*\b(session|work|task)\b)?$"),
    ]
    .into_iter()
    .map(|(m, p)| (m, re(p)))
    .collect()
});

/// What a `before` block's words can name: the kind of step it comes
/// before.
static BEFORE: LazyLock<Vec<(Moment, Regex)>> = LazyLock::new(|| {
    [
        (
            AboutToFinish,
            r"\b(say|saying|done|finish|report|hand(ing)? (it )?(back|in|over))",
        ),
        (Run(Intent::Push), r"\bpush"),
        (Run(Intent::Commit), r"\bcommit"),
        (Run(Intent::Deploy), r"\b(deploy|publish|release)"),
        (
            Run(Intent::Install),
            r"\b(install|add(ing)? (a |the )?(dependency|package|library|crate))",
        ),
        (Run(Intent::Migrate), r"\bmigrat"),
        (
            Run(Intent::Delete),
            r"\b(delete|deleting|drop|dropping|truncate|wipe)\b",
        ),
        (Run(Intent::Tests), r"\btest"),
        (Run(Intent::Build), r"\b(build|compil)"),
        (BeforeFirstChange, r"\b(edit|chang|touch|writ)"),
        (BeforeFirstRun, r"\b(run|running|command)"),
        (Question, r"\bask"),
        (HandOff, r"\b(hand|delegat)"),
        (SessionStart, r"\b(start|begin|anything)"),
    ]
    .into_iter()
    .map(|(m, p)| (m, re(p)))
    .collect()
});

/// The moment a block's words name, where they name one of kelve's: "a
/// test I didn't write fails" is `test_fails/not_mine`, "before pushing"
/// `run/push`. None for words no moment fits ("the request is unclear"),
/// and for `after` blocks but one after a helper's work.
pub fn of_cue(words: &str, keyword: Keyword) -> Vec<Moment> {
    let w = norm(words).to_lowercase().replace(['’', '‘'], "'");
    if w.is_empty() {
        return Vec::new();
    }
    match keyword {
        Keyword::When => {
            if SAME.is_match(&w) {
                return vec![SameError];
            }
            if FAILS.is_match(&w) {
                return vec![TestFails {
                    not_mine: NOT_MINE.is_match(&w),
                }];
            }
            WHEN.iter()
                .find(|(_, r)| r.is_match(&w))
                .map(|(m, _)| vec![*m])
                .unwrap_or_default()
        }
        Keyword::Before => BEFORE
            .iter()
            .find(|(_, r)| r.is_match(&w))
            .map(|(m, _)| vec![*m])
            .unwrap_or_default(),
        Keyword::After if re_helper().is_match(&w) => vec![ReportBack],
        Keyword::After | Keyword::If | Keyword::Otherwise => Vec::new(),
    }
}

fn re_helper() -> &'static Regex {
    static HELPER: LazyLock<Regex> =
        LazyLock::new(|| re(r"\b(hand|handing|delegat|helpers?|subagents?)"));
    &HELPER
}

// ---------------------------------------------------------------- a session's lines

/// A line of a real session as the log reads it (`core::session`): whose
/// it is (`you`, or the verb its step reads as), its words as a flow writes
/// them, and whether it failed.
#[derive(Clone, Copy, Debug)]
pub struct Logged<'a> {
    pub kind: &'a str,
    pub text: &'a str,
    pub failed: bool,
}

/// The moments of line `n` (from 0) of a session, read from the lines
/// before it as the hook would have read the events: the person's message;
/// the first edit since it; a command, by what it does, the first of the
/// session before the first command, failing tests (someone else's when
/// no test file was edited before) and the same command failing again; a
/// helper handed work; a plan, a question; the agent's last words of a
/// turn about to finish, and its other words between steps. None for what
/// no moment fits (reading, searching).
pub fn in_session(lines: &[Logged<'_>], n: usize) -> Vec<Moment> {
    let Some(at) = lines.get(n) else {
        return Vec::new();
    };
    let before = &lines[..n];
    let turn = before
        .iter()
        .rposition(|l| l.kind == "you")
        .map_or(0, |i| i + 1);
    let this_turn = &before[turn..];
    let mut out = Vec::new();
    match at.kind {
        "you" => out.push(Message),
        "edit" if !this_turn.iter().any(|l| l.kind == "edit") => out.push(BeforeFirstChange),
        "run" => {
            let command = at.text.strip_prefix("run").unwrap_or(at.text).trim();
            let intents: Vec<Intent> = command::intents(command, &Scripts::default());
            if at.failed {
                if intents.contains(&Intent::Tests) {
                    let tests_edited = before.iter().any(|l| {
                        l.kind == "edit"
                            && l.text.split_whitespace().any(crate::persona::is_test_file)
                    });
                    out.push(TestFails {
                        not_mine: !tests_edited,
                    });
                }
                if this_turn
                    .iter()
                    .any(|l| l.kind == "run" && l.failed && l.text == at.text)
                {
                    out.push(SameError);
                }
            } else if !intents.is_empty() {
                if !before.iter().any(|l| l.kind == "run") {
                    out.push(BeforeFirstRun);
                }
                out.extend(intents.into_iter().map(Run));
            }
        }
        "hand" => out.push(HandOff),
        "plan" => out.push(Plan),
        "ask" => out.push(Question),
        "say" => {
            let last = lines[n + 1..]
                .iter()
                .take_while(|l| l.kind != "you")
                .all(|l| !matches!(l.kind, "say" | "edit" | "run" | "hand"));
            let changed = this_turn.iter().any(|l| l.kind == "edit");
            out.push(if last && changed {
                AboutToFinish
            } else {
                BetweenSteps
            });
        }
        "think" => out.push(BetweenSteps),
        _ => {}
    }
    out.sort_by_key(|m| std::cmp::Reverse(m.specificity()));
    out
}

// ---------------------------------------------------------------- triggers

/// The command a run of each intent is known by, as a pattern.
fn command_of(intent: Intent) -> Option<&'static str> {
    Some(match intent {
        Intent::Tests => r"\b(test|tests|pytest|jest|vitest|rspec|phpunit)\b",
        Intent::Build => r"\b(build|compile|tsc)\b",
        Intent::Lint => r"\b(lint|clippy|eslint|ruff|flake8|mypy|typecheck)\b",
        Intent::Format => r"\b(fmt|format|prettier|black)\b",
        Intent::Install => r"\b(add|install)\b",
        Intent::Commit => r"\bgit\s+commit\b",
        Intent::Push => r"\bgit\s+push\b",
        Intent::History => r"\bgit\s+(reset|rebase)\b|--amend\b|\bpush\s+(-f|--force)",
        Intent::Delete => r"\b(rm|rmdir|drop|truncate|delete)\b",
        Intent::Migrate => r"\bmigrat",
        Intent::Deploy => r"\b(deploy|publish|release)\b",
        Intent::Network => r"\b(curl|wget)\b",
        Intent::Other => return None,
    })
}

/// The files a failing test is about, as patterns.
const TEST_FILES: [&str; 4] = ["tests/**", "*_test.*", "*.test.*", "*.spec.*"];

/// What finds a line before a tool, written from its moments: the test
/// files and the command for a failing test; the command for a run of each
/// intent. Giving finds a line at a tool by these (`core::persona`), so a
/// line made from a flow is found there as one the model gave patterns for
/// was. Empty for moments no tool marks.
pub fn triggers(moments: &[Moment]) -> Triggers {
    let mut files: Vec<String> = Vec::new();
    let mut commands: Vec<&str> = Vec::new();
    for m in moments {
        match m {
            TestFails { .. } => {
                files.extend(TEST_FILES.iter().map(|f| (*f).to_string()));
                commands.extend(command_of(Intent::Tests));
            }
            Run(i) => commands.extend(command_of(*i)),
            _ => {}
        }
    }
    files.dedup();
    commands.sort_unstable();
    commands.dedup();
    Triggers {
        files,
        tool: None,
        command: (!commands.is_empty()).then(|| commands.join("|")),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::flow::{Names, parse};

    /// Each line of a flow with its moments by name, `-` for none.
    fn placed(text: &str) -> Vec<String> {
        let names = Names::new(&["receipt.rs", "tests/receipt.rs"], &["Sam"], None, false);
        in_flow(&parse(text, &names))
            .into_iter()
            .map(|p| {
                let m: Vec<String> = p.moments.iter().map(|m| m.name()).collect();
                format!(
                    "{} {}",
                    p.line,
                    if m.is_empty() {
                        "-".into()
                    } else {
                        m.join(",")
                    }
                )
            })
            .collect()
    }

    #[test]
    fn a_careful_first_flow_falls_at_the_moments_the_hook_sees() {
        let flow = include_str!("../../../../content/tests/lex/your-first-flow-careful.flow");
        assert_eq!(
            placed(flow),
            [
                "4 before_first_change,before_first_run",
                "5 before_first_change,before_first_run",
                "6 before_first_change,before_first_run",
                "7 before_first_run",
                "8 run/tests",
                "10 test_fails",
                "11 test_fails",
                "12 test_fails",
                "13 test_fails",
                "15 about_to_finish",
                "16 about_to_finish",
                "17 about_to_finish",
                "19 about_to_finish",
            ]
        );
    }

    #[test]
    fn blocks_fall_where_their_words_say() {
        let cue = |w: &str, k: Keyword| -> Vec<String> {
            of_cue(w, k).iter().map(|m| m.name()).collect()
        };
        let when = |w: &str| cue(w, Keyword::When);
        let before = |w: &str| cue(w, Keyword::Before);
        assert_eq!(when("a test fails"), ["test_fails"]);
        assert_eq!(when("the tests go red"), ["test_fails"]);
        assert_eq!(when("a test I didn't write fails"), ["test_fails/not_mine"]);
        assert_eq!(when("someone else's test breaks"), ["test_fails/not_mine"]);
        assert_eq!(when("the same error comes back"), ["same_error"]);
        assert_eq!(when("the test fails again"), ["same_error"]);
        assert_eq!(when("you hand work off"), ["hand_off"]);
        assert_eq!(when("a helper reports back"), ["report_back"]);
        assert_eq!(when("you're about to push"), ["run/push"]);
        assert_eq!(when("you start"), ["session_start"]);
        assert!(when("the request is unclear").is_empty());
        assert!(when("Sam doesn't answer").is_empty());
        assert!(when("").is_empty());
        assert_eq!(before("saying done"), ["about_to_finish"]);
        assert_eq!(before("pushing"), ["run/push"]);
        assert_eq!(before("running the tests"), ["run/tests"]);
        assert_eq!(before("every edit"), ["before_first_change"]);
        assert_eq!(before("starting"), ["session_start"]);
        assert!(before("reading").is_empty());
        assert!(cue("every edit", Keyword::After).is_empty());
        assert_eq!(cue("a helper is done", Keyword::After), ["report_back"]);
        assert!(cue("the tests pass", Keyword::If).is_empty());
    }

    #[test]
    fn steps_fall_by_where_they_are_and_what_they_do() {
        let flow = "read receipt.rs\nhand a helper: look at old receipts\nplan: fix it; check it\nedit receipt.rs: day first\nrun: cargo build\nrun the tests\ntry one by hand\nsay: halfway\n\nwhen the request is unclear:\n    ask Sam: which date?\n    if Sam is away:\n        say: I'll guess\n\nwhen a test I didn't write fails:\n    if it pins the old format:\n        ask Sam: may I change it?\n    otherwise:\n        stop\n\nsay: Done.";
        assert_eq!(
            placed(flow),
            [
                "1 before_first_change,before_first_run",
                "2 before_first_change,before_first_run,hand_off",
                "3 before_first_change,before_first_run,plan",
                "4 before_first_run",
                "5 run/build",
                "6 run/tests",
                "7 -",
                "8 -",
                "10 -",
                "11 -",
                "12 -",
                "13 -",
                "15 test_fails/not_mine",
                "16 test_fails/not_mine",
                "17 test_fails/not_mine",
                "18 test_fails/not_mine",
                "19 test_fails/not_mine",
                "21 about_to_finish",
            ]
        );
        // With no edit or no run, nothing is before one.
        assert_eq!(
            placed("read receipt.rs\nsay: Done."),
            ["1 -", "2 about_to_finish"]
        );
        assert!(placed("").is_empty());
        assert!(placed("# only a comment\n\n").is_empty());
    }

    #[test]
    fn a_session_line_falls_where_the_hook_would_have_seen_it() {
        let l =
            |kind: &'static str, text: &'static str, failed: bool| Logged { kind, text, failed };
        let s = [
            l("you", "Fix the export.", false),
            l("read", "read src/export.rs", false),
            l("edit", "edit src/export.rs", false),
            l("edit", "edit src/export.rs", false),
            l("run", "run cargo test", true),
            l("run", "run cargo test", true),
            l("think", "think: the test pins the old order", false),
            l("hand", "hand Explore: find the callers", false),
            l("edit", "edit tests/export.rs", false),
            l("run", "run cargo test", true),
            l("run", "run git push", false),
            l("say", "say: Done.", false),
            l("you", "Thanks.", false),
            l("say", "say: You're welcome.", false),
        ];
        let got: Vec<String> = (0..s.len())
            .map(|n| {
                in_session(&s, n)
                    .iter()
                    .map(|m| m.name())
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .collect();
        assert_eq!(
            got,
            [
                "message",
                "",
                "before_first_change",
                "",
                "test_fails/not_mine",
                "test_fails/not_mine,same_error",
                "between_steps",
                "hand_off",
                "",
                "same_error,test_fails",
                "run/push",
                "about_to_finish",
                "message",
                "between_steps",
            ]
        );
        assert!(in_session(&s, 99).is_empty());
        assert!(in_session(&[], 0).is_empty());
    }

    #[test]
    fn triggers_are_written_from_moments() {
        let t = triggers(&[TestFails { not_mine: true }]);
        assert!(t.files.contains(&"tests/**".to_string()));
        let command = Regex::new(t.command.as_deref().unwrap()).unwrap();
        assert!(command.is_match("cargo test -p core"));
        let push = triggers(&[Run(Intent::Push), Run(Intent::Tests)]);
        let command = Regex::new(push.command.as_deref().unwrap()).unwrap();
        assert!(command.is_match("git push origin main") && command.is_match("bun test"));
        assert!(push.files.is_empty());
        assert_eq!(triggers(&[Message, AboutToFinish]), Triggers::default());
        assert_eq!(triggers(&[Run(Intent::Other)]), Triggers::default());
    }
}
