//! `kelve job`, `kelve job done` and `kelve kept`: kelve's work, for an agent
//! that can't speak MCP, as JSON on the command line. And `kelve wait`, for an
//! agent left open to do kelve's jobs as they come: it ends when there are
//! some, and a background command that ends wakes the agent, as Claude
//! Code's does, so it does them then, and costs nothing while none come.

use std::io::Read;
use std::time::Duration;

use anyhow::Context;
use serde_json::{Value, json};

use crate::client::Kelve;

/// `kelve job`: prints the next job as JSON, or nothing when there's none;
/// with `--for`, the next for that one thing opened, or nothing while kelve
/// is still preparing its next part.
pub async fn next(agent: &str, model: Option<&str>, only: Option<i64>) -> anyhow::Result<()> {
    crate::open::started().await?;
    let kelve = Kelve::new(Duration::from_secs(120))?;
    let job = kelve
        .send(kelve.post("/api/agent/next").json(
            &json!({ "agent": agent, "model": model, "path": crate::hook::here(), "for": only, "saysPreparing": true }),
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

/// What `kelve wait` says when jobs are waiting. The agent reads it as it
/// wakes, so it says the whole way to do them: each in a subagent of its
/// own, which takes one, so the agent's own conversation stays short however
/// long it's left open.
pub fn waiting_line(n: i64) -> String {
    let (waiting, start) = if n == 1 {
        ("1 of kelve's jobs is waiting".to_string(), "a subagent")
    } else {
        (
            format!("{n} of kelve's jobs are waiting"),
            "a subagent for each",
        )
    };
    format!(
        "{waiting}. Start {start}, told: take one of kelve's jobs with next_job, giving asTheyCome: true; do it as it says; hand it in with hand_in, giving more: false. When they're done, tell the person in one line what was done, starting \"Did kelve's job:\", and run kelve wait in the background again."
    )
}

/// What `kelve wait` says when another session is waiting for kelve's jobs
/// already: one at a time.
pub const ANOTHER: &str = "Another session is already doing kelve's jobs as they come, so this one needn't. Don't run kelve wait again here unless kelve or the person asks.";

/// What `kelve wait` says when none came in time.
pub fn none_line(minutes: u64) -> String {
    let within = if minutes == 60 {
        "an hour".to_string()
    } else if minutes == 1 {
        "a minute".to_string()
    } else {
        format!("{minutes} minutes")
    };
    format!("None of kelve's jobs came in {within}. Run kelve wait in the background again.")
}

/// `kelve wait`: waits until at least one of kelve's jobs is waiting for an
/// agent doing them as they come, and says how many and what to do; or, when
/// none came within `minutes`, says to run it again.
pub async fn wait(minutes: u64) -> anyhow::Result<()> {
    crate::open::started().await?;
    let kelve = Kelve::new(Duration::from_secs(10))?;
    let until = tokio::time::Instant::now() + Duration::from_secs(minutes.max(1) * 60);
    // Who's asking, so one session waits at a time: this process, and when.
    let me = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default()
    );
    // kelve may stop answering for a while, as it restarts on a new
    // version: only when it hasn't answered for a minute is that said.
    let mut answered = tokio::time::Instant::now();
    loop {
        match kelve
            .send(kelve.get(&format!("/api/agent/waiting?waiter={me}")))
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
            anstream::println!("{}", none_line(minutes.max(1)));
            return Ok(());
        }
        tokio::time::sleep(EVERY).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_is_told_the_whole_way_each_time_it_wakes() {
        let one = waiting_line(1);
        assert!(
            one.starts_with("1 of kelve's jobs is waiting. Start a subagent, told:"),
            "{one}"
        );
        let three = waiting_line(3);
        assert!(
            three.starts_with("3 of kelve's jobs are waiting. Start a subagent for each"),
            "{three}"
        );
        for line in [one, three] {
            assert!(line.contains("next_job, giving asTheyCome: true"));
            assert!(line.contains("hand_in, giving more: false"));
            assert!(line.ends_with("run kelve wait in the background again."));
        }
        assert_eq!(
            none_line(60),
            "None of kelve's jobs came in an hour. Run kelve wait in the background again."
        );
        assert!(none_line(5).contains("in 5 minutes."));
    }

    #[test]
    fn the_words_for_an_agent_left_open_are_the_same_in_the_app_and_the_help() {
        use clap::CommandFactory;
        let words = "Do kelve's jobs as they come: run `kelve wait` in the background, and each time it ends, do what it says.";
        let app = include_str!("../../../web/src/agentNow.ts").replace('’', "'");
        assert!(app.contains(words), "web/src/agentNow.ts");
        let help = crate::Cli::command()
            .find_subcommand("wait")
            .and_then(|c| c.get_long_about().map(ToString::to_string))
            .unwrap_or_default();
        let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(help.contains(words), "{help}");
    }
}
