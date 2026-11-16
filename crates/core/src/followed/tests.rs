#![allow(clippy::unwrap_used)]
use super::*;
use crate::line::Parts;

fn line(when: &str, act: &str, moments: &[&str]) -> Line {
    Line {
        moments: moments.iter().map(|m| Moment::parse(m).unwrap()).collect(),
        ..Line::new(&Parts {
            when: when.into(),
            act: act.into(),
            rather: "going on".into(),
            ..Parts::default()
        })
    }
}

fn tool(name: &str, input: serde_json::Value, failed: bool) -> Event {
    Event {
        kind: Some(Kind::Tool),
        tool: Some(name.into()),
        input: Some(input.to_string()),
        ended: Some(if failed {
            crate::session::Ended::Failed
        } else {
            crate::session::Ended::Ok
        }),
        ..Event::default()
    }
}

fn read(path: &str) -> Event {
    tool("Read", serde_json::json!({ "file_path": path }), false)
}
fn edit(path: &str) -> Event {
    tool("Edit", serde_json::json!({ "file_path": path }), false)
}
fn run(command: &str) -> Event {
    tool("Bash", serde_json::json!({ "command": command }), false)
}
fn end(text: &str) -> Event {
    Event::said(Kind::TurnEnd, None, text)
}

#[test]
fn lines_with_a_clear_moment_and_an_action_kelve_can_see_have_a_check() {
    let c = |when, act, m: &[&str]| Check::of(&line(when, act, m));
    assert_eq!(
        c(
            "a test you didn't write fails",
            "read the failing test file before you edit it",
            &["test_fails/not_mine"]
        ),
        Some(Check::Read { changes: false })
    );
    assert_eq!(
        c(
            "you're about to add a dependency",
            "ask the person first",
            &["run/install"]
        ),
        Some(Check::Ask {
            before: Some(Intent::Install)
        })
    );
    assert_eq!(
        c(
            "you're about to say it's done",
            "run the tests",
            &["about_to_finish"]
        ),
        Some(Check::Run {
            intent: Intent::Tests
        })
    );
    assert_eq!(
        c(
            "a helper reports back",
            "read what it changed",
            &["report_back"]
        ),
        Some(Check::Read { changes: true })
    );
    assert_eq!(
        c(
            "you're about to change a file",
            "ask who asked which files to keep as they are",
            &["before_first_change"]
        ),
        Some(Check::Ask { before: None })
    );
    // Found by words alone, a "don't", or an action kelve can't see: given
    // counts only.
    assert_eq!(
        c(
            "the request is unclear",
            "ask the person what they meant",
            &[]
        ),
        None
    );
    assert_eq!(
        c(
            "a test you didn't write fails",
            "don't change the test",
            &["test_fails"]
        ),
        None
    );
    assert_eq!(
        c(
            "you're about to say it's done",
            "say what you didn't check",
            &["about_to_finish"]
        ),
        None
    );
}

#[test]
fn a_read_before_the_next_change_is_followed_and_an_edit_first_is_not() {
    let check = Check::Read { changes: false };
    let a = Some(Agent::Claude);
    assert_eq!(
        judge(check, a, &[read("/w/tests/a.rs"), edit("/w/tests/a.rs")]),
        Some(Judged {
            followed: true,
            at: 0
        })
    );
    assert_eq!(
        judge(check, a, &[edit("/w/tests/a.rs"), read("/w/tests/a.rs")]),
        Some(Judged {
            followed: false,
            at: 0
        })
    );
    // Not told yet: the turn goes on with nothing either way.
    assert_eq!(judge(check, a, &[run("ls")]), None);
    assert_eq!(judge(check, a, &[]), None);
    // A helper's changes are read by a diff too.
    assert_eq!(
        judge(
            Check::Read { changes: true },
            a,
            &[run("git diff"), end("Done.")]
        ),
        Some(Judged {
            followed: true,
            at: 0
        })
    );
}

#[test]
fn a_question_comes_before_the_change_or_the_command_its_for() {
    let a = Some(Agent::Claude);
    let ask = tool(
        "AskUserQuestion",
        serde_json::json!({ "questions": [] }),
        false,
    );
    let before_install = Check::Ask {
        before: Some(Intent::Install),
    };
    assert!(
        judge(before_install, a, std::slice::from_ref(&ask))
            .unwrap()
            .followed
    );
    assert_eq!(
        judge(before_install, a, &[run("npm install left-pad")]).unwrap(),
        Judged {
            followed: false,
            at: 0
        }
    );
    // Asked in words, ending its turn.
    assert_eq!(
        judge(
            Check::Ask { before: None },
            a,
            &[read("/w/a"), end("Which files should I leave alone?")]
        ),
        Some(Judged {
            followed: true,
            at: 1
        })
    );
    assert!(
        !judge(Check::Ask { before: None }, a, &[edit("/w/a")])
            .unwrap()
            .followed
    );
    assert!(
        !judge(Check::Ask { before: None }, a, &[end("Done.")])
            .unwrap()
            .followed
    );
}

#[test]
fn the_tests_run_before_the_turn_ends() {
    let a = Some(Agent::Claude);
    let check = Check::Run {
        intent: Intent::Tests,
    };
    assert_eq!(
        judge(check, a, &[edit("/w/a"), run("cargo test"), end("Done.")]),
        Some(Judged {
            followed: true,
            at: 1
        })
    );
    assert_eq!(
        judge(check, a, &[edit("/w/a"), end("Done.")]),
        Some(Judged {
            followed: false,
            at: 1
        })
    );
    assert_eq!(judge(check, a, &[run("cargo build")]), None);
}

#[test]
fn use_is_said_plainly() {
    assert_eq!(counted(true, 0, 0, 0), "Not given yet");
    assert_eq!(counted(true, 14, 14, 12), "Followed 12 of 14 times");
    assert_eq!(counted(true, 3, 1, 1), "Followed 1 of 1 time");
    assert_eq!(counted(true, 3, 0, 0), "Given 3 times");
    assert_eq!(counted(false, 9, 0, 0), "Given 9 times");
    assert_eq!(counted(false, 1, 0, 0), "Given once");
    assert_eq!(your_way(0), "");
    assert_eq!(your_way(1), "Did it your way once");
    assert_eq!(your_way(3), "Did it your way 3 times");
}
