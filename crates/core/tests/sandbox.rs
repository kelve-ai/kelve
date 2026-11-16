//! The sandbox as the web app shows it, on the real `content/`: the areas,
//! a task's page and the character's file, what the editor offers as the
//! person writes "Your first flow" (the prototype's own typing checks, in
//! Rust), and a flow beside Standard Co.'s.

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

/// The id the sandbox gives a folder at the top, by its name.
fn areas_id(tree: &[kelve_core::tree::Shown], name: &str) -> String {
    tree.iter().find(|n| n.name == name).unwrap().id.to_string()
}

/// What's offered with the caret at the end of `text`.
fn at_end(t: &Task, text: &str) -> String {
    let line = text.split('\n').count() as u32;
    let before = text.rsplit('\n').next().unwrap();
    sandbox::offer(t, text, line, before)
}

/// The two comments a task's file starts with, and no steps: what flows
/// here are written under. The tutorial itself opens on Standard Co.'s flow.
fn first_file(c: &Content) -> String {
    let t = task(c, "your-first-flow");
    format!("# {}\n# {}: \"{}\"\n\n", t.title, t.who, t.ask)
}

/// kelve's own tasks by id.
fn tasks_of(c: &Content) -> std::collections::BTreeMap<String, Task> {
    c.tasks.iter().map(|t| (t.id.clone(), t.clone())).collect()
}

#[test]
fn the_areas_are_the_folders_and_list_every_task() {
    let c = content();
    let tree = sandbox::first_tree(&c);
    let areas = sandbox::areas(&tree, &tasks_of(&c), "Pip");
    let titles: Vec<&str> = areas.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(titles, ["Start here", "Bigger changes"]);
    // What's in an area is a theme with no title.
    assert_eq!(areas[0].themes[0].title, "");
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
    let tree = sandbox::first_tree(&c);
    let v = sandbox::task(task(&c, "your-first-flow"), "Pip", &tree);
    assert_eq!(
        (v.area.title.as_str(), v.theme.title.as_str()),
        ("Start here", "")
    );
    assert_eq!(v.area.id, areas_id(&tree, "Start here"));
    assert_eq!(v.file, "your-first-flow.flow");
    assert!(v.standard && !v.keys && v.prompts.is_empty());
    // The legend's examples are Standard Co.'s own steps where it has one.
    let ex: Vec<&str> = v.tools.iter().map(|t| t.example.as_str()).collect();
    assert!(
        ex.contains(&"read receipt.rs")
            && ex.contains(&"run the tests")
            && ex.contains(&"say: Done.")
    );
    assert!(ex.contains(&"ask Sam: …?"));
    assert_eq!(v.forms[0].example, "when a test fails:");
    // The tutorial opens on Standard Co.'s flow, to run and then make theirs,
    // and its first lesson is done by a run.
    let t = task(&c, "your-first-flow");
    assert_eq!(v.lessons.len(), 5);
    assert!(v.lessons[0].run && v.lessons[0].put.is_none());
    assert!(v.lessons[1].put.is_some() && !v.lessons[1].run);
    assert!(v.start.starts_with("read receipt.rs\n") && v.start.ends_with("say: Done.\n"));
    assert!(t.standard.ends_with(v.start.trim_end()));
    assert!(sandbox::changed(t, &v.start).is_empty());
    // The legend says what each thing does, in a few words.
    assert!(v.tools.iter().all(|x| !x.means.is_empty()));
    assert!(v.forms.iter().any(|f| f.example == "after every edit:"));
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
    // An empty file: Standard Co.'s first step, whole, or from its first letter.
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
    // Once the file has steps, Standard Co.'s next one still wanting doing.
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
fn where_work_can_be_handed_off_the_helpers_forms_are_offered() {
    let c = content();
    let mut t = task(&c, "your-first-flow").clone();
    t.tools.push(kelve_core::flow::Verb::Hand);
    assert_eq!(at_end(&t, "read receipt.rs\nhand "), "a helper: ");
    assert_eq!(at_end(&t, "read receipt.rs\nat"), " once:");
    assert_eq!(
        at_end(&t, "read receipt.rs\nwhen a h"),
        "elper reports back:"
    );
    assert_eq!(at_end(&t, "read receipt.rs\nwhen y"), "ou hand work off:");
    let forms: Vec<String> = sandbox::task(&t, "Pip", &[])
        .forms
        .into_iter()
        .map(|f| f.put)
        .collect();
    assert!(forms.contains(&"at once:".to_string()), "{forms:?}");
    // Where nothing can be handed off, neither.
    let t = task(&c, "your-first-flow");
    assert_eq!(at_end(t, "read receipt.rs\nat"), "");
    assert_eq!(at_end(t, "read receipt.rs\nwhen a h"), "");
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
    // Their ask is where Standard Co.'s edits; the blocks are alike; Standard Co.'s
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
    // Standard Co.'s own flow beside it is alike all through.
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
    let start = sandbox::task(first, NAME, &[]).start;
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
    // Its block for the failing test taken out: the run stops there, and
    // Standard Co.'s block is offered.
    let stopped = start.replacen(
        "when a test fails:\n    edit tests/receipt.rs: expect the new date\n    run the tests\n\n",
        "",
        1,
    );
    // Each state: the task, the flow it opens with, whether it's run as it
    // opens, and how many of the tutorial's lessons are done.
    let states: Vec<(&str, &Task, String, bool, u32)> = vec![
        ("lesson-1", first, start.clone(), false, 0),
        ("lesson-2", first, start.clone(), true, 1),
        ("lesson-3", first, l2, true, 2),
        ("lesson-4", first, l3, true, 3),
        ("lesson-5", first, l4, false, 4),
        ("stopped", first, stopped, true, 1),
        ("end", first, end, true, 5),
    ];
    let mut runs = Vec::new();
    let mut offers = Vec::new();
    let mut beside = Vec::new();
    let mut named = serde_json::Map::new();
    let mut changed = Vec::new();
    for (name, t, flow, ran, shown) in &states {
        named.insert(
            name.to_string(),
            json!({ "task": t.id, "flow": flow, "ran": ran, "shown": shown }),
        );
        changed.push(json!({ "task": t.id, "flow": flow, "changed": sandbox::changed(t, flow) }));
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
        if *name == "end" {
            beside.push(json!({ "task": t.id, "flow": flow, "rows": sandbox::beside(t, flow) }));
        }
    }
    // Each state runs as it would: without its block, it stops on the red
    // test, and the end runs to its end.
    assert_eq!(runs[3]["answer"]["run"]["stop"]["happening"], "red");
    assert_eq!(runs[4]["answer"]["run"]["done"], true);
    let lessons: Vec<u64> = runs
        .iter()
        .map(|r| r["answer"]["lessons"].as_u64().unwrap())
        .collect();
    assert_eq!(lessons, [1, 2, 3, 1, 5], "each run moves the lessons on");
    // Each lesson's lines are marked as they're put in, changing the file
    // the tutorial opened with: none in Standard Co.'s own, nor in one with
    // only a block taken out.
    let found: Vec<usize> = changed
        .iter()
        .map(|p| p["changed"].as_array().unwrap().len())
        .collect();
    assert_eq!(found, [0, 0, 1, 2, 4, 0, 5], "{changed:#?}");
    let tree = sandbox::first_tree(&c);
    let tasks: serde_json::Map<String, Value> = [
        (
            first.id.clone(),
            serde_json::to_value(sandbox::task(first, NAME, &tree)).unwrap(),
        ),
        (
            sandbox::CHARACTER.to_string(),
            serde_json::to_value(sandbox::character(&c.character, NAME)).unwrap(),
        ),
    ]
    .into_iter()
    .collect();
    let example = json!({
        "areas": sandbox::areas(&tree, &tasks_of(&c), NAME),
        "tasks": tasks,
        "states": named,
        "offers": offers,
        "runs": runs,
        "beside": beside,
        "changed": changed,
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
