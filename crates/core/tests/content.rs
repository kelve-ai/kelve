//! `content/`, loaded from disk: every file reads, every task is sound, and
//! every flow runs as the prototype's own engine ran it
//! (`content/tests/runs/`) and is coloured as its lexer coloured it
//! (`content/tests/lex/`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kelve_core::flow::{self, Token};
use kelve_core::task::{Content, Task};
use kelve_core::world::{self, Course};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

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

fn content() -> Content {
    let root = root();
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

#[test]
fn every_file_loads_and_every_task_is_sound() {
    let c = content();
    assert_eq!(c.problems(), Vec::<String>::new());
    let made: Vec<&str> = c.tasks.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(made, ["your-first-flow", "a-helpers-work"]);
    assert_eq!(
        c.folders(),
        [
            vec!["Start here".to_string()],
            vec!["Bigger changes".to_string()]
        ]
    );
    assert_eq!(c.character.prompts.len(), 7);
    // Every situation is a few short sentences.
    for t in &c.tasks {
        let sentences = t.brief.matches(". ").count() + 1;
        assert!(
            sentences <= 3 && t.brief.len() <= 300,
            "{}: {}",
            t.id,
            t.brief
        );
    }
}

#[test]
fn every_task_file_checks_clean_and_is_written_as_kelve_writes_it() {
    let root = root().join("tasks");
    let c = content();
    for t in &c.tasks {
        let text = std::fs::read_to_string(root.join(t.listed())).unwrap();
        let checked = kelve_core::task::check_file(&text);
        assert!(checked.ok(), "{}: {:?}", t.listed(), checked.problems);
        // What kelve exports of it is the file as it is.
        assert_eq!(c.files[&t.id].text(), text, "{}", t.listed());
    }
}

#[test]
fn the_published_schema_is_kelves_format() {
    let schema: Value =
        serde_json::from_slice(&std::fs::read(root().join("../docs/task.schema.json")).unwrap())
            .unwrap();
    let keys: Vec<&str> = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let mut want = kelve_core::task::file_keys().to_vec();
    want.sort_unstable();
    let mut got = keys.clone();
    got.sort_unstable();
    assert_eq!(got, want);
    let moments: Vec<String> = schema["$defs"]["moment"]["properties"]["moment"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .collect();
    let all: Vec<String> = kelve_core::moments::Moment::all()
        .into_iter()
        .map(|m| m.name())
        .collect();
    assert_eq!(moments, all);
    assert_eq!(
        schema["properties"]["kelve"]["const"],
        kelve_core::task::VERSION
    );
}

fn task<'a>(c: &'a Content, id: &str) -> &'a Task {
    c.task(id).unwrap_or_else(|| panic!("no task {id}"))
}

#[test]
fn runs_match_the_prototype() {
    let c = content();
    let dir = root().join("tests/runs");
    let mut checked = 0;
    let mut failures = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let golden: Value =
            serde_json::from_slice(&std::fs::read(entry.unwrap().path()).unwrap()).unwrap();
        let t = task(&c, golden["task"].as_str().unwrap());
        for f in golden["flows"].as_array().unwrap() {
            let text = f["text"].as_str().unwrap();
            let name = f["name"].as_str().unwrap();
            for r in f["runs"].as_array().unwrap() {
                let course: Course = serde_json::from_value(r["course"].clone()).unwrap();
                let got = serde_json::to_value(world::run(t, text, &course)).unwrap();
                if got != r["run"] {
                    failures.push(format!(
                        "{} / {name} / {:?}\nwant {}\ngot  {}",
                        t.id, course, r["run"], got
                    ));
                }
                checked += 1;
            }
            let got = serde_json::to_value(world::whatifs(t, text)).unwrap();
            if got != f["whatifs"] {
                failures.push(format!(
                    "{} / {name} / what-ifs\nwant {}\ngot  {}",
                    t.id, f["whatifs"], got
                ));
            }
        }
    }
    assert!(checked >= 20, "only {checked} runs");
    assert!(
        failures.is_empty(),
        "{} of {checked} differ:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[test]
fn tokens_match_the_golden_files() {
    let c = content();
    let dir = root().join("tests/lex");
    let mut checked = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let golden: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let text = std::fs::read_to_string(path.with_extension("flow")).unwrap();
        let names = match golden["task"].as_str() {
            Some("character") => flow::Names::new(&[], &[], None, true),
            Some(id) => task(&c, id).names(),
            None => flow::Names::default(),
        };
        let got = flow::lex(&text, &names);
        let want: Vec<Value> = golden["tokens"].as_array().unwrap().clone();
        let mut got_values = Vec::new();
        for t in &got {
            let mut v = serde_json::to_value(t).unwrap();
            v["text"] = Value::String(text[t.start..t.end].to_string());
            got_values.push(v);
        }
        if got_values != want {
            let first = got_values
                .iter()
                .zip(&want)
                .find(|(a, b)| a != b)
                .map(|(a, b)| format!("want {b}\ngot  {a}"))
                .unwrap_or_else(|| format!("{} tokens, want {}", got_values.len(), want.len()));
            panic!("{}: {first}", path.display());
        }
        let _: Vec<Token> = got;
        checked += 1;
    }
    assert!(checked >= 4, "only {checked} lex files");
}

#[test]
fn the_tutorial_moves_on_a_lesson_at_a_time() {
    let c = content();
    let t = task(&c, "your-first-flow");
    assert_eq!(t.lessons.len(), 5);
    let golden: Value = serde_json::from_slice(
        &std::fs::read(root().join("tests/runs/your-first-flow.json")).unwrap(),
    )
    .unwrap();
    for (n, f) in golden["flows"].as_array().unwrap().iter().enumerate() {
        let name = f["name"].as_str().unwrap();
        let Some(stage) = name.strip_prefix("lesson ") else {
            continue;
        };
        let stage: usize = stage.parse().unwrap();
        let text = f["text"].as_str().unwrap();
        let parsed = flow::parse(text, &t.names());
        let run = world::run_parsed(t, &parsed, &Course::main());
        assert_eq!(
            world::lessons_done(t, &parsed, Some(&run)),
            stage,
            "flow {n}: {name}"
        );
        // Without a run, nothing: the first lesson is a run.
        assert_eq!(world::lessons_done(t, &parsed, None), 0);
    }
    // Any wording that does it counts.
    let own = "look at receipt.rs\nwhich way round, Sam?\nchange receipt.rs so the day is first\n\nwhen the header test fails:\n    update the test   # it pinned the old format\n\nbefore I say it's done:\n    print a real receipt\n\nsay: Done.";
    let parsed = flow::parse(own, &t.names());
    let run = world::run_parsed(t, &parsed, &Course::main());
    assert_eq!(world::lessons_done(t, &parsed, Some(&run)), 5);
}

/// A fixed sequence of pseudo-random numbers, so a failure is the same
/// every time.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick<'a>(&mut self, from: &'a [String]) -> &'a str {
        &from[(self.next() % from.len() as u64) as usize]
    }
}

#[test]
fn any_flow_runs_in_every_task_without_panicking() {
    let c = content();
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    for t in c.tasks.iter().filter(|t| !t.standard.is_empty()) {
        // Pieces of lines: the language's words, the task's own names and
        // happenings, Standard Co.'s lines, and odd text.
        let mut pieces: Vec<String> = [
            "read",
            "edit",
            "run",
            "ask",
            "say:",
            "think:",
            "plan:",
            "hand",
            "search",
            "when",
            "before",
            "after",
            "if",
            "otherwise:",
            "stop",
            "again",
            "it",
            "the tests",
            "by hand",
            "wait",
            "# why",
            "because",
            "done",
            "?",
            ":",
            "fix",
            "try",
            "tell",
            "    ",
            "\t",
            "“",
            "£",
            "é",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        pieces.extend(t.files.iter().map(|f| f.name.clone()));
        pieces.extend(t.people.iter().map(|p| format!("{}:", p.name)));
        pieces.extend(t.happens.iter().map(|e| format!("when {}:", e.when)));
        pieces.extend(t.standard.lines().map(str::to_string));
        let mut courses = vec![Course::main(), Course::default()];
        courses.extend(t.whatifs.iter().map(|w| Course {
            whatif: Some(w.id.clone()),
            stop: true,
            left: vec![],
        }));
        for _ in 0..150 {
            let lines = rng.next() % 16;
            let text: Vec<String> = (0..lines)
                .map(|_| {
                    let n = rng.next() % 5;
                    (0..n)
                        .map(|_| rng.pick(&pieces).to_string())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect();
            let text = text.join("\n");
            for course in &courses {
                let r = world::run(t, &text, course);
                assert!(r.events.len() <= 240);
                let lines = text.split('\n').count() as u32;
                assert!(r.ran.iter().all(|n| *n >= 1 && *n <= lines), "{text:?}");
            }
            let _ = world::whatifs(t, &text);
        }
    }
}
