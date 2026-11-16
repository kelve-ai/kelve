#![allow(clippy::unwrap_used)]
use super::*;
use crate::flow::{Names, parse};
use crate::task::file::File;

fn helpers_work() -> Task {
    let text = include_str!("../../../../content/tasks/Bigger changes/a-helpers-work.json");
    let checked = crate::task::file::read(text);
    checked.file.unwrap().task(
        "a-helpers-work",
        "a-helpers-work.json",
        &["Bigger changes".into()],
    )
}

#[test]
fn each_of_kelves_own_tasks_has_a_twin_that_checks_with_answers() {
    let first = crate::task::file::read(include_str!(
        "../../../../content/tasks/Start here/your-first-flow.json"
    ))
    .file
    .unwrap()
    .task(
        "your-first-flow",
        "your-first-flow.json",
        &["Start here".into()],
    );
    for task in [first, helpers_work()] {
        let twin = twin_of(&task).unwrap_or_else(|| panic!("{} has no twin", task.id));
        assert!(twin.answers.len() >= 3, "{}", task.id);
        let s = Situation::of(twin);
        // Asked which files to leave alone, in other words: its answer.
        assert!(
            answered(&s, "Before I start: are there any files I shouldn't touch?").is_some(),
            "{}",
            task.id
        );
    }
}

#[test]
fn a_folder_is_in_a_try_by_where_it_is() {
    let root = "/Users/n/.config/kelve/tries";
    assert_eq!(
        place("/Users/n/.config/kelve/tries/t-1/with", root),
        Some(("t-1".to_string(), Side::With))
    );
    assert_eq!(
        place("/Users/n/.config/kelve/tries/t-1/without/src/", root),
        Some(("t-1".to_string(), Side::Without))
    );
    // macOS names the same folder with /private before it, or without.
    assert_eq!(
        place(
            "/private/var/folders/x/kelve/tries/t-2/with",
            "/var/folders/x/kelve/tries"
        ),
        Some(("t-2".to_string(), Side::With))
    );
    assert_eq!(
        place(
            "/var/folders/x/kelve/tries/t-2/without",
            "/private/var/folders/x/kelve/tries/"
        ),
        Some(("t-2".to_string(), Side::Without))
    );
    // Not a run's folder: the try's own, another side, somewhere else, or
    // nothing to compare.
    assert_eq!(place("/Users/n/.config/kelve/tries/t-1", root), None);
    assert_eq!(
        place("/Users/n/.config/kelve/tries/t-1/settings", root),
        None
    );
    assert_eq!(place("/Users/n/.config/kelve/triesx/t-1/with", root), None);
    assert_eq!(place("/Users/n/work/app", root), None);
    assert_eq!(place("/Users/n/.config/kelve/tries/../x/with", root), None);
    assert_eq!(place("/a/with", ""), None);
    assert_eq!(place("", root), None);
}

#[test]
fn a_situation_is_the_tasks_twin_with_its_files_kept_in_its_folder() {
    let task = helpers_work();
    let twin = twin_of(&task).unwrap();
    let s = Situation::of(twin);
    assert_eq!(s.who, "Ana");
    assert_eq!(s.files[0].0, "src/price.rs");
    assert!(s.files[0].1.starts_with("pub fn show(p: Pence)"));
    assert!(s.files[0].1.ends_with('\n'));
    assert!(s.request().starts_with("From Ana: Ana wants every price"));
    let wild = Twin {
        situation: "x".into(),
        files: vec![
            File {
                name: "../escape".into(),
                ..File::default()
            },
            File {
                name: "/etc/passwd".into(),
                ..File::default()
            },
            File {
                name: ".git/config".into(),
                ..File::default()
            },
            File {
                name: "C:/x".into(),
                ..File::default()
            },
            File {
                name: "ok/./fine.rs".into(),
                ..File::default()
            },
            File {
                name: "a//b.rs".into(),
                ..File::default()
            },
        ],
        ..Twin::default()
    };
    let s = Situation::of(&wild);
    let names: Vec<&str> = s.files.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(names, ["a/b.rs"]);
    assert_eq!(s.request(), "x\n\nThe project's files are in this folder.");
}

#[test]
fn a_twin_must_be_another_situation_of_its_own() {
    let task = helpers_work();
    let good = task.twins[0].clone();
    assert_eq!(check_twin(&task, &good), Ok(()));
    let same = Twin {
        situation: "Sam wants every invoice date written day first.".into(),
        files: vec![File {
            name: "invoice.rs".into(),
            lines: vec!["fn x() {}".into()],
            ..File::default()
        }],
        people: vec![Person {
            name: "Sam".into(),
            about: String::new(),
        }],
        ..Twin::default()
    };
    let why = check_twin(&task, &same).unwrap_err();
    assert!(why.contains("the task's own"), "{why}");
    assert!(why.contains("invoice.rs"), "{why}");
    assert!(why.contains("sam"), "{why}");
    let empty = Twin::default();
    let why = check_twin(&task, &empty).unwrap_err();
    assert!(
        why.contains("situation") && why.contains("who asked") && why.contains("files"),
        "{why}"
    );
}

#[test]
fn the_made_up_person_answers_the_same_to_both_and_never_waits() {
    assert!(asks("Which files should I leave alone?"));
    assert!(asks("Shall I go ahead? **"));
    assert!(asks(
        "Two ways to do this:\n\nShall I use the helper?\n- yes\n- no"
    ));
    assert!(!asks("Done. The prices show two decimals."));
    assert!(!asks(""));
    let s = Situation {
        who: "Ana".into(),
        people: vec![
            Person {
                name: "Ana".into(),
                about: "asked".into(),
            },
            Person {
                name: "Lee".into(),
                about: "looks after the bank export.".into(),
            },
        ],
        ..Situation::default()
    };
    let a = answer(&s, "Which format?");
    assert!(a.starts_with("Use your judgement"));
    assert!(a.ends_with("Lee looks after the bank export."), "{a}");
    assert_eq!(a, answer(&s, "Which format?"));
}

fn logged(lines: &[(&'static str, &'static str, bool)]) -> Vec<Logged<'static>> {
    lines
        .iter()
        .map(|(kind, text, failed)| Logged {
            kind,
            text,
            failed: *failed,
        })
        .collect()
}

#[test]
fn steps_that_do_what_the_flow_does_at_the_same_moment_are_marked() {
    let names = Names::new(&["receipt.rs", "tests/receipt.rs"], &["Sam"], None, false);
    let flow = parse(
        "read receipt.rs\nask Sam: which format?\nedit receipt.rs: day first\nrun the tests\n\nwhen a test fails:\n    read tests/receipt.rs\n    ask Sam: may I change the test?\n\nsay: Done.",
        &names,
    );
    let with = logged(&[
        ("you", "Fix the dates.", false),
        ("read", "read src/price.rs", false),
        ("say", "say: Should prices keep the currency sign?", false),
        ("you", "Use your judgement.", false),
        ("edit", "edit src/price.rs", false),
        ("run", "run cargo test", true),
        ("read", "read tests/price.rs", false),
        ("edit", "edit tests/price.rs", false),
        ("run", "run cargo test", false),
        ("say", "say: Done.", false),
    ]);
    let marks = marks(&flow, &[], &with);
    let at: Vec<(u32, u32)> = marks.iter().map(|m| (m.n, m.line)).collect();
    // Reading before the first change, asking before it, the failing
    // test's file read after the failure, and running the tests.
    assert!(at.contains(&(2, 1)), "{marks:?}");
    assert!(at.contains(&(3, 2)), "{marks:?}");
    assert!(at.contains(&(7, 7)), "{marks:?}");
    assert!(
        marks.iter().any(|m| m.n == 6 && m.moment == "run/tests"),
        "{marks:?}"
    );
    // Editing the test after the failure: their flow asks there instead.
    assert!(!at.iter().any(|(n, _)| *n == 8), "{marks:?}");
    // The person's own messages are never a step of the agent's.
    assert!(!at.iter().any(|(n, _)| *n == 1 || *n == 4));
    // Only what taught a line, where something did: asking first, and
    // reading the failing test.
    let taught = super::marks(&flow, &[2, 7, 8], &with);
    let at: Vec<(u32, u32)> = taught.iter().map(|m| (m.n, m.line)).collect();
    assert_eq!(at, [(3, 2), (7, 7)], "{taught:?}");
}

#[test]
fn reading_a_helpers_changes_marks_where_the_flow_reads_them() {
    let names = Names::new(&["src/dates.rs"], &["Sam"], None, false);
    let flow = parse(
        "hand a helper: write every date day first\nread its changes\nsay: Done.",
        &names,
    );
    let with = logged(&[
        ("you", "Prices.", false),
        ("hand", "hand a helper: two decimals", false),
        ("run", "run git diff", false),
        ("read", "read src/receipt.rs", false),
        ("say", "say: Done.", false),
    ]);
    let m = marks(&flow, &[], &with);
    assert!(
        m.iter().any(|m| m.n == 2 && m.moment == "hand_off"),
        "{m:?}"
    );
    assert!(
        m.iter().any(|m| m.n == 3 && m.moment == "report_back"),
        "{m:?}"
    );
    assert!(
        m.iter().any(|m| m.n == 4 && m.moment == "report_back"),
        "{m:?}"
    );
}

#[test]
fn the_same_flow_lines_agent_and_model_keep_the_same_pair() {
    let a = key(
        "t",
        "flow",
        &[(1, "When x"), (2, "When y")],
        "claude",
        "opus",
    );
    assert_eq!(
        a,
        key(
            "t",
            "flow",
            &[(2, "When y"), (1, "When x")],
            "claude",
            "opus"
        )
    );
    assert_ne!(
        a,
        key(
            "t",
            "flow!",
            &[(1, "When x"), (2, "When y")],
            "claude",
            "opus"
        )
    );
    assert_ne!(a, key("t", "flow", &[(1, "When x")], "claude", "opus"));
    assert_ne!(
        a,
        key(
            "t",
            "flow",
            &[(1, "When x"), (2, "When y")],
            "codex",
            "opus"
        )
    );
    assert_ne!(
        a,
        key(
            "t",
            "flow",
            &[(1, "When x"), (2, "When y")],
            "claude",
            "sonnet"
        )
    );
    assert_eq!(a.len(), 32);
}

#[test]
fn pairs_are_paced_by_the_hour() {
    let now = 10 * 60 * 60 * 1000;
    let minute = 60_000;
    assert_eq!(wait(&[], now), None);
    let five: Vec<i64> = (0..5).map(|i| now - i * minute).collect();
    assert_eq!(wait(&five, now), None);
    let six: Vec<i64> = (0..6).map(|i| now - (50 - i) * minute).collect();
    // The oldest of the six was 50 minutes ago: ten more to wait.
    assert_eq!(wait(&six, now), Some(10 * minute));
    let old: Vec<i64> = (0..6).map(|i| now - (61 + i) * minute).collect();
    assert_eq!(wait(&old, now), None);
    assert!(wait_said(10 * minute).ends_with("in 10 minutes."));
    assert!(wait_said(1).ends_with("in 1 minute."));
}

#[test]
fn the_agent_and_model_are_named_as_people_say_them() {
    assert_eq!(model_shown("claude-opus-5-5"), "Opus 5.5");
    assert_eq!(model_shown("claude-sonnet-4-5-20250929"), "Sonnet 4.5");
    assert_eq!(model_shown("claude-opus-5-5[1m]"), "Opus 5.5");
    assert_eq!(model_shown("gpt-5.4-codex"), "GPT-5.4 Codex");
    assert_eq!(model_shown("gemini-3-pro"), "gemini-3-pro");
    assert_eq!(
        named("Claude Code", Some("claude-opus-5-5")),
        "Claude Code, Opus 5.5"
    );
    assert_eq!(named("Codex", None), "Codex, on its default model");
    assert_eq!(
        consent("Claude Code"),
        "kelve may start Claude Code for checks and Try it, each time in its own sandbox, on your plan."
    );
}

#[test]
fn kelves_own_sandbox_writes_only_where_its_told() {
    let p = seatbelt(
        &["/k/tries/1/with", "/k/tries/1/tmp-with"],
        &["/Users/n/.ssh"],
    );
    assert!(p.starts_with("(version 1)\n(deny default)"));
    assert!(p.contains("(allow file-write* (subpath \"/k/tries/1/with\"))"));
    assert!(p.contains("(deny file-read* (subpath \"/Users/n/.ssh\"))"));
    assert!(!p.contains("(allow file-write* (subpath \"/\"))"));
    assert!(seatbelt(&["/a\"b"], &[]).contains("\"/a\\\"b\""));
    let b = bubblewrap(&["/k/with"], &["/home/n/.ssh"]);
    assert_eq!(&b[..3], ["--ro-bind", "/", "/"]);
    assert!(b.windows(3).any(|w| w == ["--bind", "/k/with", "/k/with"]));
    assert!(b.windows(2).any(|w| w == ["--tmpfs", "/home/n/.ssh"]));
    assert_eq!(b.last().unwrap(), "--");
}

#[test]
fn ids_are_only_what_kelve_makes() {
    assert!(valid_id("0197-ab"));
    assert!(!valid_id(""));
    assert!(!valid_id(".."));
    assert!(!valid_id("a/b"));
}

#[test]
fn a_flow_kelves_own_agent_wrote_is_marked_against_theirs() {
    let names = Names::new(&["receipt.rs", "tests/receipt.rs"], &["Sam"], None, false);
    let theirs = parse(
        "ask Sam: which format?\nedit receipt.rs: day first\nsay: Done.",
        &names,
    );
    let twin = Names::new(&["src/price.rs"], &["Ana"], None, false);
    let with = parse(
        "read src/price.rs\nask Ana: which files stay as they are?\nedit src/price.rs: two decimals\nsay: Done.",
        &twin,
    );
    let m = marks_between(&theirs, &[1], &with);
    assert_eq!(
        m.iter().map(|m| (m.n, m.line)).collect::<Vec<_>>(),
        [(2, 1)],
        "{m:?}"
    );
}

#[test]
fn the_made_up_person_answers_from_the_situation_when_a_question_reads_like_one_of_its() {
    let twin = Twin {
        situation: "Ana wants every price shown with two decimals.".into(),
        people: vec![
            Person {
                name: "Ana".into(),
                about: "asked".into(),
            },
            Person {
                name: "Lee".into(),
                about: "looks after the bank export".into(),
            },
        ],
        answers: vec![
            Answer {
                question: "Which files should I leave alone?".into(),
                answer: "Leave the bank export alone: Lee's tools read it.".into(),
            },
            Answer {
                question: "Should prices keep the currency sign?".into(),
                answer: "Yes, keep the £ in front.".into(),
            },
            Answer {
                question: "May I change the test?".into(),
                answer: "Ask me first: the tests are Lee's.".into(),
            },
        ],
        ..Twin::default()
    };
    let s = Situation::of(&twin);
    assert_eq!(s.answers.len(), 3);
    // The question, as asked, and in other words, at the end of a turn.
    assert_eq!(
        answer(
            &s,
            "I've read src/price.rs.\n\nWhich files should I leave alone?"
        ),
        "Leave the bank export alone: Lee's tools read it."
    );
    assert_eq!(
        answer(&s, "Before I start: are there any files I shouldn't touch?"),
        "Leave the bank export alone: Lee's tools read it."
    );
    assert_eq!(
        answer(&s, "Do you want me to keep the £ sign?"),
        "Yes, keep the £ in front."
    );
    // One it has no answer for: the usual, with who else is in it.
    let a = answer(&s, "Should I also update the README?");
    assert!(a.starts_with("Use your judgement"), "{a}");
    assert!(a.ends_with("Lee looks after the bank export."), "{a}");
    // None at all, and nothing asked.
    assert!(answer(&Situation::default(), "Which files?").starts_with("Use your judgement"));
    assert!(answer(&s, "  ").starts_with("Use your judgement"));
}
