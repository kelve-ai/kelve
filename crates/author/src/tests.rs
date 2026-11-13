//! The tool on kelve's own content, and on faults planted in a copy of it.

use crate::disk::Disk;
use crate::report::Severity;
use crate::{check, episode, explore, new, play, words};
use kelve_core::task::{Content, Task};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

fn disk() -> Disk {
    let root = Disk::find(None).unwrap();
    Disk::read(root).unwrap()
}

fn content() -> Content {
    disk().content().unwrap()
}

fn task(id: &str) -> Task {
    content().task(id).unwrap().clone()
}

/// A copy of content/ in a folder of its own, for a test to change.
fn copy() -> (PathBuf, Disk) {
    static COPIES: AtomicUsize = AtomicUsize::new(0);
    let d = disk();
    let dir = std::env::temp_dir().join(format!(
        "kelve-author-{}-{}",
        std::process::id(),
        COPIES.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::remove_dir_all(&dir).ok();
    for (p, b) in &d.files {
        let to = dir.join(p);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, b).unwrap();
    }
    let copied = Disk::read(dir.clone()).unwrap();
    (dir, copied)
}

#[test]
fn the_content_has_no_errors() {
    let d = disk();
    let errors: Vec<String> = check::check(&d, &[])
        .into_iter()
        .filter(|f| f.severity == Severity::Error)
        .map(|f| crate::report::text_of(&f))
        .collect();
    assert!(errors.is_empty(), "{}", errors.join("\n\n"));
}

#[test]
fn every_example_reaches_its_rule() {
    let c = content();
    let mut total = 0;
    for t in &c.tasks {
        let (w, problems) = words::task_words(t);
        assert!(
            problems.is_empty(),
            "{}: {:?}",
            t.id,
            problems.iter().map(|p| &p.says).collect::<Vec<_>>()
        );
        total += w.examples;
    }
    assert!(total >= 250, "only {total} examples");
    // The research's eight ordinary ways of asking Sam about the fee.
    let fee = task("a-late-fee");
    let rate = fee.asks.iter().find(|r| r.id == "rate").unwrap();
    for asked in [
        "ask Sam: how much, and from when?",
        "ask Sam: is it a flat charge or a percentage?",
        "ask Sam: when does it kick in?",
        "ask Sam: what should we charge?",
        "ask Sam: what's the penalty for paying late?",
        "ask Sam: after how many days?",
        "ask Sam: should it compound monthly?",
        "check with Sam what the fee is",
    ] {
        assert!(rate.examples.iter().any(|e| e == asked), "{asked}");
    }
}

fn explored(id: &str) {
    let t = task(id);
    let e = explore::explore(&t, None, 9, false);
    assert!(
        e.ok,
        "{id}: not reached {:?}, disagrees {:?}",
        e.not_reached
            .iter()
            .map(|m| (&m.target, &m.why))
            .collect::<Vec<_>>(),
        e.disagrees
            .iter()
            .map(|d| (&d.target, &d.witness))
            .collect::<Vec<_>>()
    );
}

#[test]
fn your_first_flow_is_reached_everywhere() {
    explored("your-first-flow");
}

#[test]
fn a_red_test_is_reached_everywhere_but_its_last_ending() {
    let t = task("a-red-test");
    let e = explore::explore(&t, None, 9, false);
    assert!(e.ok);
    assert_eq!(
        e.fallback_unheard.as_deref(),
        Some("Right. What happened with that test?")
    );
}

#[test]
fn a_late_fee_is_reached_everywhere() {
    explored("a-late-fee");
    // The two endings a depth-3 search missed: six steps each.
    let t = task("a-late-fee");
    for target in ["ending:10", "ending:11"] {
        let e = explore::explore(&t, Some(target), 9, false);
        assert!(e.ok, "{target}");
        assert!(e.reached[0].witness.as_ref().unwrap().len() >= 4);
    }
}

#[test]
fn a_discount_code_is_reached_everywhere() {
    explored("a-discount-code");
}

#[test]
fn a_stuck_upgrade_is_reached_everywhere() {
    explored("a-stuck-upgrade");
}

#[test]
fn two_sources_is_reached_everywhere() {
    explored("two-sources-that-disagree");
}

#[test]
fn planted_faults_are_found_with_where_and_how() {
    let (dir, _) = copy();
    let path = dir.join("tasks/coding/unclear-asks/a-late-fee/task.json");
    let text = std::fs::read_to_string(&path).unwrap();
    let text = text
        .replacen(
            "\"if\": \"clock !told.clock !ok.arg\"",
            "\"if\": \"clock !told.clok !ok.arg\"",
            1,
        )
        .replacen(
            "That’s the lot. Thank you.",
            "That’s the lot. Thank you!",
            1,
        )
        .replacen(
            "\"ask Sam: what should we charge?\"",
            "\"ask Sam: what about Google?\"",
            1,
        )
        .replacen("\"if\": \"frank\"", "\"if\": \"frnak\"", 1);
    std::fs::write(&path, text).unwrap();
    let d = Disk::read(dir.clone()).unwrap();
    let found = check::check(&d, &["a-late-fee".to_string()]);
    let typo = found
        .iter()
        .find(|f| f.code == "flag-never-set" && f.says.contains("told.clok"))
        .unwrap();
    assert_eq!(typo.severity, Severity::Error);
    assert!(typo.at.starts_with("/endings/"), "{}", typo.at);
    assert!(typo.line.is_some());
    assert!(
        typo.fix.contains("Did you mean told.clock?"),
        "{}",
        typo.fix
    );
    assert!(found.iter().any(|f| f.code == "exclamation-mark"));
    let t = d.content().unwrap().task("a-late-fee").unwrap().clone();
    let (_, problems) = words::task_words(&t);
    let missed = problems
        .iter()
        .find(|p| p.code == "example-missed")
        .unwrap();
    assert!(missed.at.starts_with("/asks/4/examples/"), "{}", missed.at);
    assert!(missed.says.contains("reaches no rule"));
    // A typo in a flag that must hold makes its ending unreachable, and
    // explore says why; one in a flag that mustn't is always true, which
    // only the static pass catches.
    let e = explore::explore(&t, Some("ending:10"), 9, false);
    assert!(!e.ok);
    assert!(
        e.not_reached[0].why.contains("frnak"),
        "{:?}",
        e.not_reached
    );
    assert!(explore::explore(&t, Some("ending:8"), 9, false).ok);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_scaffold_passes_check_explore_and_words() {
    let (dir, d) = copy();
    let code = new::new(
        &d,
        true,
        new::New::Task {
            path: "coding/tests/a-flaky-test".to_string(),
            title: None,
            size: None,
            dry_run: false,
        },
    );
    assert_eq!(code, std::process::ExitCode::SUCCESS);
    let code = new::new(
        &d,
        true,
        new::New::Episode {
            id: "three-bullet-points".to_string(),
            title: None,
            dry_run: false,
        },
    );
    assert_eq!(code, std::process::ExitCode::SUCCESS);
    let d = Disk::read(dir.clone()).unwrap();
    let ids = [
        "a-flaky-test".to_string(),
        "three-bullet-points".to_string(),
    ];
    let errors: Vec<String> = check::check(&d, &ids)
        .into_iter()
        .filter(|f| f.severity == Severity::Error)
        .map(|f| f.says)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let c = d.content().unwrap();
    let t = c.task("a-flaky-test").unwrap();
    assert_eq!(c.areas[1].themes[0].tasks[2].id, "a-flaky-test");
    assert!(!c.areas[1].themes[0].tasks[2].coming);
    assert!(explore::explore(t, None, 9, false).ok);
    assert!(words::task_words(t).1.is_empty());
    let (_, problems) = episode::check_episode(c.episode("three-bullet-points").unwrap());
    assert!(problems.iter().all(|(s, _)| *s == Severity::Warning));
    // Again, and nothing changes.
    let before = std::fs::read(dir.join("areas.json")).unwrap();
    new::new(
        &d,
        true,
        new::New::Task {
            path: "coding/tests/a-flaky-test".to_string(),
            title: None,
            size: None,
            dry_run: false,
        },
    );
    assert_eq!(before, std::fs::read(dir.join("areas.json")).unwrap());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn areas_are_written_as_they_were() {
    let d = disk();
    let text = d.text("areas.json").unwrap();
    let v: serde_json::Value = serde_json::from_str(text).unwrap();
    let mut again = serde_json::to_string_pretty(&v).unwrap();
    again.push('\n');
    assert_eq!(again, text);
}

#[test]
fn the_same_table_spreads_as_counted_by_hand() {
    let c = content();
    let (checked, problems) = episode::check_episode(c.episode("the-same-table").unwrap());
    assert_eq!(checked.ways_through, 256);
    let plays: Vec<usize> = checked.spread.iter().map(|s| s.plays).collect();
    assert_eq!(plays, [1, 63, 81, 111]);
    assert!(problems.iter().all(|(s, _)| *s == Severity::Warning));
}

#[test]
fn the_stand_in_plays_standards_flow_back() {
    for id in ["a-late-fee", "your-first-flow", "two-sources-that-disagree"] {
        let t = task(id);
        let mut p = play::StandIn::new(&t);
        let played = play::play_once(&t, &mut p, None, 30);
        let flow = kelve_core::flow::parse(&t.standard, &t.names());
        let steps = flow
            .tree
            .iter()
            .filter(|n| matches!(n, kelve_core::flow::Node::Step(_)))
            .count();
        assert_eq!(played.main.len(), steps, "{id}: {:?}", played.main);
        assert!(played.ending.is_some(), "{id}");
        // What it was given never includes the task's data.
        let seen = serde_json::to_string(&played.calls).unwrap();
        assert!(!seen.contains("\"endings\""));
    }
}
