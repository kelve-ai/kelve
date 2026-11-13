//! `kelve-author golden`: the recorded runs in `content/tests/runs/`, run
//! again, with what differs said plainly. `--update` records them again;
//! read what changed before committing it.

use crate::check;
use crate::disk::Disk;
use crate::report::{emit, misuse};
use kelve_core::world::{self, Course};
use serde_json::Value;
use std::process::ExitCode;

#[derive(clap::Args, Debug)]
pub struct Args {
    /// Tasks whose golden runs to check, by id; all of them when none.
    pub tasks: Vec<String>,
    /// Record them again, writing content/tests/runs/<task>.json.
    #[arg(long)]
    pub update: bool,
}

/// What differs between two runs, in a few words each.
fn differences(want: &Value, got: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for key in [
        "ending", "stop", "done", "met", "flags", "handled", "ran", "steps",
    ] {
        if want.get(key) != got.get(key) {
            out.push(format!(
                "{key}: {} → {}",
                short(want.get(key)),
                short(got.get(key))
            ));
        }
    }
    let (a, b) = (
        want.get("events").and_then(Value::as_array),
        got.get("events").and_then(Value::as_array),
    );
    if let (Some(a), Some(b)) = (a, b)
        && a != b
    {
        let i = a
            .iter()
            .zip(b)
            .position(|(x, y)| x != y)
            .unwrap_or(a.len().min(b.len()));
        out.push(format!(
            "events from {}: {} → {}",
            i + 1,
            short(a.get(i)),
            short(b.get(i))
        ));
    }
    out
}

fn short(v: Option<&Value>) -> String {
    let s = v.map_or("nothing".to_string(), Value::to_string);
    if s.chars().count() > 160 {
        format!("{}…", s.chars().take(160).collect::<String>())
    } else {
        s
    }
}

pub fn command(disk: &Disk, json: bool, a: Args) -> ExitCode {
    let content = match check::content(disk) {
        Ok(c) => c,
        Err(e) => {
            misuse(json, &e);
            return ExitCode::from(2);
        }
    };
    let mut report = Vec::new();
    let mut changed_any = false;
    for (path, bytes) in &disk.files {
        let Some(name) = path
            .strip_prefix("tests/runs/")
            .and_then(|n| n.strip_suffix(".json"))
        else {
            continue;
        };
        if !a.tasks.is_empty() && !a.tasks.iter().any(|t| t == name) {
            continue;
        }
        let Ok(mut golden) = serde_json::from_slice::<Value>(bytes) else {
            misuse(json, &format!("{} isn't JSON.", disk.shown(path)));
            return ExitCode::from(2);
        };
        let Some(t) = golden
            .get("task")
            .and_then(Value::as_str)
            .and_then(|id| content.task(id))
        else {
            continue;
        };
        let mut changes = Vec::new();
        let mut runs = 0;
        if let Some(flows) = golden.get_mut("flows").and_then(Value::as_array_mut) {
            for f in flows {
                let text = f["text"].as_str().unwrap_or_default().to_string();
                let fname = f["name"].as_str().unwrap_or_default().to_string();
                if let Some(rs) = f.get_mut("runs").and_then(Value::as_array_mut) {
                    for r in rs {
                        let Ok(course) = serde_json::from_value::<Course>(r["course"].clone())
                        else {
                            continue;
                        };
                        runs += 1;
                        let got = serde_json::to_value(world::run(t, &text, &course))
                            .unwrap_or(Value::Null);
                        if got != r["run"] {
                            changes.push(serde_json::json!({
                                "flow": fname,
                                "course": r["course"],
                                "differs": differences(&r["run"], &got),
                            }));
                            r["run"] = got;
                        }
                    }
                }
                let got = serde_json::to_value(world::whatifs(t, &text)).unwrap_or(Value::Null);
                if got != f["whatifs"] {
                    changes.push(serde_json::json!({
                        "flow": fname,
                        "course": "what-ifs",
                        "differs": [format!("{} → {}", short(Some(&f["whatifs"])), short(Some(&got)))],
                    }));
                    f["whatifs"] = got;
                }
            }
        }
        if !changes.is_empty() {
            changed_any = true;
            if a.update {
                let mut buf = Vec::new();
                let fmt = serde_json::ser::PrettyFormatter::with_indent(b" ");
                let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
                if serde::Serialize::serialize(&golden, &mut ser).is_err() {
                    misuse(json, "Couldn't write the golden runs as JSON.");
                    return ExitCode::from(2);
                }
                buf.push(b'\n');
                if let Err(e) = std::fs::write(disk.root.join(path), buf) {
                    misuse(json, &format!("Couldn't write {}: {e}.", disk.shown(path)));
                    return ExitCode::from(2);
                }
            }
        }
        report.push(serde_json::json!({
            "task": t.id,
            "file": disk.shown(path),
            "runs": runs,
            "changed": changes,
        }));
    }
    let ok = !changed_any || a.update;
    emit(
        json,
        &serde_json::json!({ "ok": ok, "updated": a.update && changed_any, "golden": report }),
        || {
            let mut out = Vec::new();
            for g in &report {
                let changed = g["changed"].as_array().map_or(0, Vec::len);
                out.push(format!(
                    "{}: {} runs, {changed} differ",
                    g["task"].as_str().unwrap_or_default(),
                    g["runs"]
                ));
                for c in g["changed"].as_array().into_iter().flatten() {
                    out.push(format!("  {} / {}", c["flow"], c["course"]));
                    for d in c["differs"].as_array().into_iter().flatten() {
                        out.push(format!("    {}", d.as_str().unwrap_or_default()));
                    }
                }
            }
            if changed_any {
                out.push(if a.update {
                    "Recorded again. Read what changed before committing it.".to_string()
                } else {
                    "Runs differ from what was recorded. If the change is meant, run again with --update and read the difference.".to_string()
                });
            }
            out.join("\n")
        },
    );
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
