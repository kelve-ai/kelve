//! `kelve job`, `kelve job done`, `kelve job aside` and `kelve kept`: kelve's
//! work, for an agent that can't speak MCP, as JSON on the command line. And
//! `kelve wait`, which keeps kelve's jobs session: the one session of their
//! own agent the person started to do kelve's jobs (`/kelve-jobs`, or "Do
//! kelve's jobs as they come"). It ends when some are waiting, or within
//! minutes with none, so it fits any agent's shell, and is run again.

use std::io::Read;
use std::time::Duration;

use anyhow::Context;
use serde_json::{Value, json};

use crate::client::Kelve;

/// What `kelve job` chose: the next for one thing handed over, by its
/// number; only one kind; or one job, by its number.
#[derive(Debug, Default, Clone)]
pub struct Chosen {
    pub only: Option<i64>,
    pub kind: Option<String>,
    pub job: Option<i64>,
}

/// `kelve job`: prints the next job as JSON, or nothing when there's none;
/// with `--for`, the next for that one thing handed over, or nothing while
/// kelve is still preparing its next part; with `--kind` or `--job`, the
/// next of that kind, or that one.
pub async fn next(agent: &str, model: Option<&str>, chosen: &Chosen) -> anyhow::Result<()> {
    crate::open::started().await?;
    let kelve = Kelve::new(Duration::from_secs(120))?;
    let only = chosen.only;
    let job = kelve
        .send(kelve.post("/api/agent/next").json(
            &json!({ "agent": agent, "model": model, "path": crate::hook::here(), "for": only, "kind": chosen.kind, "choose": chosen.job, "saysPreparing": true }),
        ))
        .await?;
    if job["preparing"] == true {
        anstream::eprintln!(
            "kelve is still preparing the next part of that: run kelve job --for {} again.",
            only.unwrap_or_default()
        );
        return Ok(());
    }
    if job.is_null() {
        anstream::eprintln!("There's no more of kelve's work.");
        return Ok(());
    }
    anstream::println!("{}", serde_json::to_string_pretty(&job)?);
    Ok(())
}

/// `kelve job done <job>`: hands in the answer on standard input, and
/// prints what became of it, with the next job when it was taken.
pub async fn done(
    job: i64,
    agent: &str,
    model: Option<&str>,
    only: Option<i64>,
) -> anyhow::Result<()> {
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .context("kelve couldn't read the answer from standard input.")?;
    let answer: Value = serde_json::from_str(&text)
        .context("The answer isn't JSON. Give it on standard input, in the job's answerShape.")?;
    let kelve = Kelve::new(Duration::from_secs(120))?;
    let got = kelve
        .send(kelve.post("/api/agent/answer").json(&json!({
            "job": job, "answer": answer, "agent": agent, "model": model, "path": crate::hook::here(), "for": only,
        })))
        .await?;
    anstream::println!("{}", serde_json::to_string_pretty(&got)?);
    if got["taken"] != "yes" {
        anyhow::bail!(
            "Not taken: {} Hand it in again, fixed.",
            got["why"].as_str().unwrap_or_default()
        );
    }
    Ok(())
}

/// `kelve job aside <job> <why>`: sets a job aside, as one the agent can't
/// do properly, saying why. It waits for another agent.
pub async fn aside(job: i64, why: &str, agent: &str, model: Option<&str>) -> anyhow::Result<()> {
    let kelve = Kelve::new(Duration::from_secs(30))?;
    kelve
        .send(kelve.post("/api/agent/aside").json(&json!({
            "job": job, "why": why, "agent": agent, "model": model, "path": crate::hook::here(),
        })))
        .await?;
    anstream::println!("Set aside. It waits for another agent.");
    Ok(())
}

/// `kelve kept`: what's kept for the agent, the most wanted first.
pub async fn kept() -> anyhow::Result<()> {
    let kelve = Kelve::new(Duration::from_secs(10))?;
    let kept = kelve.send(kelve.get("/api/agent/kept")).await?;
    match kept.as_array() {
        Some(kept) if !kept.is_empty() => {
            for k in kept {
                anstream::println!("{}  {}", k["id"], k["about"].as_str().unwrap_or_default());
            }
        }
        _ => anstream::println!("Nothing's kept for your agent."),
    }
    Ok(())
}

/// How often `kelve wait` asks kelve whether jobs are waiting: a local call
/// that costs nothing, and soon enough for someone who asked in the browser.
const EVERY: Duration = Duration::from_secs(2);

/// How long `kelve wait` keeps asking while kelve doesn't answer, as it
/// restarts on a new version, before it says what's wrong.
const UNANSWERED: Duration = Duration::from_secs(60);

/// What `kelve wait` says when jobs are waiting: the whole way to do them,
/// as the jobs session reads it each time it wakes.
pub fn waiting_line(n: i64) -> String {
    let (waiting, them, each) = if n == 1 {
        ("1 of kelve's jobs is waiting".to_string(), "it", "it")
    } else {
        (format!("{n} of kelve's jobs are waiting"), "them", "each")
    };
    format!(
        "{waiting}. Take {them} one at a time with next_job, giving asTheyCome: true, in a subagent where you have them; do {each} as it says; hand it in with hand_in, giving more: false. Set aside one you can't do properly with set_aside, saying why. Tell the person in one line what was done, starting \"Did kelve's job:\", then run kelve wait again."
    )
}

/// What `kelve wait` says when a newer jobs session took this one's place.
pub const ANOTHER: &str = "Another session is kelve's jobs session now, so this one needn't be. Stop here, and tell the person so in a line.";

/// What `kelve wait` says when none came in time.
pub const NOTHING_YET: &str = "Nothing yet. Run kelve wait again.";

/// How long `kelve wait` waits by default: a little under the time the
/// agents' shells give a command, so it ends with an answer, not cut off.
pub const MINUTES: u64 = 8;

/// Who's waiting: the agent, as it names itself, the model it runs on, and
/// its session, where it has one to give.
#[derive(Debug, Default, Clone)]
pub struct Waiter {
    pub agent: String,
    pub model: Option<String>,
    pub session: Option<String>,
}

/// `kelve wait`: waits until at least one of kelve's jobs is waiting for
/// kelve's jobs session, and says how many and what to do; or, when none
/// came within `minutes`, says to run it again. The session that runs it is
/// kelve's jobs session, the newest taking the place of any before it.
pub async fn wait(minutes: u64, who: &Waiter) -> anyhow::Result<()> {
    crate::open::started().await?;
    let kelve = Kelve::new(Duration::from_secs(10))?;
    let until = tokio::time::Instant::now() + Duration::from_secs(minutes.max(1) * 60);
    let folder = crate::hook::here();
    let mut query = vec![("agent", who.agent.clone()), ("folder", folder)];
    if let Some(m) = &who.model {
        query.push(("model", m.clone()));
    }
    if let Some(s) = &who.session {
        query.push(("session", s.clone()));
    }
    // kelve may stop answering for a while, as it restarts on a new
    // version: only when it hasn't answered for a minute is that said.
    let mut answered = tokio::time::Instant::now();
    loop {
        match kelve
            .send(kelve.get("/api/agent/waiting").query(&query))
            .await
        {
            Ok(v) => {
                answered = tokio::time::Instant::now();
                if v["another"] == true {
                    anstream::println!("{ANOTHER}");
                    return Ok(());
                }
                let n = v["waiting"].as_i64().unwrap_or_default();
                if n > 0 {
                    anstream::println!("{}", waiting_line(n));
                    return Ok(());
                }
            }
            Err(e) if answered.elapsed() >= UNANSWERED => return Err(e),
            Err(_) => {}
        }
        if tokio::time::Instant::now() + EVERY >= until {
            anstream::println!("{NOTHING_YET}");
            return Ok(());
        }
        tokio::time::sleep(EVERY).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_jobs_session_is_told_the_whole_way_each_time_it_wakes() {
        let one = waiting_line(1);
        assert!(
            one.starts_with("1 of kelve's jobs is waiting. Take it one at a time"),
            "{one}"
        );
        let three = waiting_line(3);
        assert!(
            three.starts_with("3 of kelve's jobs are waiting. Take them"),
            "{three}"
        );
        for line in [one, three] {
            assert!(line.contains("next_job, giving asTheyCome: true"));
            assert!(line.contains("hand_in, giving more: false"));
            assert!(line.contains("set_aside"));
            assert!(line.ends_with("run kelve wait again."));
        }
        assert_eq!(NOTHING_YET, "Nothing yet. Run kelve wait again.");
        // It ends before the agents' shells cut it off.
        const { assert!(MINUTES < 10) };
    }

    #[test]
    fn the_words_for_a_jobs_session_are_the_same_in_the_app_the_help_and_the_tools() {
        use clap::CommandFactory;
        let words = "Do kelve's jobs as they come";
        let app = include_str!("../../../web/src/agentNow.ts").replace('’', "'");
        assert!(app.contains(&format!("'{words}.'")), "web/src/agentNow.ts");
        let help = crate::Cli::command()
            .find_subcommand("wait")
            .and_then(|c| c.get_long_about().map(ToString::to_string))
            .unwrap_or_default();
        let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(help.contains(words), "{help}");
        assert!(crate::mcp::instructions("claude-code").contains(words));
    }
}
