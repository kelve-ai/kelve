//! `kelve mcp`, as the person's agent starts it: the `kelve` command as
//! built, speaking MCP on standard input and output, on a store of its own
//! in a temporary folder, with no kelve running. It tells the agent what
//! kelve's lines are, lists its one tool loaded up front, and answers
//! `ask_kelve` from the person's lines, or says there are none.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use kelve_core::line::{Line, Parts};
use serde_json::{Value, json};

struct Mcp {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Mcp {
    fn start(dir: PathBuf) -> Mcp {
        let mut child = Command::new(env!("CARGO_BIN_EXE_kelve"))
            .arg("mcp")
            .env("KELVE_DATA", dir.join("data"))
            .env("KELVE_SECRET_FILE", dir.join("secret"))
            // Nothing answers here: kelve's MCP server needs no kelve running.
            .env("KELVE_URL", "http://127.0.0.1:9")
            .env_remove("KELVE_STORE")
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Mcp {
            child,
            input,
            output,
        }
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.input, "{message}").unwrap();
        self.input.flush().unwrap();
    }

    fn ask(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelve-mcp-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn migration_line() -> Line {
    let mut l = Line::new(&Parts {
        when: "you write a database migration".into(),
        act: "make it reversible, with its down step written first".into(),
        rather: "a migration that only goes one way".into(),
        reason: "a release once couldn't be rolled back".into(),
        ..Parts::default()
    });
    l.said = vec!["down first".into()];
    l.situations = vec!["Writing a database migration".into()];
    l
}

fn text(answer: &Value) -> &str {
    answer["result"]["content"][0]["text"].as_str().unwrap()
}

#[tokio::test]
async fn ask_kelve_answers_from_the_persons_lines_with_no_kelve_running() {
    let dir = folder("ask");
    let (pool, _) = kelve_store::open_current(&dir.join("data").join("kelve.db"))
        .await
        .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    let id = kelve_store::lines::keep(&mut conn, &migration_line())
        .await
        .unwrap();
    drop(conn);
    pool.close().await;

    let mut mcp = Mcp::start(dir.clone());
    let hello = mcp.ask(
        1,
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "clientInfo": { "name": "claude-code" } }),
    );
    let said = hello["result"]["instructions"].as_str().unwrap();
    assert!(
        said.contains("ask_kelve") && said.contains("`kelve log`"),
        "{said}"
    );
    mcp.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    let tools = mcp.ask(2, "tools/list", json!({}));
    assert_eq!(tools["result"]["tools"][0]["name"], "ask_kelve");
    assert_eq!(
        tools["result"]["tools"][0]["_meta"]["anthropic/alwaysLoad"],
        true
    );

    // What it faces matches a line: the line, whole, with their reason.
    let asked = mcp.ask(
        3,
        "tools/call",
        json!({ "name": "ask_kelve", "arguments": { "facing": "I'm about to write the migration for the new invoices table." } }),
    );
    assert_eq!(asked["result"]["isError"], false);
    let answer = text(&asked);
    assert!(answer.contains("make it reversible"), "{answer}");
    assert!(
        answer.contains("Their reason: a release once couldn't be rolled back."),
        "{answer}"
    );
    // Nothing matches: it says so, and the agent goes on.
    let none = mcp.ask(
        4,
        "tools/call",
        json!({ "name": "ask_kelve", "arguments": { "facing": "Choosing a colour for the logo" } }),
    );
    assert!(text(&none).starts_with("They haven't taught kelve anything about this."));
    // Nothing said, or another tool: told what to do.
    let empty = mcp.ask(
        5,
        "tools/call",
        json!({ "name": "ask_kelve", "arguments": {} }),
    );
    assert_eq!(empty["result"]["isError"], true);
    let other = mcp.ask(6, "tools/call", json!({ "name": "open", "arguments": {} }));
    assert!(
        other["error"]["message"]
            .as_str()
            .unwrap()
            .contains("ask_kelve")
    );
    drop(mcp);

    // Each line it gave is counted as given.
    let (pool, _) = kelve_store::open_current(&dir.join("data").join("kelve.db"))
        .await
        .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    let l = kelve_store::lines::one(&mut conn, id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(l.used.given, 1);
    drop(conn);
    pool.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}
