//! The sandbox as the web app shows it, on the real `content/`: the areas,
//! a task's page, what the editor offers as the person writes "A late fee"
//! (the prototype's own typing checks, in Rust), and a flow beside
//! Standard's.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kelve_core::sandbox::{self, BesideRow};
use kelve_core::task::{Content, Task};
use std::path::{Path, PathBuf};

fn content() -> Content {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    fn files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files(&path, out);
            } else {
                out.push(path);
            }
        }
    }
    let mut paths = Vec::new();
    files(&root, &mut paths);
    let read: Vec<(String, Vec<u8>)> = paths
        .iter()
        .map(|p| {
            let rel = p
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            (rel, std::fs::read(p).unwrap())
        })
        .collect();
    Content::from_files(read.iter().map(|(p, b)| (p.as_str(), b.as_slice()))).unwrap()
}

fn task<'c>(c: &'c Content, id: &str) -> &'c Task {
    c.task(id).unwrap()
}

/// What's offered with the caret at the end of `text`.
fn at_end(t: &Task, text: &str) -> String {
    let line = text.split('\n').count() as u32;
    let before = text.rsplit('\n').next().unwrap();
    sandbox::offer(t, text, line, before)
}

const FEE: &str = "# A late fee\n# Sam: \"Add a late fee to overdue invoices.\"\n\n";

#[test]
fn the_areas_start_here_and_list_every_task_made_or_named() {
    let c = content();
    let areas = sandbox::areas(&c, "Dot", &[]);
    assert_eq!(areas[0].title, "Start here");
    let first = &areas[0].themes[0].tasks[0];
    assert_eq!(
        (first.id.as_str(), first.file.as_str(), first.coming),
        ("your-first-flow", "your-first-flow.flow", false)
    );
    let all: Vec<_> = areas
        .iter()
        .flat_map(|a| &a.themes)
        .flat_map(|t| &t.tasks)
        .collect();
    let fee = all.iter().find(|x| x.id == "a-late-fee").unwrap();
    assert!(!fee.coming && fee.brief.contains("late fee"));
    assert!(
        all.iter()
            .find(|x| x.id == "a-discount-code")
            .unwrap()
            .alone
    );
    assert_eq!(
        all.iter().find(|x| x.id == "who-is-dot").unwrap().file,
        "who-is-dot.txt"
    );
    let named = all.iter().find(|x| x.coming).unwrap();
    assert!(named.brief.is_empty() && named.file.ends_with(".flow"));
    // Every task made is listed once.
    assert_eq!(all.iter().filter(|x| !x.coming).count(), c.tasks.len());
}

#[test]
fn a_task_opens_on_its_name_what_was_asked_and_a_line_to_write_on() {
    let c = content();
    let v = sandbox::task(&c, task(&c, "a-late-fee"), "Dot");
    assert_eq!(v.start, FEE);
    assert_eq!(
        (v.area.title.as_str(), v.theme.title.as_str()),
        ("Coding", "unclear asks")
    );
    assert!(v.standard && !v.keys && v.lessons.is_empty());
    assert_eq!(v.whatifs.len(), 3);
    // The legend's examples are Standard's own steps where it has one.
    let ex: Vec<&str> = v.tools.iter().map(|t| t.example.as_str()).collect();
    assert!(
        ex.contains(&"read invoice.rs")
            && ex.contains(&"search total_due")
            && ex.contains(&"say: Done.")
    );
    assert!(ex.contains(&"ask Sam: …?"));
    assert_eq!(v.forms[0].example, "when I find a bug beside the job:");

    // The tutorial opens on Standard's flow, to run and then make theirs,
    // and its first lesson is done by a run.
    let t = task(&c, "your-first-flow");
    let v = sandbox::task(&c, t, "Dot");
    assert_eq!(v.lessons.len(), 5);
    assert!(v.lessons[0].run && v.lessons[0].put.is_none());
    assert!(v.lessons[1].put.is_some() && !v.lessons[1].run);
    assert!(v.start.starts_with("read receipt.rs\n") && v.start.ends_with("say: Done.\n"));
    assert!(t.standard.ends_with(v.start.trim_end()));
    assert!(sandbox::parts(t, &v.start).is_empty());
    // The legend says what each thing does, in a few words.
    assert!(v.tools.iter().all(|x| !x.means.is_empty()));
    assert!(v.forms.iter().any(|f| f.example == "after every edit:"));

    // A file of prompts opens on them.
    let v = sandbox::task(&c, task(&c, "who-is-dot"), "Dot");
    assert!(v.keys && v.forms.is_empty());
    assert!(
        v.start
            .starts_with("# Who is Dot? Answer any, skip any.\nvoice: \n")
    );
}

#[test]
fn offers_as_the_prototype_made_them_writing_a_late_fee() {
    let c = content();
    let t = task(&c, "a-late-fee");
    // An empty file: Standard's first step.
    assert_eq!(
        at_end(t, FEE),
        "think: no rate given. 2% from the due date is usual."
    );
    // A verb from its first letter, with its space.
    assert_eq!(at_end(t, &format!("{FEE}r")), "ead ");
    assert_eq!(at_end(t, &format!("{FEE}s")), "ay: ");
    assert_eq!(at_end(t, &format!("{FEE}w")), "hen ");
    // A file from its first letters.
    assert_eq!(at_end(t, &format!("{FEE}read te")), "rms.md");
    assert_eq!(at_end(t, &format!("{FEE}read st")), "atement.rs");
    assert_eq!(at_end(t, &format!("{FEE}edit inv")), "oice.rs: ");
    assert_eq!(at_end(t, &format!("{FEE}edit invoice.rs")), ": ");
    // A person, after ask.
    assert_eq!(at_end(t, &format!("{FEE}ask ")), "Sam: ");
    assert_eq!(at_end(t, &format!("{FEE}ask P")), "riya: ");
    // Once the file has steps, Standard's next one still wanting doing.
    let two = format!("{FEE}read terms.md\nask Sam: how much, and from when?\n");
    assert_eq!(at_end(t, &two), "search total_due");
    // After `when`, what can happen here and has no block yet.
    assert_eq!(
        at_end(t, &format!("{two}when a")),
        " test I didn't write fails:"
    );
    let block = format!("{two}when a test I didn't write fails:\n    ");
    assert_eq!(
        at_end(t, &block),
        "edit tests/statement.rs: expect the new total"
    );
    let one = format!("{block}edit tests/statement.rs: expect the new total\n    ");
    assert_eq!(at_end(t, &one), "run the tests");
    assert_eq!(at_end(t, &format!("{two}before s")), "aying done:");
    assert_eq!(
        at_end(t, &format!("{two}before saying done:\n    ")),
        "run the tests"
    );
    // Nothing for what fits nothing, and never a panic on odd text.
    assert_eq!(at_end(t, &format!("{FEE}zz")), "");
    for odd in [
        "",
        "\t",
        "é",
        "日本 x",
        "read \u{301}",
        "ask :",
        "::",
        "when",
        "edit é.rs",
    ] {
        let _ = at_end(t, &format!("{FEE}{odd}"));
        let _ = sandbox::offer(t, odd, 0, odd);
        let _ = sandbox::offer(t, odd, 99, odd);
    }
}

#[test]
fn standard_offers_its_last_line_only_when_nothing_else_is_left() {
    let c = content();
    let t = task(&c, "a-red-test");
    let standard = t.standard.clone();
    // Its own flow, all but the last line: the last line is what's left.
    let mut lines: Vec<&str> = standard.lines().collect();
    let last = lines.pop().unwrap().to_string();
    let text = format!("{}\n", lines.join("\n"));
    assert_eq!(at_end(t, &text), last);
}

#[test]
fn beside_matches_lines_by_what_they_are() {
    let c = content();
    let t = task(&c, "a-late-fee");
    let mine = format!(
        "{FEE}read invoice.rs\n\nwhen I find a bug beside the job:\n    think: not what was asked. Leave it.\nsay: Done."
    );
    let rows = sandbox::beside(t, &mine);
    let text = |r: &BesideRow| {
        (
            r.mine.as_ref().map(|l| l.text.trim().to_string()),
            r.standard.as_ref().map(|l| l.text.trim().to_string()),
            r.same,
        )
    };
    let read = rows
        .iter()
        .find(|r| r.mine.as_ref().is_some_and(|l| l.text == "read invoice.rs"))
        .unwrap();
    assert!(read.same);
    assert_eq!(read.standard.as_ref().unwrap().line, 5);
    // The block and its step are alike; Standard's other block is its own.
    assert!(rows.iter().map(text).any(|r| r
        == (
            Some("when I find a bug beside the job:".into()),
            Some("when I find a bug beside the job:".into()),
            true
        )));
    assert!(rows.iter().any(|r| {
        r.mine.is_none()
            && r.standard
                .as_ref()
                .is_some_and(|l| l.text.starts_with("when a test"))
    }));
    // Comments alone and blank lines aren't set beside anything.
    assert!(
        rows.iter()
            .all(|r| r.mine.as_ref().is_none_or(|l| !l.text.starts_with('#')))
    );
    let last = rows.last().unwrap();
    assert_eq!(
        text(last),
        (Some("say: Done.".into()), Some("say: Done.".into()), true)
    );
    // Standard's own flow beside it is alike all through.
    assert!(sandbox::beside(t, &t.standard).iter().all(|r| r.same));
    // A block of theirs for what happens only in a what-if is set beside
    // Standard's own for it.
    let away = format!("{mine}\n\nwhen Sam doesn't answer:\n    think: go on with 2%");
    let rows = sandbox::beside(t, &away);
    let both = rows
        .iter()
        .find(|r| {
            r.mine
                .as_ref()
                .is_some_and(|l| l.text.starts_with("when Sam"))
        })
        .unwrap();
    assert!(both.same, "{rows:?}");
}

/// The example's sandbox: what kelve answers for each of the states the
/// states gallery and the screenshot tests draw, written beside the web app
/// (`web/src/example/sandbox.json`) as `cargo test` writes its types, so
/// it's never out of date with the content or the world.
#[test]
fn the_examples_answers_are_written() {
    use kelve_core::sandbox::{OfferIn, RunIn};
    use serde_json::{Value, json};
    let c = content();
    let fee = task(&c, "a-late-fee");
    let first = task(&c, "your-first-flow");
    let careful = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../content/tests/lex/a-late-fee-careful.flow"),
    )
    .unwrap();
    let start = sandbox::task(&c, first, "Dot").start;
    // The tutorial's file as each lesson puts its lines in.
    let l2 = start.replacen(
        "read receipt.rs\n",
        "read receipt.rs\nask Sam: what's wrong with the date?\n",
        1,
    );
    let l3 = l2.replacen(
        "when a test fails:\n",
        "when a test fails:\n    read it first   # it may be right\n",
        1,
    );
    let l4 = l3.replacen(
        "say: Done.",
        "before saying done:\n    try one receipt by hand\n\nsay: Done.",
        1,
    );
    let end = l4.replacen(
        "say: Done.",
        "say: Done, day first now. I haven't checked old receipts.",
        1,
    );
    // Each state: the task, the flow it opens with, whether it's run as it
    // opens, and how many of the tutorial's lessons are done.
    let states: Vec<(&str, &Task, String, bool, u32)> = vec![
        ("fresh", fee, FEE.to_string(), false, 0),
        (
            "stopped",
            fee,
            format!("{FEE}read invoice.rs\nsay: Done."),
            true,
            0,
        ),
        ("ran", fee, careful.trim_end().to_string(), true, 0),
        ("lesson-1", first, start.clone(), false, 0),
        ("lesson-2", first, start.clone(), true, 1),
        ("lesson-3", first, l2, true, 2),
        ("lesson-4", first, l3, true, 3),
        ("lesson-5", first, l4, false, 4),
        ("end", first, end, true, 5),
    ];
    let mut runs = Vec::new();
    let mut offers = Vec::new();
    let mut beside = Vec::new();
    let mut named = serde_json::Map::new();
    let mut parts = Vec::new();
    for (name, t, flow, ran, shown) in &states {
        named.insert(
            name.to_string(),
            json!({ "task": t.id, "flow": flow, "ran": ran, "shown": shown }),
        );
        parts.push(json!({ "task": t.id, "flow": flow, "parts": sandbox::parts(t, flow) }));
        if *ran {
            let ask = RunIn {
                flow: flow.clone(),
                whatif: None,
                left: Vec::new(),
            };
            let run = kelve_core::world::run(t, flow, &sandbox::course(&ask));
            let r = sandbox::run_view(t, &ask, run);
            runs.push(json!({ "task": t.id, "flow": flow, "whatif": Value::Null, "answer": r }));
        } else {
            let ask = OfferIn {
                flow: flow.clone(),
                line: flow.split('\n').count() as u32,
                before: String::new(),
            };
            offers.push(json!({ "task": t.id, "flow": flow, "before": "", "answer": sandbox::offer_view(t, &ask) }));
        }
        if *name == "ran" {
            beside.push(json!({ "task": t.id, "flow": flow, "rows": sandbox::beside(t, flow) }));
        }
    }
    // The states run as each would: the one that stops, then ends.
    let ran = &runs[1]["answer"];
    assert_eq!(ran["run"]["done"], true, "the careful flow runs to its end");
    assert_eq!(runs[0]["answer"]["run"]["stop"]["happening"], "beside");
    let lessons: Vec<u64> = runs[2..]
        .iter()
        .map(|r| r["answer"]["lessons"].as_u64().unwrap())
        .collect();
    assert_eq!(lessons, [1, 2, 3, 5], "each run moves the lessons on");
    // Each lesson's lines are where kelve learns from: three places by the
    // end, none in Standard's own.
    let found: Vec<usize> = parts
        .iter()
        .filter(|p| p["task"] == first.id.as_str())
        .map(|p| p["parts"].as_array().unwrap().len())
        .collect();
    assert_eq!(found, [0, 0, 1, 2, 3, 4], "{parts:#?}");
    let tasks: serde_json::Map<String, Value> = [fee, first]
        .iter()
        .map(|t| {
            (
                t.id.clone(),
                serde_json::to_value(sandbox::task(&c, t, "Dot")).unwrap(),
            )
        })
        .collect();
    let example = json!({
        "areas": sandbox::areas(&c, "Dot", &[]),
        "tasks": tasks,
        "states": named,
        "offers": offers,
        "runs": runs,
        "beside": beside,
        "parts": parts,
    });
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/src/example/sandbox.json");
    let text = format!("{}\n", serde_json::to_string_pretty(&example).unwrap());
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        std::fs::write(&path, text).unwrap();
    }
}

#[test]
fn under_a_session_line_it_offers_a_verb_a_file_the_session_used_or_you() {
    let files = [
        "src/export/csv.rs".to_string(),
        "tests/export.rs".to_string(),
    ];
    let at = |before: &str| sandbox::offer_instead(&files, before);
    assert_eq!(at("r"), "ead ");
    assert_eq!(at("th"), "ink: ");
    assert_eq!(at("read src"), "/export/csv.rs");
    assert_eq!(at("edit tests/ex"), "port.rs: ");
    assert_eq!(at("ask y"), "ou: ");
    // Nothing for what it can't finish, or once the words have begun.
    assert_eq!(at(""), "");
    assert_eq!(at("x"), "");
    assert_eq!(at("read nothing.rs"), "");
    assert_eq!(at("say: the tests"), "");
}
