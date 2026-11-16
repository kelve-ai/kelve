//! kelve's model's jobs by hand, for trying their instructions on a real
//! model without kelve calling one: each job's exact prompt written out
//! (its instructions, its material as kelve sends it, and the shape its
//! answer is held to), and answers to them, written by whoever played the
//! model, checked with kelve's own checks. Ignored: run it by hand.
//!
//!   KELVE_BY_HAND=<folder> cargo test -p kelve-server --test by_hand -- --ignored
//!
//! The folder holds `cases/<case>.json`, one a prompt (below). Each is
//! written to `prompts/<case>.md`. An answer in `answers/<case>/<who>.json`
//! is checked into `<who>.check.txt`; one that fails gets its retry, the
//! prompt again with why, as kelve sends it, in `prompts/<case>.<who>.retry.md`,
//! and that retry's answer, `<who>.retry.json`, is checked in turn.
//!
//! A case is `{ "job": …, … }`:
//! - `learn`: `task` (a built-in task's id), `flow`, `have` (lines);
//! - `instead`: `moment`, `around`, `at` (moments), `wrote`, `have`;
//! - `moments`: `line` (a line), `task` (whose words it avoids), if any;
//! - `character`: `file`;
//! - `twin`: `task`;
//! - `alone`: `task`, with `twin` (which of its twins, from 0) to write
//!   for that, as Try it does; `name`, `lines` (sentences, or `have`,
//!   lines), `character`;
//! - `look`: `description`.
//!
//! A line is `{ "id", "when", "act", "rather", "unless", "reason", "trait",
//! "moments": ["test_fails"] }`.
//!
//! Two more, with the answers in hand: `matching_on_answers`, the lines'
//! examples as each model wrote them, matched against labelled moments
//! with kelve's built-in model; and `giving_at_moments`, what kelve gives
//! the agent at each moment of a made-up session, with the character as a
//! model compiled it. No test here calls a model.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use std::path::{Path, PathBuf};

use kelve_core::character::{self, CompileAnswer, Look};
use kelve_core::examples::{self, Sent};
use kelve_core::flow::parse;
use kelve_core::instructions::{self as jobs, Alone};
use kelve_core::learn::{self, Against, Answer, Have, Is, Item};
use kelve_core::line::{Context, Line, Parts};
use kelve_core::moments::Moment;
use kelve_core::task::{Task, TaskFile, Twin};
use serde_json::Value;

fn text(v: &Value, name: &str) -> String {
    v[name].as_str().unwrap_or_default().to_string()
}

fn texts(v: &Value, name: &str) -> Vec<String> {
    v[name]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn task(id: &str) -> Task {
    kelve_server::content::get()
        .task(id)
        .unwrap_or_else(|| panic!("no built-in task {id}"))
        .clone()
}

/// A line of a case, as kelve keeps one.
fn line_of(v: &Value) -> Line {
    let parts = Parts {
        when: text(v, "when"),
        act: text(v, "act"),
        rather: text(v, "rather"),
        unless: text(v, "unless"),
        reason: text(v, "reason"),
    };
    let mut l = Line::new(&parts);
    l.id = v["id"].as_i64().unwrap_or_default();
    l.trait_ = text(v, "trait");
    l.moments = texts(v, "moments")
        .iter()
        .filter_map(|m| Moment::parse(m))
        .collect();
    l
}

fn lines_of(v: &Value) -> Vec<Line> {
    v.as_array()
        .map(|a| a.iter().map(line_of).collect())
        .unwrap_or_default()
}

/// The task Try it writes for, from one of a task's twins.
fn twin_task(t: &Task, n: usize) -> Task {
    let twin: &Twin = &t.twins[n];
    let file = TaskFile {
        kelve: kelve_core::task::VERSION.to_string(),
        title: twin.title.clone(),
        situation: twin.situation.clone(),
        people: twin.people.clone(),
        files: twin.files.clone(),
        flow: Vec::new(),
        ..TaskFile::default()
    };
    file.task("try-by-hand", "", &[])
}

type Check = Box<dyn Fn(&Value) -> Result<(), String>>;

/// What's written of an answer beside whether it fits: each part, for a
/// person to read.
type Shown = Option<Box<dyn Fn(&Value) -> String>>;

/// A case's job, its material and kelve's check of an answer, as the
/// server builds them (`server::jobs`, `server::tries`).
fn job(case: &Value) -> (&'static str, Value, Check, Shown) {
    match case["job"].as_str().unwrap_or_default() {
        "learn" => {
            let t = task(&text(case, "task"));
            let flow = text(case, "flow");
            let have = lines_of(&case["have"]);
            let material = learn::material(&t, &flow, &Have::of(&have));
            let parsed = parse(&flow, &t.names());
            let theirs = learn::theirs(&t, &flow);
            let theirs2 = theirs.clone();
            let (t2, flow2, have2, parsed2) =
                (t.clone(), flow.clone(), have.clone(), parsed.clone());
            let check: Check = Box::new(move |v| {
                let answer: Answer = serde_json::from_value(v.clone()).map_err(|_| {
                    "Answer with kept and left: two lists, in the shape given.".to_string()
                })?;
                learn::check(&answer, &have, &parsed, Some(&theirs), &|i: &Item| {
                    learn::context(&t, &flow, &i.lines)
                })
            });
            // Each part on its own, as kelve keeps what fits of an answer
            // that failed twice, with its sentence.
            let parts = Box::new(move |v: &Value| {
                let answer: Answer = serde_json::from_value(v.clone()).unwrap_or_default();
                let against = Against {
                    have: &have2,
                    flow: Some(&parsed2),
                    theirs: Some(&theirs2),
                    at: None,
                };
                let mut out = Vec::new();
                for i in &answer.kept {
                    let cx = learn::context(&t2, &flow2, &i.lines);
                    let verdict = match learn::check_item(i, &cx, &against) {
                        Ok(()) => "ok".to_string(),
                        Err(w) => format!("FAILS: {w}"),
                    };
                    let what = match i.is {
                        Is::New => "new".to_string(),
                        Is::Same => format!("same {}", i.number),
                        Is::Replaces => format!("replaces {}", i.number),
                    };
                    out.push(format!(
                        "- lines {:?} [{}] {} {:?}\n  {}\n  trait: {}\n  {verdict}",
                        i.lines,
                        what,
                        i.moments.join(", "),
                        i.parts.reason,
                        Line::new(&i.parts).sentence,
                        i.trait_,
                    ));
                }
                for l in &answer.left {
                    out.push(format!("- left {:?}: {}", l.lines, l.what));
                }
                out.join("\n")
            });
            (jobs::LEARN, material, check, Some(parts))
        }
        "instead" => {
            let have = lines_of(&case["have"]);
            let at: Vec<Moment> = texts(case, "at")
                .iter()
                .filter_map(|m| Moment::parse(m))
                .collect();
            let (moment, around, wrote) = (
                text(case, "moment"),
                texts(case, "around"),
                text(case, "wrote"),
            );
            let material = jobs::instead_material(&moment, &around, &at, &wrote, &Have::of(&have));
            let cx = Context {
                allowed: format!("{wrote}\n{moment}\n{}", around.join("\n")),
                nouns: Vec::new(),
                reasons: vec![wrote.clone()],
            };
            let check: Check = Box::new(move |v| {
                let item: Item = serde_json::from_value(v.clone())
                    .map_err(|_| "Answer with one part, in the shape given.".to_string())?;
                learn::check_item(
                    &Item {
                        lines: Vec::new(),
                        ..item
                    },
                    &cx,
                    &Against {
                        have: &have,
                        flow: None,
                        theirs: None,
                        at: Some(&at),
                    },
                )
            });
            let shown = Box::new(|v: &Value| {
                let item: Item = serde_json::from_value(v.clone()).unwrap_or_default();
                format!(
                    "{}\n  moments: {}\n  last: {}",
                    Line::new(&item.parts).sentence,
                    item.moments.join(", "),
                    item.last
                )
            });
            (jobs::INSTEAD, material, check, Some(shown))
        }
        "moments" => {
            let l = line_of(&case["line"]);
            let avoid = case["task"]
                .as_str()
                .map(|t| learn::nouns(&task(t)))
                .unwrap_or_default();
            let sent = vec![Sent { line: l, avoid }];
            let material = examples::material(&sent);
            let check: Check = Box::new(move |v| {
                serde_json::from_value::<examples::Answer>(v.clone())
                    .map_err(|_| "Answer with lines: one for each line given.".to_string())?
                    .check(&sent)
            });
            (jobs::MOMENTS, material, check, None)
        }
        "character" => {
            let file = text(case, "file");
            let material = character::compile_material(&file);
            let check: Check = Box::new(move |v| {
                serde_json::from_value::<CompileAnswer>(v.clone())
                    .map_err(|_| "Answer with core and keys, in the shape given.".to_string())?
                    .check(&file)
            });
            (jobs::CHARACTER, material, check, None)
        }
        "twin" => {
            let t = task(&text(case, "task"));
            let material = jobs::twin_material(&t);
            let check: Check = Box::new(move |v| {
                let twin: Twin = serde_json::from_value(v.clone()).map_err(|_| {
                    "Answer with title, situation, people and files, in the shape given."
                        .to_string()
                })?;
                kelve_core::tries::check_twin(&t, &twin)
            });
            (jobs::TWIN, material, check, None)
        }
        "alone" => {
            let mut t = task(&text(case, "task"));
            if let Some(n) = case["twin"].as_u64() {
                t = twin_task(&t, usize::try_from(n).unwrap());
            }
            let material = jobs::alone_material(
                &t,
                &text(case, "name"),
                &if case["have"].is_array() {
                    lines_of(&case["have"])
                        .into_iter()
                        .map(|l| l.sentence)
                        .collect()
                } else {
                    texts(case, "lines")
                },
                &text(case, "character"),
            );
            let check: Check = Box::new(move |v| {
                serde_json::from_value::<Alone>(v.clone())
                    .map_err(|_| "Answer with flow: the flow, as text.".to_string())?
                    .check(&t)
            });
            (jobs::ALONE, material, check, None)
        }
        "look" => {
            let material = character::look_material(&text(case, "description"));
            let check: Check = Box::new(|v| {
                serde_json::from_value::<Look>(v.clone())
                    .map_err(|_| "Answer with rows, colours, eyeRow and eyeColumns.".to_string())?
                    .check()
            });
            (jobs::LOOK, material, check, None)
        }
        other => panic!("no job {other}"),
    }
}

/// The prompt as a real model gets it: the system prompt, the one message
/// (with why, for a retry), and the shape the provider holds it to.
fn prompt(name: &str, material: &Value, retry: Option<&str>) -> String {
    let i = jobs::get(name).unwrap();
    let system = kelve_core::model::system(&i.text);
    let user = kelve_core::model::user(&i.id(), &kelve_core::redact::redact_value(material), retry);
    let schema = serde_json::to_string_pretty(&jobs::schema(name)).unwrap();
    format!(
        "# System prompt\n\n{system}\n\n# The one message\n\n{user}\n\n# The shape the answer is held to (JSON Schema)\n\n{schema}\n"
    )
}

/// Checks an answer file: what's written beside it, and whether it fit.
fn check_answer(
    path: &Path,
    check: &Check,
    shown: Option<&dyn Fn(&Value) -> String>,
) -> (bool, String) {
    let raw = std::fs::read_to_string(path).unwrap();
    let (fit, mut out) = match serde_json::from_str::<Value>(raw.trim()) {
        Ok(v) if v.is_object() => match check(&v) {
            Ok(()) => (true, "ok".to_string()),
            Err(why) => (false, format!("FAILS: {why}")),
        },
        _ => (
            false,
            "FAILS: The answer must be one JSON object, in the shape the job gives.".to_string(),
        ),
    };
    if let (Some(f), Ok(v)) = (shown, serde_json::from_str::<Value>(raw.trim())) {
        out.push_str("\n\n");
        out.push_str(&f(&v));
    }
    (fit, out)
}

#[test]
#[ignore = "by hand: KELVE_BY_HAND=<folder>"]
fn prompts_and_answers() {
    let dir = PathBuf::from(std::env::var("KELVE_BY_HAND").expect("set KELVE_BY_HAND"));
    std::fs::create_dir_all(dir.join("prompts")).unwrap();
    let mut cases: Vec<PathBuf> = std::fs::read_dir(dir.join("cases"))
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    cases.sort();
    for path in cases {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let case: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let (job, material, check, shown) = job(&case);
        std::fs::write(
            dir.join("prompts").join(format!("{name}.md")),
            prompt(job, &material, None),
        )
        .unwrap();
        let answers = dir.join("answers").join(&name);
        let Ok(entries) = std::fs::read_dir(&answers) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        files.sort();
        for a in files {
            let who = a.file_stem().unwrap().to_string_lossy().to_string();
            let (fit, said) = check_answer(&a, &check, shown.as_deref());
            std::fs::write(answers.join(format!("{who}.check.txt")), &said).unwrap();
            println!("{name} {who}: {}", if fit { "ok" } else { "fails" });
            if !fit && !who.ends_with(".retry") {
                let why = said
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .trim_start_matches("FAILS: ")
                    .to_string();
                std::fs::write(
                    dir.join("prompts").join(format!("{name}.{who}.retry.md")),
                    prompt(job, &material, Some(&why)),
                )
                .unwrap();
            }
        }
    }
}

/// Matching on what a real model wrote: the lines in `persona-lines.json`
/// (each `id` a `moments-<id>` case), with the examples each of `who`
/// wrote for them in `answers/moments-<id>/<who>.json`, kept and floored
/// as kelve keeps them (`server::matching`), against the labelled moments
/// in `match-tests.json` (`{ text, applies: [ids], kind: "pos" | "none" }`).
#[test]
#[ignore = "by hand: KELVE_BY_HAND=<folder>"]
fn matching_on_answers() {
    use kelve_core::embed::{self, Vector};
    use kelve_core::matching::{self, Matchable};

    let dir = PathBuf::from(std::env::var("KELVE_BY_HAND").expect("set KELVE_BY_HAND"));
    let read = |p: PathBuf| -> Value {
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    };
    let lines = read(dir.join("persona-lines.json"));
    let tests = read(dir.join("match-tests.json"));
    let ordinary: Vec<&str> = kelve_server::content::get()
        .ordinary
        .iter()
        .map(|o| o.text.as_str())
        .collect();
    let bank: Vec<Vector> = ordinary.iter().map(|t| embed::embed(t)).collect();
    let bank_moments: Vec<Vec<Vector>> = ordinary.iter().map(|t| matching::moment(t)).collect();
    for who in ["haiku", "sonnet", "opus"] {
        let mut owners = Vec::new();
        for l in lines.as_array().unwrap() {
            let id = l["id"].as_i64().unwrap();
            let path = dir
                .join("answers")
                .join(format!("moments-{id}"))
                .join(format!("{who}.json"));
            let Ok(raw) = std::fs::read_to_string(path) else {
                continue;
            };
            let a: Value = serde_json::from_str(&raw).unwrap();
            let a = &a["lines"][0];
            let fires: Vec<String> = a["fires"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| text(f, "text"))
                .collect();
            let mut vectors: Vec<Vector> = fires.iter().map(|f| embed::embed(f)).collect();
            vectors.extend(texts(a, "situations").iter().map(|s| embed::embed(s)));
            let own: Vec<Vec<Vector>> = fires.iter().map(|f| matching::moment(f)).collect();
            let mut against: Vec<Vec<Vector>> = a["not"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| matching::moment(&text(n, "text")))
                .collect();
            against.extend(bank_moments.iter().cloned());
            let floor = matching::floor(&vectors, &own, &against);
            owners.push(Matchable {
                owner: id,
                examples: vectors,
                floor,
            });
        }
        if owners.is_empty() {
            continue;
        }
        let (mut positive, mut top_two, mut found, mut none, mut alarms) = (0, 0, 0, 0, 0);
        let (mut given, mut right) = (0, 0);
        let mut missed = Vec::new();
        for t in tests.as_array().unwrap() {
            let applies: Vec<i64> = t["applies"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_i64)
                .collect();
            let m = matching::moment(&text(t, "text"));
            let here = matching::find(&m, &owners, &bank);
            given += here.len();
            right += here.iter().filter(|f| applies.contains(&f.owner)).count();
            if applies.is_empty() {
                none += 1;
                if !here.is_empty() {
                    alarms += 1;
                    missed.push(format!(
                        "  alarm {:?} -> {:?}",
                        text(t, "text"),
                        here.iter().map(|f| (f.owner, f.score)).collect::<Vec<_>>()
                    ));
                }
                continue;
            }
            positive += 1;
            let mut ranked: Vec<(f32, i64)> = owners
                .iter()
                .map(|o| (matching::score(&m, &o.examples), o.owner))
                .collect();
            ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
            let in_two = ranked.iter().take(2).any(|(_, id)| applies.contains(id));
            top_two += usize::from(in_two);
            let hit = here.iter().any(|f| applies.contains(&f.owner));
            found += usize::from(hit);
            if !hit {
                missed.push(format!(
                    "  missed {:?} {applies:?}: top {:?}, given {:?}",
                    text(t, "text"),
                    ranked
                        .iter()
                        .take(2)
                        .map(|(s, id)| (*id, *s))
                        .collect::<Vec<_>>(),
                    here.iter().map(|f| f.owner).collect::<Vec<_>>()
                ));
            }
        }
        let share = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
        let floors: Vec<String> = owners
            .iter()
            .map(|o| format!("{}:{:.2}", o.owner, o.floor))
            .collect();
        println!(
            "{who}: {} lines, floors {}; top two {:.1}% ({top_two}/{positive}), found {:.1}% ({found}/{positive}), false alarms {:.1}% ({alarms}/{none}), right {:.1}% ({right}/{given})",
            owners.len(),
            floors.join(" "),
            share(top_two, positive),
            share(found, positive),
            share(alarms, none),
            share(right, given),
        );
        for m in missed {
            println!("{m}");
        }
    }
}

/// What kelve gives at each moment of a made-up session, as the hook
/// would (`core::persona::stage`): the persona's lines in
/// `persona-lines.json` with the examples `answers/moments-<id>/opus.json`
/// wrote, the character's file `character.flow` compiled as
/// `answers/character/<KELVE_COMPILED or sonnet>.json` has it, and the
/// moments in `char-moments.json` (`{ id, when: start | prompt | tool |
/// end, moments, text, claimed }`), in order. Written to `given.json`.
#[test]
#[ignore = "by hand: KELVE_BY_HAND=<folder>"]
fn giving_at_moments() {
    use kelve_core::character::{Compiled, KEYS_AT, Spoken};
    use kelve_core::embed::{self, Vector};
    use kelve_core::matching::{self, Matchable, Owner};
    use kelve_core::persona::{self, Evidence, Now, Past, Turn, When};

    let dir = PathBuf::from(std::env::var("KELVE_BY_HAND").expect("set KELVE_BY_HAND"));
    let read = |p: PathBuf| -> Value {
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    };
    let file = std::fs::read_to_string(dir.join("character.flow")).unwrap();
    let who = std::env::var("KELVE_COMPILED").unwrap_or_else(|_| "sonnet".into());
    let answer: CompileAnswer = serde_json::from_value(read(
        dir.join("answers/character").join(format!("{who}.json")),
    ))
    .unwrap();
    assert_eq!(answer.check(&file), Ok(()));
    let compiled: Compiled = answer.compiled(&file);
    let spoken = Spoken::of("Pip", &file, Some(&compiled), &[]);

    let ordinary: Vec<&str> = kelve_server::content::get()
        .ordinary
        .iter()
        .map(|o| o.text.as_str())
        .collect();
    let bank: Vec<Vector> = ordinary.iter().map(|t| embed::embed(t)).collect();
    let bank_moments: Vec<Vec<Vector>> = ordinary.iter().map(|t| matching::moment(t)).collect();
    let owner = |o: Owner, fires: &[String], not: &[String], more: &[String]| {
        let mut vectors: Vec<Vector> = fires.iter().map(|f| embed::embed(f)).collect();
        vectors.extend(more.iter().map(|s| embed::embed(s)));
        let own: Vec<Vec<Vector>> = fires.iter().map(|f| matching::moment(f)).collect();
        let mut against: Vec<Vec<Vector>> = not.iter().map(|n| matching::moment(n)).collect();
        against.extend(bank_moments.iter().cloned());
        let floor = matching::floor(&vectors, &own, &against);
        Matchable {
            owner: o,
            examples: vectors,
            floor,
        }
    };
    let voiced = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|a| a.iter().map(|x| text(x, "text")).collect())
            .unwrap_or_default()
    };
    let lines: Vec<Line> = lines_of(&read(dir.join("persona-lines.json")));
    let mut owners = Vec::new();
    for l in &lines {
        let a = read(
            dir.join("answers")
                .join(format!("moments-{}", l.id))
                .join("opus.json"),
        );
        let a = &a["lines"][0];
        owners.push(owner(
            Owner::Line(l.id),
            &voiced(&a["fires"]),
            &voiced(&a["not"]),
            &texts(a, "situations"),
        ));
    }
    for k in &answer.keys {
        if let Some(at) = character::key_at(&k.key).filter(|at| at.by_words) {
            let fires: Vec<String> = k.fires.iter().map(|f| f.text.clone()).collect();
            let not: Vec<String> = k.not.iter().map(|f| f.text.clone()).collect();
            owners.push(owner(Owner::Character(at.key.into()), &fires, &not, &[]));
        }
    }
    assert!(KEYS_AT.iter().any(|k| k.by_words));

    let moments = read(dir.join("char-moments.json"));
    let mut past = Past::default();
    let mut out = Vec::new();
    for m in moments.as_array().unwrap() {
        let at: Vec<Moment> = texts(m, "moments")
            .iter()
            .filter_map(|x| Moment::parse(x))
            .collect();
        let words = text(m, "text");
        // As the server finds them: two lines at most, and one key.
        let found: Vec<_> = if words.is_empty() {
            Vec::new()
        } else {
            let (mut n_lines, mut n_keys) = (0, 0);
            matching::ranked(&matching::moment(&words), &owners, &bank)
                .into_iter()
                .filter(|f| match f.owner {
                    Owner::Line(_) => {
                        n_lines += 1;
                        n_lines <= 2
                    }
                    Owner::Character(_) => {
                        n_keys += 1;
                        n_keys <= 1
                    }
                })
                .collect()
        };
        // About to say it's done, with changes checked: what's given is
        // the lines and the character, not what the session shows.
        let evidence = Evidence {
            edited: true,
            changed: Vec::new(),
            checked: true,
            claim: false,
        };
        let when = match m["when"].as_str().unwrap_or_default() {
            "start" => When::Start,
            "prompt" => {
                past.turn = Turn::default();
                When::Prompt
            }
            // Each hand-back here ends a turn of its own.
            "end" => {
                past.turn = Turn::default();
                When::End
            }
            _ => When::Tool,
        };
        let now = Now {
            moments: &at,
            text: (!words.is_empty()).then_some(words.as_str()),
            found: &found,
            claimed: m["claimed"].as_bool().unwrap_or(false),
            evidence: (when == When::End).then_some(&evidence),
            ..Now::new(when, "/work")
        };
        let (said, gave) = persona::stage(&now, &lines, &spoken, &past, true);
        past.keep(&gave, None);
        past.calls += 5;
        past.turn.calls += 5;
        out.push(serde_json::json!({
            "id": m["id"],
            "given": said,
            "found": found.iter().map(|f| format!("{} {:.2}", f.owner, f.score)).collect::<Vec<_>>(),
        }));
    }
    std::fs::write(
        dir.join("given.json"),
        serde_json::to_string_pretty(&out).unwrap(),
    )
    .unwrap();
}
