//! `kelve check prepare` and `kelve check collect`: a check's runs, for any
//! agent with a shell. kelve prepares each run in its own folder and prints
//! its spec (`kelve.run/1`); the agent starts each headless with the spec's
//! command, writes how its build and tests went to the spec's guards file,
//! and `collect` hands the job in. kelve reads each run's change and
//! transcript itself.

use std::time::Duration;

use serde_json::{Value, json};

use crate::client::Kelve;

/// A run's specs take long to prepare for a big project: it's copied.
const PREPARING: Duration = Duration::from_secs(600);

/// The job's runs' specs: each made afresh, or, `collecting`, read as they
/// are.
async fn specs(job: i64, run_as: &str, collecting: bool) -> anyhow::Result<Vec<Value>> {
    crate::open::started().await?;
    let kelve = Kelve::new(PREPARING)?;
    let got = kelve
        .send(kelve.post("/api/agent/check/prepare").json(&json!({
            "job": job, "runAs": run_as, "agent": run_as, "path": crate::hook::here(), "collect": collecting,
        })))
        .await?;
    Ok(got["runs"].as_array().cloned().unwrap_or_default())
}

/// `kelve check prepare <job> --agent <name>`: prepares the job's runs,
/// each from nothing, and prints their specs as JSON, one a line.
pub async fn prepare(job: i64, run_as: &str) -> anyhow::Result<()> {
    for spec in specs(job, run_as, false).await? {
        anstream::println!("{}", serde_json::to_string(&spec)?);
    }
    Ok(())
}

/// What a run's guards file says, as the answer takes it: `none` when it's
/// not there or says something else.
fn guard(guards: &Value, key: &str) -> &'static str {
    match guards.get(key).and_then(Value::as_str) {
        Some("passed") => "passed",
        Some("failed") => "failed",
        _ => "none",
    }
}

/// The answer for a job's runs, from what's in their folders: a run
/// finished when its transcript is there.
pub fn answer(specs: &[Value]) -> Value {
    let runs: Vec<Value> = specs
        .iter()
        .map(|s| {
            let out = &s["outputs"];
            let read = |k: &str| {
                out[k]
                    .as_str()
                    .and_then(|p| std::fs::read_to_string(p).ok())
            };
            let guards: Value = read("guards")
                .and_then(|g| serde_json::from_str(&g).ok())
                .unwrap_or(Value::Null);
            json!({
                "run": s["run"],
                "finished": read("transcript").is_some_and(|t| !t.trim().is_empty()),
                "build": guard(&guards, "build"),
                "tests": guard(&guards, "tests"),
            })
        })
        .collect();
    json!({ "runs": runs })
}

/// `kelve check collect <job>`: hands in the job's runs as their folders
/// stand.
pub async fn collect(job: i64, run_as: &str) -> anyhow::Result<()> {
    let specs = specs(job, run_as, true).await?;
    let answer = answer(&specs);
    let kelve = Kelve::new(Duration::from_secs(120))?;
    let got = kelve
        .send(kelve.post("/api/agent/answer").json(&json!({
            "job": job, "answer": answer, "agent": run_as, "path": crate::hook::here(),
        })))
        .await?;
    if got["taken"] != "yes" {
        anyhow::bail!("Not taken: {}", got["why"].as_str().unwrap_or_default());
    }
    anstream::println!("Handed in. kelve reads each run's change and transcript itself.");
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn collect_reads_each_runs_guards_and_whether_it_finished() {
        let dir = std::env::temp_dir().join(format!("kelve-collect-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let t = dir.join("transcript.jsonl");
        let g = dir.join("guards.json");
        std::fs::write(&t, "{\"type\":\"result\"}\n").unwrap();
        std::fs::write(&g, "{\"build\":\"passed\",\"tests\":\"failed\"}").unwrap();
        let specs = vec![
            json!({ "run": "r-1", "outputs": { "transcript": t, "guards": g } }),
            json!({ "run": "r-2", "outputs": { "transcript": dir.join("none"), "guards": dir.join("none") } }),
        ];
        assert_eq!(
            answer(&specs),
            json!({ "runs": [
                { "run": "r-1", "finished": true, "build": "passed", "tests": "failed" },
                { "run": "r-2", "finished": false, "build": "none", "tests": "none" },
            ] })
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
