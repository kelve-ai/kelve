//! `kelve mcp`: kelve for the person's own coding agent, over MCP on
//! standard input and output. The agent starts it, as it starts any MCP
//! server. It tells the agent, as it connects, what kelve's lines are and
//! when to ask for them (`instructions`), and has one tool, `ask_kelve`:
//! what the person would want here, from their lines. It reads kelve's
//! store itself, so it needs nothing else running.

use anyhow::Context;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// The versions of MCP this speaks, newest first.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// kelve's one tool.
const ASK: &str = "ask_kelve";

/// What the agent is told of kelve when it connects: what the lines are
/// and whose, when to ask for them, and how the person opens kelve. The
/// first paragraph stands alone, for an agent that keeps only the start.
pub fn instructions() -> String {
    format!(
        "kelve gives you the lines of the person you're working for: how they want their work done, which they taught it themselves. Each is theirs: where one applies, do as it says, unless what they've just asked says otherwise. Where kelve's hook runs, their lines come as you work, at the moments they apply; you can also ask for them with {ASK}, saying in a sentence what you face.\n\n\
         Ask kelve when you're choosing between ways to do something, when you aren't sure what they meant, when you've found something beside the job, and before you say it's done. On a short step where what to do next follows from what a tool just told you, there's no need. When it says they haven't taught kelve anything about it, go on as you judge best.\n\n\
         When they ask to open kelve, run `kelve` in a shell; to see this session in kelve, run `kelve log`. Each opens kelve in their browser."
    )
}

/// kelve's one tool, as the agent lists it: loaded up front where the
/// agent defers tools behind a search (`anthropic/alwaysLoad`), and its
/// description led by what it's for, which is what such a search reads.
fn tools() -> Value {
    json!({ "tools": [{
        "name": ASK,
        "title": "Ask kelve",
        "description": "What the person you're working for would want here: their own lines for what you face, or that they have none. Ask when you're choosing between ways to do something, aren't sure what they meant, have found something beside the job, or are about to say it's done.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "facing": {
                    "type": "string",
                    "description": "What you face now, in a sentence.",
                },
            },
            "required": ["facing"],
        },
        "annotations": { "readOnlyHint": true, "openWorldHint": false },
        "_meta": { "anthropic/alwaysLoad": true },
    }] })
}

/// Runs kelve's MCP server on standard input and output until the agent
/// closes it.
pub async fn serve() -> anyhow::Result<()> {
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
            "initialize" => Ok(initialize(&message["params"])),
            "tools/call" => call(&message["params"]).await,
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

/// The answer to `initialize`: what kelve is and speaks, in the client's
/// version of MCP when kelve speaks it.
fn initialize(params: &Value) -> Value {
    let asked = params["protocolVersion"].as_str().unwrap_or_default();
    let version = VERSIONS
        .iter()
        .find(|v| **v == asked)
        .copied()
        .unwrap_or(VERSIONS[1]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "kelve", "version": env!("CARGO_PKG_VERSION") },
        "instructions": instructions(),
    })
}

/// The answer to a method that needs nothing of kelve's store, or None for
/// one that isn't that.
fn plain(method: &str) -> Option<Result<Value, (i64, &'static str)>> {
    match method {
        "ping" => Some(Ok(json!({}))),
        "tools/list" => Some(Ok(tools())),
        _ => None,
    }
}

/// A call to kelve's tool: the person's lines for what the agent faces,
/// from kelve's store. When the store can't be read, the agent is told to
/// go on.
async fn call(params: &Value) -> Result<Value, (i64, &'static str)> {
    if params["name"].as_str() != Some(ASK) {
        return Err((-32602, "kelve has one tool, ask_kelve."));
    }
    let facing = params["arguments"]["facing"].as_str().unwrap_or_default();
    if facing.trim().is_empty() {
        return Ok(said(
            "Say in a sentence what you face, and kelve gives what they'd want.",
            true,
        ));
    }
    let facing = kelve_core::text::clip(&kelve_core::redact::redact(facing), 2_000);
    let path = kelve_server::config::store_path(&kelve_server::config::data_dir());
    let answer = async {
        let pool = kelve_store::open_for_agent(&path).await?;
        let mut conn = pool.acquire().await?;
        let text = kelve_server::persona::ask(&mut conn, &facing).await;
        drop(conn);
        pool.close().await;
        text
    };
    Ok(match answer.await {
        Ok(text) => said(&text, false),
        Err(e) => {
            tracing::warn!(error = %e, "kelve couldn't read the person's lines for its MCP tool");
            said(
                "kelve couldn't read their lines just now. Go on as you judge best.",
                true,
            )
        }
    })
}

/// A tool's answer: its text, and whether it's an error.
fn said(text: &str, error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": error })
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
    fn an_agent_is_answered_in_its_own_version() {
        let said = initialize(&json!({
            "protocolVersion": "2025-03-26",
            "clientInfo": { "name": "claude-code", "version": "2.1" },
        }));
        assert_eq!(said["protocolVersion"], "2025-03-26");
        assert_eq!(said["serverInfo"]["name"], "kelve");
        // A version kelve doesn't speak gets one it does.
        let said = initialize(&json!({ "protocolVersion": "1999-01-01" }));
        assert!(VERSIONS.contains(&said["protocolVersion"].as_str().unwrap_or_default()));
        assert!(matches!(plain("ping"), Some(Ok(_))));
        assert!(plain("tools/call").is_none());
    }

    #[test]
    fn its_one_tool_is_loaded_up_front_and_led_by_its_use() {
        let Some(Ok(listed)) = plain("tools/list") else {
            panic!("tools/list answers");
        };
        let tools = listed["tools"].as_array().cloned().unwrap_or_default();
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0]["name"], ASK);
        assert_eq!(tools[0]["_meta"]["anthropic/alwaysLoad"], true);
        assert!(
            tools[0]["description"]
                .as_str()
                .unwrap_or_default()
                .starts_with("What the person you're working for would want here")
        );
    }

    #[test]
    fn the_agent_is_told_whose_the_lines_are_when_to_ask_and_how_to_open_kelve() {
        let said = instructions();
        assert!(said.chars().count() < 4_096, "{}", said.chars().count());
        let first: String = said.chars().take(512).collect();
        let lead = said.split("\n\n").next().unwrap_or_default();
        assert!(first.starts_with(lead), "the first paragraph fits in 512");
        for has in [
            "the person you're working for",
            "unless what they've just asked says otherwise",
            ASK,
            "choosing between ways",
            "aren't sure what they meant",
            "beside the job",
            "before you say it's done",
            "`kelve`",
            "`kelve log`",
        ] {
            assert!(said.contains(has), "instructions lack {has}");
        }
        for gone in [
            "hand_over",
            "next_job",
            "hand_in",
            "debrief",
            "skill",
            "kelve-jobs",
            "kelve wait",
            "rules",
        ] {
            assert!(
                !said.to_lowercase().contains(gone),
                "instructions say {gone}"
            );
        }
    }
}
