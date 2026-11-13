//! `kelve mcp`: kelve for the person's own coding agent, over MCP on
//! standard input and output. The agent starts it, as it starts any MCP
//! server; it starts kelve in the background if it isn't running, and says
//! which agent is calling, with this computer's secret. It has no tools
//! yet: the agent is told, as it connects, what kelve's lines in its
//! context are.

use anyhow::Context;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::client::Kelve;

/// The versions of MCP this speaks, newest first.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// What the agent is told of kelve when it connects: what the lines kelve
/// gives it are.
pub fn instructions() -> String {
    "kelve keeps the rules of the person you're working with: decisions they made about how to work, theirs. They come through kelve's hook as you work, at the moments they apply: follow them unless what they've just asked says otherwise."
        .to_string()
}

/// How long a call to kelve may take.
const WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// Runs kelve's MCP server on standard input and output until the agent
/// closes it.
pub async fn serve() -> anyhow::Result<()> {
    crate::open::started().await?;
    let kelve = Kelve::new(WAIT)?;
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut out = tokio::io::stdout();
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            write(&mut out, error(Value::Null, -32700, "That isn't JSON.")).await?;
            continue;
        };
        let id = message.get("id").cloned();
        let answer = match message["method"].as_str().unwrap_or_default() {
            "initialize" => {
                let (result, name) = initialize(&message["params"]);
                hello(&kelve, name.as_deref().unwrap_or("agent")).await;
                Ok(result)
            }
            method => match plain(method) {
                Some(answer) => answer,
                None if id.is_none() => continue,
                None => Err((-32601, "kelve doesn't know that method.")),
            },
        };
        // A notification gets no answer.
        let Some(id) = id else {
            continue;
        };
        let reply = match answer {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err((code, said)) => error(id, code, said),
        };
        write(&mut out, reply).await?;
    }
    Ok(())
}

/// Tells kelve which agent is calling.
async fn hello(kelve: &Kelve, agent: &str) {
    let hello = kelve
        .send(
            kelve
                .post("/api/agent/hello")
                .json(&json!({ "agent": agent })),
        )
        .await;
    if let Err(e) = hello {
        tracing::info!(error = %e, "kelve didn't hear the agent say hello");
    }
}

/// The answer to `initialize`: what kelve is and speaks, in the client's
/// version of MCP when kelve speaks it; and the agent's name, as it gave it.
fn initialize(params: &Value) -> (Value, Option<String>) {
    let asked = params["protocolVersion"].as_str().unwrap_or_default();
    let version = VERSIONS
        .iter()
        .find(|v| **v == asked)
        .copied()
        .unwrap_or(VERSIONS[1]);
    let name = params["clientInfo"]["name"].as_str().map(str::to_string);
    (
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "kelve", "version": env!("CARGO_PKG_VERSION") },
            "instructions": instructions(),
        }),
        name,
    )
}

/// The answer to a method that needs nothing of kelve, or None for one that
/// isn't that.
fn plain(method: &str) -> Option<Result<Value, (i64, &'static str)>> {
    match method {
        "ping" => Some(Ok(json!({}))),
        "tools/list" => Some(Ok(json!({ "tools": [] }))),
        _ => None,
    }
}

fn error(id: Value, code: i64, said: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": said } })
}

async fn write(out: &mut tokio::io::Stdout, message: Value) -> anyhow::Result<()> {
    let mut line = serde_json::to_vec(&message).context("an answer that won't write")?;
    line.push(b'\n');
    out.write_all(&line).await?;
    out.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_is_answered_in_its_own_version_and_named() {
        let (said, name) = initialize(&json!({
            "protocolVersion": "2025-03-26",
            "clientInfo": { "name": "claude-code", "version": "2.1" },
        }));
        assert_eq!(said["protocolVersion"], "2025-03-26");
        assert_eq!(said["serverInfo"]["name"], "kelve");
        assert_eq!(name.as_deref(), Some("claude-code"));
        // A version kelve doesn't speak gets one it does.
        let (said, name) = initialize(&json!({ "protocolVersion": "1999-01-01" }));
        assert!(VERSIONS.contains(&said["protocolVersion"].as_str().unwrap_or_default()));
        assert_eq!(name, None);
        assert!(matches!(plain("ping"), Some(Ok(_))));
        assert_eq!(
            plain("tools/list").and_then(Result::ok),
            Some(json!({ "tools": [] }))
        );
        assert!(plain("tools/call").is_none());
    }

    #[test]
    fn the_agent_is_told_what_kelves_rules_are_and_nothing_else() {
        let said = instructions();
        assert!(said.contains("unless what they've just asked says otherwise"));
        for gone in [
            "hand_over",
            "next_job",
            "hand_in",
            "open",
            "update",
            "account",
            "debrief",
            "skill",
            "kelve-jobs",
            "kelve wait",
        ] {
            assert!(
                !said.to_lowercase().contains(gone),
                "instructions say {gone}"
            );
        }
    }
}
