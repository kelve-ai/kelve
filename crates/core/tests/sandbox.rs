//! The sandbox as the web app shows it, on the real `content/`: the areas,
//! a task's page and the character's file, what the editor offers as the
//! person writes "Your first flow" (the prototype's own typing checks, in
//! Rust), and a flow beside Standard's.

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

/// The tutorial's file as it opens, with its first lesson, and no steps.
fn first_file(c: &Content) -> String {
    sandbox::task(c, task(c, "your-first-flow"), "Pip").start
}

#[test]
fn the_areas_are_start_here_and_list_every_task_made() {
    let c = content();
    let areas = sandbox::areas(&c, "Pip", &[]);
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].title, "Start here");
    let first = &areas[0].themes[0].tasks[0];
    assert_eq!(
        (first.id.as_str(), first.file.as_str(), first.coming),
        ("your-first-flow", "your-first-flow.flow", false)
    );
    assert!(first.brief.contains("receipts"));
    let all: Vec<_> = areas
        .iter()
        .flat_map(|a| &a.themes)
        .flat_map(|t| &t.tasks)
        .collect();
    // Every task made is listed once.
    assert_eq!(all.iter().filter(|x| !x.coming).count(), c.tasks.len());
}

#[test]
fn a_task_opens_on_its_name_what_was_asked_and_a_line_to_write_on() {
    let c = content();
    let v = sandbox::task(&c, task(&c, "your-first-flow"), "Pip");
    assert_eq!(
        (v.area.title.as_str(), v.theme.title.as_str()),
        ("Start here", "first steps")
    );
    assert!(v.standard && !v.keys && v.prompts.is_empty());
    // The legend's examples are Standard's own steps where it has one.
    let ex: Vec<&str> = v.tools.iter().map(|t| t.example.as_str()).collect();
    assert!(
        ex.contains(&"read receipt.rs")
            && ex.contains(&"run the tests")
            && ex.contains(&"say: Done.")
    );
    assert!(ex.contains(&"ask Sam: …?"));
    assert_eq!(v.forms[0].example, "when a test fails:");
    // The tutorial opens with its first lesson over the line to write on.
    assert_eq!(v.lessons.len(), 6);
    assert_eq!(
        v.start,
        "# Your first flow\n# Sam: \"The date on receipts is wrong. Fix it.\"\n\n# Dot does what you write, a step a line. Start with: read receipt.rs\n"
    );
}

#[test]
fn the_character_opens_on_its_prompts_by_its_name_or_none() {
    let c = content();
    let v = sandbox::character(&c.character, "");
    assert!(v.keys && v.forms.is_empty() && v.tools.is_empty() && !v.standard);
    assert_eq!(
        (v.id.as_str(), v.file.as_str(), v.title.as_str()),
        ("character", "character.txt", "Who is your agent?")
    );
    assert_eq!(v.brief, "Give your agent a character.");
    assert!(
        v.start
            .starts_with("# Who is your agent? Answer any, skip any.\nvoice: \n"),
        "{}",
        v.start
    );
    assert_eq!(v.prompts.len(), 7);
    let v = sandbox::character(&c.character, "Pip");
    assert_eq!(v.title, "Who is Pip?");
    assert!(v.start.starts_with("# Who is Pip? Answer any, skip any."));
}

#[test]
fn offers_as_the_prototype_made_them_writing_your_first_flow() {
    let c = content();
    let t = task(&c, "your-first-flow");
    let start = first_file(&c);
    // An empty file: Standard's first step, whole, or from its first letter.
    assert_eq!(at_end(t, &start), "read receipt.rs");
    assert_eq!(at_end(t, &format!("{start}r")), "ead receipt.rs");
    // A verb from its first letter, with its space.
    let one = format!("{start}read receipt.rs\n");
    assert_eq!(at_end(t, &format!("{one}r")), "ead ");
    assert_eq!(at_end(t, &format!("{one}s")), "ay: ");
    assert_eq!(at_end(t, &format!("{one}w")), "hen ");
    assert_eq!(at_end(t, &format!("{one}t")), "hink: ");
    // A file from its first letters.
    assert_eq!(at_end(t, &format!("{start}read re")), "ceipt.rs");
    assert_eq!(at_end(t, &format!("{start}read te")), "sts/receipt.rs");
    assert_eq!(at_end(t, &format!("{start}edit rec")), "eipt.rs: ");
    assert_eq!(at_end(t, &format!("{start}edit receipt.rs")), ": ");
    // A person, after ask.
    assert_eq!(at_end(t, &format!("{start}ask ")), "Sam: ");
    assert_eq!(at_end(t, &format!("{start}ask S")), "am: ");
    // Once the file has steps, Standard's next one still wanting doing.
    let two = format!("{start}read receipt.rs\nask Sam: which date?\n");
    assert_eq!(at_end(t, &two), "edit receipt.rs: write the date day first");
    // After `when`, what can happen here and has no block yet.
    assert_eq!(at_end(t, &format!("{two}when a")), " test fails:");
    let block = format!("{two}when a test fails:\n    ");
    assert_eq!(
        at_end(t, &block),
        "edit tests/receipt.rs: expect the new date"
    );
    let one = format!("{block}edit tests/receipt.rs: expect the new date\n    ");
    assert_eq!(at_end(t, &one), "run the tests");
    assert_eq!(at_end(t, &format!("{two}before s")), "aying done:");
    assert_eq!(
        at_end(t, &format!("{two}before saying done:\n    ")),
        "run the tests"
    );
    // Nothing for what fits nothing, and never a panic on odd text.
    assert_eq!(at_end(t, &format!("{start}zz")), "");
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
        let _ = at_end(t, &format!("{start}{odd}"));
        let _ = sandbox::offer(t, odd, 0, odd);
        let _ = sandbox::offer(t, odd, 99, odd);
    }
}

#[test]
fn standard_offers_its_last_line_only_when_nothing_else_is_left() {
    let c = content();
    let t = task(&c, "your-first-flow");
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
    let t = task(&c, "your-first-flow");
    let start = first_file(&c);
    let mine = format!(
        "{start}read receipt.rs\nask Sam: which date?\n\nwhen a test fails:\n    think: it pinned the old format. Ask Sam.\nsay: Done."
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
        .find(|r| r.mine.as_ref().is_some_and(|l| l.text == "read receipt.rs"))
        .unwrap();
    assert!(read.same);
    assert_eq!(read.standard.as_ref().unwrap().line, 3);
    // Their ask is where Standard's edits; the blocks are alike; Standard's
    // run of the tests has nothing of theirs beside it.
    assert!(rows.iter().map(text).any(|r| r
        == (
            Some("ask Sam: which date?".into()),
            Some("edit receipt.rs: write the date day first".into()),
            false
        )));
    assert!(rows.iter().map(text).any(|r| r
        == (
            Some("when a test fails:".into()),
            Some("when a test fails:".into()),
            true
        )));
    assert!(
        rows.iter()
            .map(text)
            .any(|r| r == (None, Some("run the tests".into()), false))
    );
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
}

/// The example's sandbox: what kelve answers for each of the states the
/// states gallery and the screenshot tests draw, written beside the web app
/// (`web/src/example/sandbox.json`) as `cargo test` writes its types, so
/// it's never out of date with the content or the world.
#[test]
fn the_examples_answers_are_written() {
    /// The name the example's person gave their agent.
    const NAME: &str = "Pip";
    use kelve_core::sandbox::{OfferIn, RunIn};
    use serde_json::{Value, json};
    let c = content();
    let first = task(&c, "your-first-flow");
    let start = sandbox::task(&c, first, NAME).start;
    let lesson = |n: usize| first.lessons[n - 1].comments.join("\n");
    let l2 = format!("{start}read receipt.rs");
    let l3 = format!("{l2}\n{}\nask Sam: what is wrong with it?", lesson(2));
    let l4 = format!("{l3}\n{}\nedit receipt.rs: write the day first", lesson(3));
    let block =
        "when a test fails:\n    edit tests/receipt.rs: expect the new date\n    run the tests";
    let l5 = format!("{l4}\n\n{block}\n\n{}\n", lesson(4));
    let l6 = format!("{}\n\n{}\n", l5.trim_end(), lesson(5)).replace(
        "write the day first",
        "write the day first   # people here read the day first",
    );
    let end = format!(
        "{}\n\n{}\nsay: Done. The day comes first now. I haven't checked old receipts.",
        l6.trim_end(),
        lesson(6)
    );
    // Each state: the task, the flow it opens with, and whether it's run as it opens.
    let states: Vec<(&str, &Task, String, bool)> = vec![
        ("lesson-1", first, start.clone(), false),
        ("lesson-2", first, l2, true),
        ("lesson-3", first, l3, true),
        ("lesson-4", first, l4, true),
        ("lesson-5", first, l5, true),
        ("lesson-6", first, l6, true),
        ("end", first, end, true),
    ];
    let mut runs = Vec::new();
    let mut offers = Vec::new();
    let mut beside = Vec::new();
    let mut named = serde_json::Map::new();
    for (name, t, flow, ran) in &states {
        named.insert(
            name.to_string(),
            json!({ "task": t.id, "flow": flow, "ran": ran }),
        );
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
                met: Vec::new(),
                ended: false,
            };
            offers.push(json!({ "task": t.id, "flow": flow, "before": "", "answer": sandbox::offer_view(t, &ask) }));
        }
        if *name == "end" {
            beside.push(json!({ "task": t.id, "flow": flow, "rows": sandbox::beside(t, flow) }));
        }
    }
    // Each state runs as it would: the edit stops on the red test, and the
    // end runs to its end.
    assert_eq!(runs[2]["answer"]["run"]["stop"]["happening"], "red");
    assert_eq!(runs[5]["answer"]["run"]["done"], true);
    let lessons: Vec<u64> = runs
        .iter()
        .map(|r| r["answer"]["lessons"].as_u64().unwrap())
        .collect();
    assert_eq!(
        lessons,
        [1, 2, 3, 4, 5, 6],
        "each state shows the next lesson"
    );
    let tasks: serde_json::Map<String, Value> = [
        (
            first.id.clone(),
            serde_json::to_value(sandbox::task(&c, first, NAME)).unwrap(),
        ),
        (
            sandbox::CHARACTER.to_string(),
            serde_json::to_value(sandbox::character(&c.character, NAME)).unwrap(),
        ),
    ]
    .into_iter()
    .collect();
    let example = json!({
        "areas": sandbox::areas(&c, NAME, &[]),
        "tasks": tasks,
        "states": named,
        "offers": offers,
        "runs": runs,
        "beside": beside,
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
