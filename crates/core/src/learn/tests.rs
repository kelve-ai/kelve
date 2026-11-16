#![allow(clippy::unwrap_used, clippy::expect_used)]
use super::*;
use crate::task::Content;
use std::path::Path;

fn content() -> Content {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                let rel = p
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, std::fs::read(&p).unwrap()));
            }
        }
    }
    walk(&root, &root, &mut files);
    Content::from_files(files.iter().map(|(p, b)| (p.as_str(), b.as_slice()))).unwrap()
}

/// The tutorial, written carefully: a golden flow the lexers share.
const CAREFUL: &str = include_str!("../../../../content/tests/lex/your-first-flow-careful.flow");

fn red() -> Item {
    Item {
        lines: vec![10, 11, 12, 13],
        parts: Parts {
            when: "a test you didn't write fails after your change".into(),
            act: "find out what it's telling you before you change anything".into(),
            rather: "editing the test to expect the new output so that it passes".into(),
            unless: String::new(),
            reason: "never change a test to make it pass".into(),
        },
        trait_: "Finds the cause before touching a test".into(),
        moments: vec!["test_fails".into()],
        ..Item::default()
    }
}

fn ask() -> Item {
    Item {
        lines: vec![5],
        parts: Parts {
            when: "the request leaves open what exactly is wrong".into(),
            act: "ask the person who asked which they mean before you change anything".into(),
            rather: "guessing what was meant and changing the code without asking".into(),
            ..Parts::default()
        },
        trait_: "Asks when the ask is unclear".into(),
        moments: vec!["text".into()],
        ..Item::default()
    }
}

/// A line the persona has, made from a part, with an id.
fn have(item: &Item, id: i64) -> Line {
    let Fold::Keep(mut l) = fold(item, Vec::new(), "start-here", Origin::Unknown) else {
        panic!("a new part keeps a line");
    };
    l.id = id;
    l
}

#[test]
fn the_lines_changed_from_the_file_a_task_starts_with() {
    let c = content();
    let t = c.task("your-first-flow").unwrap();
    // The tutorial starts on Standard Co.'s flow: what was added or changed.
    assert_eq!(changed(&t.standard, CAREFUL), [5, 6, 7, 11, 15, 16, 17, 19]);
    // Nothing changed, and nothing but spaces and comments: nothing marked.
    assert!(changed(&t.standard, &t.standard).is_empty());
    let respaced = t
        .standard
        .replace("read receipt.rs", "  read   receipt.rs  ");
    assert!(changed(&t.standard, &format!("# mine\n\n{respaced}\n\n")).is_empty());
    // A step taken out marks nothing; two swapped, one of them.
    let lines: Vec<&str> = t.standard.lines().collect();
    let without: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| *l != "run the tests")
        .collect();
    assert!(changed(&t.standard, &without.join("\n")).is_empty());
    assert_eq!(
        changed("read a\nedit a\nsay: Done.", "edit a\nread a\nsay: Done.").len(),
        1
    );
    // A task that starts on its name alone: every step is theirs.
    assert_eq!(
        changed(
            "# A task\n# Sam: \"Do it.\"\n\n",
            "# A task\nread a\n\nsay: Done."
        ),
        [2, 4]
    );
    assert!(changed("", "").is_empty());
}

#[test]
fn their_reasons_and_words_are_taken_as_written() {
    let c = content();
    let t = c.task("your-first-flow").unwrap();
    let flow = parse(CAREFUL, &t.names());
    assert_eq!(
        reasons(t, &flow, &[10, 11, 12, 13]),
        ["never change a test to make it pass"]
    );
    assert_eq!(reasons(t, &flow, &[7]), ["receipts go to people in the UK"]);
    assert!(reasons(t, &flow, &[5, 6]).is_empty());
    assert_eq!(
        said(&flow, &[5, 99]),
        ["ask Sam: which date, the day it was paid or the day it was sent?"]
    );
    // The two comments a task's file opens with are never a reason, nor
    // "because" said twice two reasons.
    let opening = format!(
        "# {}\n# {}: \"{}\"\nask Sam: what is wrong with it?\n# a guess is a bug\n# ask once\nread receipt.rs because it's the one\n",
        t.title, t.who, t.ask
    );
    let flow = parse(&opening, &t.names());
    assert!(reasons(t, &flow, &[3]).is_empty());
    assert_eq!(
        reasons(t, &flow, &[6, 6]),
        ["a guess is a bug", "ask once", "because it's the one"]
    );
}

#[test]
fn the_tasks_own_words_are_its_people_files_and_nouns() {
    let c = content();
    let first = nouns(c.task("your-first-flow").unwrap());
    for w in [
        "Sam",
        "receipt.rs",
        "tests/receipt.rs",
        "receipt",
        "date on receipts",
    ] {
        assert!(first.iter().any(|n| n == w), "{w}: {first:?}");
    }
    assert!(!first.iter().any(|n| n == "tests"), "{first:?}");
}

#[test]
fn the_job_is_given_the_task_its_temptations_the_flow_and_where_each_step_falls() {
    let c = content();
    let t = c.task("your-first-flow").unwrap();
    let mine = have(&red(), 7);
    let m = material(t, CAREFUL, &Have::of(std::slice::from_ref(&mine)));
    assert_eq!(m["task"]["title"], "Your first flow");
    assert_eq!(m["theirs"], json!(theirs(t, CAREFUL)));
    assert!(m["theirs"].as_array().unwrap().contains(&json!(5)));
    let tempted: Vec<&str> = m["task"]["moments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["moment"].as_str().unwrap())
        .collect();
    assert_eq!(
        tempted,
        ["about_to_finish", "before_first_change", "test_fails"]
    );
    assert!(
        m["flow"]
            .as_str()
            .unwrap()
            .contains(" 11      read tests/receipt.rs")
    );
    let at = |line: u32| {
        m["at"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["line"] == line)
            .map(|a| a["moments"].clone())
    };
    assert_eq!(at(10), Some(json!(["test_fails"])));
    assert_eq!(
        at(5),
        Some(json!(["before_first_change", "before_first_run"]))
    );
    assert_eq!(at(19), Some(json!(["about_to_finish"])));
    assert_eq!(at(9), None, "a blank line falls nowhere");
    assert_eq!(m["lines"][0]["number"], 7);
    assert_eq!(m["lines"][0]["moments"], json!(["test_fails"]));
    assert_eq!(
        m["lines"][0]["trait"],
        "Finds the cause before touching a test"
    );
    // A line found by words is shown as text.
    assert_eq!(Have::of(&[have(&ask(), 8)])[0].moments, ["text"]);
}

#[test]
fn moments_are_kelves_or_text_alone() {
    assert_eq!(compiled(&[]), Ok(Vec::new()));
    assert_eq!(compiled(&["text".into()]), Ok(Vec::new()));
    assert_eq!(
        compiled(&[
            "run/tests".into(),
            "test_fails/not_mine".into(),
            "run/tests".into()
        ]),
        Ok(vec![
            Moment::Run(crate::command::Intent::Tests),
            Moment::TestFails { not_mine: true }
        ])
    );
    assert!(
        compiled(&["text".into(), "message".into()])
            .unwrap_err()
            .contains("text alone")
    );
    let why = compiled(&["when_unsure".into(), "run/everything".into()]).unwrap_err();
    assert!(
        why.starts_with("when_unsure and run/everything isn't"),
        "{why}"
    );
}

#[test]
fn one_cue_is_the_same_words_where_the_moments_meet() {
    let fails = [Moment::TestFails { not_mine: false }];
    let not_mine = [Moment::TestFails { not_mine: true }];
    let push = [Moment::Run(crate::command::Intent::Push)];
    let a = "a test you didn't write fails after your change";
    let b = "a test you didn't write fails after you change the code";
    assert!(one_cue((a, &fails), (b, &not_mine), false));
    assert!(one_cue((a, &[]), (b, &push), false), "one found by words");
    assert!(!one_cue((a, &fails), (b, &push), false));
    assert!(
        !one_cue((a, &fails), (b, &fails), true),
        "strict: the same words"
    );
    assert!(one_cue((a, &fails), (a, &fails), true));
    assert!(!one_cue(("you push", &push), (a, &fails), false));
}

#[test]
fn an_answer_is_checked_part_by_part_and_whole() {
    let c = content();
    let t = c.task("your-first-flow").unwrap();
    let flow = parse(CAREFUL, &t.names());
    let cx = |i: &Item| context(t, CAREFUL, &i.lines);
    let answer = |kept: Vec<Item>| Answer {
        kept,
        left: vec![Left {
            lines: vec![4, 7, 8],
            what: "reading and changing the file, and running the tests".into(),
        }],
    };
    assert_eq!(
        check(&answer(vec![red(), ask()]), &[], &flow, None, &cx),
        Ok(())
    );
    // Only from lines of theirs: what they left of the starting flow, and
    // kelve's own comments, aren't.
    let mine = theirs(t, CAREFUL);
    assert!(
        [5, 6, 7, 11, 15, 16, 17, 19]
            .iter()
            .all(|n| mine.contains(n))
            && ![1, 2, 4, 10, 12].iter().any(|n| mine.contains(n)),
        "{mine:?}"
    );
    assert_eq!(
        check(&answer(vec![red(), ask()]), &[], &flow, Some(&mine), &cx),
        Ok(())
    );
    let helpers = c.task("a-helpers-work").unwrap();
    assert!(
        theirs(
            helpers,
            "# A helper's work\nread src/dates.rs\n# mine\nask Sam: which?"
        ) == [3, 4]
    );
    let got = check(
        &answer(vec![Item {
            lines: vec![4],
            ..ask()
        }]),
        &[],
        &flow,
        Some(&mine),
        &cx,
    )
    .unwrap_err();
    assert!(
        got.starts_with("The part from line 4: Its lines are the task's starting flow"),
        "{got}"
    );
    let fails = |kept: Vec<Item>, have: &[Line], why: &str| {
        let got = check(&answer(kept), have, &flow, None, &cx).expect_err(why);
        assert!(got.contains(why), "{why}: {got}");
    };
    // Its lines are their flow's.
    fails(
        vec![Item {
            lines: vec![9, 40],
            ..red()
        }],
        &[],
        "The part from lines 9, 40: Their flow has no step on line 9, 40.",
    );
    fails(
        vec![Item {
            lines: Vec::new(),
            ..red()
        }],
        &[],
        "Give the lines of their flow it came from.",
    );
    // Kelve's moments, or text alone.
    fails(
        vec![Item {
            moments: vec!["when_red".into()],
            ..red()
        }],
        &[],
        "when_red isn't one of kelve's moments",
    );
    // A reason only from the lines it came from.
    fails(
        vec![Item {
            lines: vec![5],
            ..red()
        }],
        &[],
        "The part from line 5: They gave no reason here",
    );
    // The task's own words, never.
    fails(
        vec![Item {
            parts: Parts {
                when: "a test Sam wrote fails after your change to the code".into(),
                ..red().parts
            },
            ..red()
        }],
        &[],
        "cue names Sam",
    );
    // Two new lines on one cue: one, with an unless.
    fails(
        vec![
            red(),
            Item {
                lines: vec![11],
                parts: Parts {
                    act: "read the test and work out why it fails before anything else".into(),
                    ..red().parts
                },
                ..red()
            },
        ],
        &[],
        "The part from lines 10, 11, 12, 13 and the part from line 11 have one cue",
    );
    // A line of theirs on the same cue: same, or replaces, never a new one.
    let mine = have(&red(), 7);
    let theirs = std::slice::from_ref(&mine);
    fails(vec![red()], theirs, "same cue as line 7: answer same 7");
    let same = Item {
        is: Is::Same,
        number: 7,
        parts: Parts::default(),
        ..red()
    };
    assert_eq!(check(&answer(vec![same]), theirs, &flow, None, &cx), Ok(()));
    let replaces = Item {
        is: Is::Replaces,
        number: 7,
        ..red()
    };
    assert_eq!(
        check(&answer(vec![replaces.clone()]), theirs, &flow, None, &cx),
        Ok(())
    );
    fails(
        vec![replaces.clone(), replaces],
        theirs,
        "Two parts replace line 7",
    );
    fails(
        vec![Item {
            is: Is::Same,
            number: 9,
            ..red()
        }],
        theirs,
        "names line 9, which they don't have",
    );
    // What's left out is from their flow too.
    let mut wrong = answer(vec![red()]);
    wrong.left[0].lines.push(77);
    assert!(
        check(&wrong, &[], &flow, None, &cx)
            .unwrap_err()
            .contains("left out names a line")
    );
}

#[test]
fn a_line_from_one_real_moment_is_at_that_moment_or_found_by_words() {
    let cx = Context {
        allowed: "Read the failing test first. Don't touch it.".into(),
        nouns: Vec::new(),
        reasons: vec!["Read the failing test first. Don't touch it.".into()],
    };
    let instead = Item {
        lines: Vec::new(),
        parts: Parts {
            reason: String::new(),
            ..red().parts
        },
        ..red()
    };
    let at = [Moment::TestFails { not_mine: true }];
    let against = Against {
        have: &[],
        flow: None,
        theirs: None,
        at: Some(&at),
    };
    // A line for any failing test covers this one.
    assert_eq!(check_item(&instead, &cx, &against), Ok(()));
    let text = Item {
        moments: vec!["text".into()],
        ..instead.clone()
    };
    assert_eq!(check_item(&text, &cx, &against), Ok(()));
    let push = Item {
        moments: vec!["run/push".into()],
        ..instead.clone()
    };
    let why = check_item(&push, &cx, &against).unwrap_err();
    assert!(
        why.starts_with("The line: ") && why.contains("test_fails/not_mine, or text"),
        "{why}"
    );
    // Held to the very same cue against what they have.
    let near = Line {
        id: 3,
        parts: Parts {
            when: "a test you didn't write fails after you change the code".into(),
            ..red().parts
        },
        moments: vec![Moment::TestFails { not_mine: false }],
        ..Line::default()
    };
    let against = Against {
        have: std::slice::from_ref(&near),
        ..against
    };
    assert_eq!(check_item(&instead, &cx, &against), Ok(()));
}

#[test]
fn parts_fold_into_the_persona_as_new_the_same_or_replacing() {
    let origin = Origin::Task {
        task: "your-first-flow".into(),
        lines: vec![10, 11, 12, 13],
        title: String::new(),
    };
    let said = vec!["read tests/receipt.rs and work out why".to_string()];
    let Fold::Keep(l) = fold(&red(), said.clone(), "start-here", origin.clone()) else {
        panic!("new");
    };
    assert_eq!(
        l.sentence,
        "When a test you didn't write fails after your change, find out what it's telling you before you change anything, rather than editing the test to expect the new output so that it passes."
    );
    assert_eq!(l.moments, [Moment::TestFails { not_mine: false }]);
    assert_eq!(
        (l.said.clone(), l.area.as_str()),
        (said.clone(), "start-here")
    );
    assert_eq!(l.origin, origin);
    assert!(l.last.is_empty());
    // Found by words: no moments.
    let Fold::Keep(by_words) = fold(&ask(), Vec::new(), "start-here", Origin::Unknown) else {
        panic!("new");
    };
    assert!(by_words.moments.is_empty());
    let same = Item {
        is: Is::Same,
        number: 4,
        ..red()
    };
    assert_eq!(
        fold(&same, said.clone(), "start-here", origin.clone()),
        Fold::Reinforce { id: 4, said }
    );
    let replaces = Item {
        is: Is::Replaces,
        number: 4,
        last: "You edited the test.".into(),
        ..red()
    };
    let session = Origin::Session {
        session: "s1".into(),
        seq: 3,
    };
    let Fold::Replace { id, line } = fold(&replaces, Vec::new(), line::LOG, session) else {
        panic!("replaces");
    };
    assert_eq!((id, line.last.as_str()), (4, "You edited the test."));
    let Fold::Replace { line, .. } = fold(&replaces, Vec::new(), "start-here", origin) else {
        panic!("replaces");
    };
    assert!(line.last.is_empty(), "a made-up task has no last time");
}

#[test]
fn the_answer_has_its_shape_and_reads_what_a_model_leaves_out() {
    let learn = schema();
    let item = &learn["properties"]["kept"]["items"];
    assert!(item["properties"]["lines"].is_object() && item["properties"]["last"].is_null());
    let instead = item_schema(true);
    assert!(instead["properties"]["last"].is_object() && instead["properties"]["lines"].is_null());
    let parsed: Answer = serde_json::from_value(json!({ "kept": [
        { "lines": [5], "when": "x", "act": "y", "rather": "z", "unless": null, "reason": null,
          "trait": "t", "moments": null, "is": "replaces", "number": 4 },
        { "lines": null, "is": "same", "number": null, "moments": ["text"] }
    ], "left": [{ "lines": [4], "what": "reading" }] }))
    .unwrap();
    assert_eq!(parsed.kept[0].parts.act, "y");
    assert_eq!(
        (
            parsed.kept[0].is,
            parsed.kept[0].number,
            parsed.kept[0].trait_.as_str()
        ),
        (Is::Replaces, 4, "t")
    );
    assert!(parsed.kept[0].moments.is_empty() && parsed.kept[1].lines.is_empty());
    assert_eq!(parsed.left[0].what, "reading");
    assert_eq!(
        serde_json::from_value::<Answer>(json!({})).unwrap(),
        Answer::default()
    );
}

#[test]
fn nothing_panics_on_odd_answers() {
    let c = content();
    let t = c.task("your-first-flow").unwrap();
    let flow = parse(CAREFUL, &t.names());
    for odd in ["", " ", "é", "`", "日本", "\u{301}", "text", "run/"] {
        let item = Item {
            lines: vec![0, u32::MAX],
            parts: Parts {
                when: odd.into(),
                act: odd.into(),
                rather: odd.into(),
                unless: odd.into(),
                reason: odd.into(),
            },
            trait_: odd.into(),
            moments: vec![odd.into()],
            is: Is::Replaces,
            number: i64::MIN,
            last: odd.into(),
        };
        let answer = Answer {
            kept: vec![item.clone(), item.clone()],
            left: vec![Left {
                lines: vec![u32::MAX],
                what: odd.into(),
            }],
        };
        let _ = check(&answer, &[], &flow, None, &|i: &Item| {
            context(t, odd, &i.lines)
        });
        let _ = fold(&item, Vec::new(), odd, Origin::Unknown);
        let _ = changed(odd, odd);
        let _ = material(t, odd, &[]);
    }
}
