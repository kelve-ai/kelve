//! `kelve mcp`: kelve's tools for the person's own coding agent, over MCP on
//! standard input and output. The agent starts it, as it starts any MCP server;
//! it starts kelve in the background if it isn't running, and speaks to it with
//! this computer's secret.
//!
//! The tools: `hand_over`, to hand work over; `next_job` and `hand_in`, to
//! take and hand in the agent's account of it; `open`, to open kelve itself;
//! and `update`, to update kelve once the person says yes. When a newer kelve is out, the end
//! of one tool's answer says so, once for each version, asked about once an
//! hour. When kelve itself was updated since these tools started, they
//! start the new binary in their place at the next call, and tell the agent
//! their list changed, so the session goes on with the new kelve and its
//! tools; where that can't be done, they say so once.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use anyhow::Context;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::client::Kelve;

/// The versions of MCP this speaks, newest first.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// What the agent is told of kelve when it connects: what kelve is, and
/// what it asks of the agent, in the order things happen.
pub fn instructions() -> String {
    "kelve shows the person you're working with what you decided in the work you hand over, and turns their corrections into rules for you. Its tools: hand_over, next_job, hand_in, open and update.

Handing your work over. When you've finished what they asked and it changed files, yours or a subagent's, hand your work over in kelve once, before you hand back to them, without being asked: hand_over, with the branch it'll merge into as base, in a worktree or not. Outside a git repository there's nothing to hand over. Give a short title and a line on what you changed and why. Not after each edit, not when you stop to ask them something, and not again for a commit, a push or a pull request: handing it over again brings the same work up to date. hand_over starts kelve if it isn't running; never start or open kelve another way.

Your account. hand_over asks for your short account of the work: write it straight away, while you remember why you did each thing. Take it with next_job, giving for: the number hand_over gave, write it as it says, then hand it in with hand_in, giving the same for. That's all kelve asks of you: kelve's own model does the rest.

The person's rules come through kelve's hook as you work: decisions they made, theirs, to follow unless what they've just asked says otherwise.

When they say \"Open kelve\", use open and nothing else. kelve shows only work handed over, never a folder or a file: when they ask to see one there, say so. Then tell them, in a sentence, what you did."
        .to_string()
}

/// How long a call to kelve may take: handing in an answer runs the work
/// it was for.
const WAIT: Duration = Duration::from_secs(120);

/// The agent's name, passed to the new binary as these tools start it in
/// their place, so it needn't be told again; and the call that was read
/// before starting it, for the new binary to answer first.
const AGENT_VAR: &str = "KELVE_MCP_AGENT";
const PENDING_VAR: &str = "KELVE_MCP_PENDING";
/// This session's name, kept as the new binary takes these tools' place.
const SESSION_VAR: &str = "KELVE_MCP_SESSION";

/// The agent's session, as kelve knows it: these tools run once for each,
/// so their process, and when it started. A job it sets aside isn't given
/// it again for a while.
static SESSION: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    std::env::var(SESSION_VAR).unwrap_or_else(|_| {
        format!(
            "mcp-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or_default()
        )
    })
});

/// Runs kelve's tools on standard input and output until the agent closes
/// them.
pub async fn serve() -> anyhow::Result<()> {
    crate::open::started().await?;
    let kelve = Kelve::new(WAIT)?;
    let started = Started::now();
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut out = tokio::io::stdout();
    let mut agent = std::env::var(AGENT_VAR).unwrap_or_else(|_| "agent".to_string());
    // Started in an older kelve's place: the call it read is answered first.
    let mut pending = std::env::var(PENDING_VAR).ok();
    if pending.is_some() {
        hello(&kelve, &agent).await;
        // The agent still has the older kelve's tools: it's told their list
        // changed, so it reads them again, with what's new in them.
        write(&mut out, list_changed()).await?;
    }
    loop {
        let line = match pending.take() {
            Some(line) => line,
            None => match lines.next_line().await? {
                Some(line) => line,
                None => break,
            },
        };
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
                agent = name.unwrap_or(agent);
                hello(&kelve, &agent).await;
                Ok(result)
            }
            "tools/call" => {
                // kelve was updated since these tools started: the new binary
                // takes their place, with this call, so the session goes on
                // with the new kelve. Where it can't, they say so once.
                if cfg!(unix)
                    && started.replaced()
                    && lines.get_ref().buffer().is_empty()
                    && let Err(e) = restart(&started.exe, &agent, &line)
                {
                    tracing::info!(error = %e, "kelve's tools couldn't start the new kelve in their place");
                }
                // kelve may have stopped since the agent started these tools:
                // started again, it's told who's calling, and the call goes on.
                if !crate::client::running(&kelve.url).await {
                    match crate::open::started().await {
                        Ok(()) => hello(&kelve, &agent).await,
                        Err(e) => {
                            let answer = said(format!("{e:#}"), true);
                            if let Some(id) = id {
                                write(
                                    &mut out,
                                    json!({ "jsonrpc": "2.0", "id": id, "result": answer }),
                                )
                                .await?;
                            }
                            continue;
                        }
                    }
                }
                let answer = call(&kelve, &agent, &message["params"]).await;
                Ok(with_news(&kelve, &message["params"], answer).await)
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

/// The binary these tools started from, and when it was last written: a
/// later time means kelve was updated since.
struct Started {
    exe: PathBuf,
    modified: Option<SystemTime>,
}

impl Started {
    fn now() -> Started {
        let exe = std::env::current_exe().unwrap_or_default();
        let modified = std::fs::metadata(&exe).and_then(|m| m.modified()).ok();
        Started { exe, modified }
    }

    /// Whether the binary at the path these tools started from has been
    /// written since: an update put a new kelve there.
    fn replaced(&self) -> bool {
        let Some(then) = self.modified else {
            return false;
        };
        std::fs::metadata(&self.exe)
            .and_then(|m| m.modified())
            .is_ok_and(|now| now != then)
    }
}

/// Starts the kelve at `exe` in this process's place, with the same
/// arguments, the agent's name and the call just read, so the agent's
/// session goes on with the new kelve. Returns only when it couldn't.
#[cfg(unix)]
fn restart(exe: &std::path::Path, agent: &str, pending: &str) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    let mut command = std::process::Command::new(exe);
    command
        .args(std::env::args_os().skip(1))
        .env(AGENT_VAR, agent)
        .env(PENDING_VAR, pending)
        .env(SESSION_VAR, SESSION.as_str());
    Err(command.exec())
}

/// On Windows a running binary can't be replaced in place: the person
/// reconnects, as `with_news` says once.
#[cfg(not(unix))]
fn restart(_exe: &std::path::Path, _agent: &str, _pending: &str) -> std::io::Result<()> {
    Err(std::io::Error::other("not on this platform"))
}

/// How often kelve is asked whether a newer one is out, from a tool call.
const NEWS_EVERY: Duration = Duration::from_secs(60 * 60);

/// When kelve was last asked about updates from here.
static NEWS_ASKED: Mutex<Option<Instant>> = Mutex::new(None);

/// Whether it's time to ask kelve about updates again: at most once an
/// hour, so a tool call costs one call to kelve, not three.
fn news_due() -> bool {
    let Ok(mut asked) = NEWS_ASKED.lock() else {
        return false;
    };
    if asked.is_some_and(|at| at.elapsed() < NEWS_EVERY) {
        return false;
    }
    *asked = Some(Instant::now());
    true
}

/// A tool's answer, with the line saying a newer kelve is out at its end,
/// the first time kelve gives it for that version, and the one saying these
/// tools are an older kelve's. Not on `update`'s own, and asked about once
/// an hour.
async fn with_news(kelve: &Kelve, params: &Value, mut answer: Value) -> Value {
    if params["name"] == "update" || !news_due() {
        return answer;
    }
    let told = kelve
        .send(kelve.post("/api/agent/update/tell"))
        .await
        .ok()
        .and_then(|t| t["line"].as_str().map(str::to_string));
    let lines: Vec<String> = [told, older(kelve).await].into_iter().flatten().collect();
    if let (false, Some(text)) = (lines.is_empty(), answer["content"][0]["text"].as_str()) {
        answer["content"][0]["text"] = json!(format!("{text}\n\n{}", lines.join("\n\n")));
    }
    answer
}

/// Whether these tools have said they're an older kelve's.
static SAID_OLDER: AtomicBool = AtomicBool::new(false);

/// The line saying kelve was updated since these tools started, so they're
/// still the older version's, its instructions too: once, since only the
/// agent restarting them, or the person reconnecting them, starts the new.
async fn older(kelve: &Kelve) -> Option<String> {
    if SAID_OLDER.load(Ordering::Relaxed) {
        return None;
    }
    let running = kelve.send(kelve.get("/api/agent/update")).await.ok()?;
    let line = older_line(running["version"].as_str()?, env!("CARGO_PKG_VERSION"))?;
    SAID_OLDER.store(true, Ordering::Relaxed);
    Some(line)
}

fn older_line(running: &str, ours: &str) -> Option<String> {
    kelve_core::update::is_newer(running, ours).then(|| {
        format!(
            "kelve was updated to {running} since its tools here started, so they're still {ours}'s. Tell the person, in a sentence, to reconnect kelve's MCP server, or restart you, for the new ones."
        )
    })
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
            // Their list changes when kelve is updated under them.
            "capabilities": { "tools": { "listChanged": true } },
            "serverInfo": { "name": "kelve", "version": env!("CARGO_PKG_VERSION") },
            "instructions": instructions(),
        }),
        name,
    )
}

/// Tells the agent kelve's tools changed, as the new binary takes the older
/// one's place: it reads them again, so an older session can give what's
/// new in them.
fn list_changed() -> Value {
    json!({ "jsonrpc": "2.0", "method": "notifications/tools/list_changed" })
}

/// The answer to a method that needs nothing of kelve, or None for one that
/// isn't that.
fn plain(method: &str) -> Option<Result<Value, (i64, &'static str)>> {
    match method {
        "ping" => Some(Ok(json!({}))),
        "tools/list" => Some(Ok(json!({ "tools": tools() }))),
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

/// The `for` the account's tools take: the work handed over, by its number.
fn for_property() -> Value {
    json!({ "type": "integer", "description": "The work you handed over, by its number, as hand_over gave it: only its account comes." })
}

/// The model the agent says it runs on, as a tool's input asks for it.
fn model_property() -> Value {
    json!({
        "type": "string",
        "description": "The model you're running on, as you'd name it: claude-opus-5-5, say. kelve keeps it with what you hand in.",
    })
}

/// What the agent says it has of kelve's instructions, as next_job and
/// hand_in ask for it: those come by version alone.
fn have_property() -> Value {
    json!({
        "type": "array",
        "items": { "type": "string" },
        "description": "The versions of kelve's instructions, and the answer shapes, you've been given in full in this conversation, as jobs name them: account@2 and shape:1a2b3c4d, say. One following one of those comes with its name alone. Leave out any you no longer have in front of you.",
    })
}

/// How long a job may be before Claude Code keeps it in a file for the
/// agent to read back, in characters: for the rare account past its usual
/// limit of 50,000, of a large change, which reading back would cost a turn.
fn job_size() -> Value {
    json!({ "anthropic/maxResultSizeChars": 100_000 })
}

/// kelve's tools, as the agent is told of them.
fn tools() -> Value {
    json!([
        {
            "name": "hand_over",
            "title": "Hand your work over in kelve",
            "description": "Hands your finished work over to the person in kelve, starting kelve if it isn't running: once, when you've finished what they asked, with the branch it'll merge into as base. It's everything on your branch since it left its base, committed or not, in a worktree or not; handing it over again brings the same work up to date. Only work in a git repository can be handed over. kelve keeps a log of what you decided in it, and asks for your short account: it says the work's number, which next_job and hand_in take as for.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "The folder you're working in, from the root." },
                    "base": { "type": "string", "description": "The branch it'll merge into, main say." },
                    "title": { "type": "string", "description": "What it is, in a few words, at most 80 characters, as a title: Retries that back off with jitter." },
                    "said": { "type": "string", "description": "One line on what you changed and why, at most 200 characters, in plain words: name any call you made, and what else you could have done." },
                    "what": {
                        "type": "string",
                        "enum": ["worktree", "change"],
                        "description": "Leave it out for your work: worktree. change: only what isn't committed, or one commit, with commit.",
                    },
                    "commit": { "type": "string", "description": "With what: change, one commit." },
                    "model": model_property(),
                },
            },
        },
        {
            "name": "next_job",
            "title": "Take your account of work you handed over",
            "description": "Takes the account kelve asks of you for work you handed over: what you decided, what else was open, and why. Give for: the number hand_over gave. Write it as it says, while you remember, then hand it in with hand_in.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "for": for_property(),
                    "have": have_property(),
                    "model": model_property(),
                },
            },
            "_meta": job_size(),
        },
        {
            "name": "hand_in",
            "title": "Hand in your account",
            "description": "Hands in your account, in the shape it gave. kelve checks it at once: one that fails comes back with what to fix, to hand in again.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "job": { "type": "integer", "description": "Its number, as next_job gave it." },
                    "answer": { "type": "object", "description": "Your account, in its answerShape." },
                    "for": for_property(),
                    "have": have_property(),
                    "model": model_property(),
                },
                "required": ["job", "answer"],
            },
            "_meta": job_size(),
        },
        {
            "name": "open",
            "title": "Open kelve",
            "description": "Opens kelve in the person's browser, at home, starting it if it isn't running: what \"Open kelve\" means. It takes nothing, and opens no folder or file: to hand work over, use hand_over.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "update",
            "title": "Update kelve",
            "description": "Updates kelve to its newest version: downloads it, checks it, puts it in place, and restarts kelve if it's running. Call it only after the person has said yes to updating kelve, never on your own. It says what it did in a sentence: tell them.",
            "inputSchema": { "type": "object", "properties": {} },
        },
    ])
}

/// What a tool call came to: text for the agent, and whether it failed.
fn said(text: impl Into<String>, failed: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }], "isError": failed })
}

/// A job, as the agent is given it: its instructions first, or only their
/// version when it says it has them; then what to do it with, and the
/// shape of the answer, or only its name when it has that too, so neither
/// is sent with every job (Nathan, 29 October: the token savings, on every
/// job).
fn job_text(job: &Value, have: &[String]) -> String {
    let version = job["version"].as_str().unwrap_or_default();
    let instructions = if have.iter().any(|h| h == version) {
        format!("Do it as the instructions for {version} say, as you were given them.")
    } else {
        format!(
            "{}\n\n(Once you have these, list {version} in have as you take jobs, and they come by version alone.)",
            job["instructions"].as_str().unwrap_or_default()
        )
    };
    let mut material = String::new();
    material_text(&job["material"], 0, &mut material);
    let shape = serde_json::to_string(&job["answerShape"]).unwrap_or_default();
    let named = shape_name(&shape);
    let shape = if have.contains(&named) {
        format!("in the shape {named}, as you were given it.")
    } else {
        format!(
            "in this shape, {named}:\n{shape}\n\n(Once you have it, list {named} in have as well, and it comes by name alone.)"
        )
    };
    let aside = match job["setAside"].as_str() {
        Some(why) => format!(" Another agent set it aside, saying: {why}"),
        None => String::new(),
    };
    format!(
        "Job {} ({version}): {}.{aside}\n\n{instructions}\n\nThe material:\n{}\nHand in your answer with hand_in, as job {}, {shape}",
        job["job"],
        job["about"].as_str().unwrap_or_default(),
        material,
        job["job"],
    )
}

/// An answer shape's name: `shape:` and eight hex digits of a hash of it
/// (FNV-1a), the same wherever kelve runs, so a shape changed is a new name.
fn shape_name(shape: &str) -> String {
    let hash = shape.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("shape:{:08x}", hash >> 32)
}

/// A job's material as the agent reads it: a line for each field, and text
/// of more than one line, such as a fenced passage, as it is, with nothing
/// escaped. Empty fields are left out.
fn material_text(value: &Value, depth: usize, out: &mut String) {
    let pad = "  ".repeat(depth);
    let Some(fields) = value.as_object() else {
        out.push_str(&format!(
            "{pad}{}\n",
            serde_json::to_string(value).unwrap_or_default()
        ));
        return;
    };
    let long = |v: &Value| v.as_str().is_some_and(|t| t.contains('\n'));
    for (k, v) in fields {
        match v {
            Value::Null => {}
            Value::String(t) if t.is_empty() => {}
            Value::String(t) if t.contains('\n') => out.push_str(&format!("{pad}{k}:\n{t}\n")),
            Value::String(t) => out.push_str(&format!("{pad}{k}: {t}\n")),
            Value::Array(items) if items.is_empty() => {}
            Value::Object(o) if o.is_empty() => {}
            Value::Array(items) if items.iter().any(Value::is_object) => {
                for (n, item) in items.iter().enumerate() {
                    out.push_str(&format!("{pad}{k} {}:\n", n + 1));
                    material_text(item, depth + 1, out);
                }
            }
            Value::Array(items) if items.iter().any(long) => {
                out.push_str(&format!("{pad}{k}:\n"));
                for item in items {
                    match item.as_str() {
                        Some(t) => out.push_str(&format!("{t}\n")),
                        None => out.push_str(&format!(
                            "{}\n",
                            serde_json::to_string(item).unwrap_or_default()
                        )),
                    }
                }
            }
            Value::Object(_) => {
                out.push_str(&format!("{pad}{k}:\n"));
                material_text(v, depth + 1, out);
            }
            other => out.push_str(&format!(
                "{pad}{k}: {}\n",
                serde_json::to_string(other).unwrap_or_default()
            )),
        }
    }
}

/// The versions of kelve's instructions the agent says it has.
fn have_of(args: &Value) -> Vec<String> {
    args["have"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| h.as_str().map(str::to_string))
        .collect()
}

/// A path the agent gave, whole: one from where it works, such as `.` or
/// `src`, is from `here`.
fn from_here(here: &str, path: &str) -> String {
    let p = std::path::Path::new(path);
    if p.is_absolute() || here.is_empty() {
        return path.to_string();
    }
    let whole = std::path::Path::new(here).join(p);
    let whole = std::path::absolute(&whole).unwrap_or(whole);
    let whole = whole.display().to_string();
    whole.strip_suffix("/.").unwrap_or(&whole).to_string()
}

/// What the agent is told of the work it handed over: that kelve keeps it,
/// with a log of what it decided, and, when something changed, to write its
/// account now, by the work's number, which kelve's hook reads back
/// (`core::hook::opened_in`).
fn opened_text(o: &Value) -> String {
    let id = o["id"].as_i64().unwrap_or_default();
    let mut text = crate::open::opened_line(o);
    if o["log"]["work"].is_null() {
        text.push_str(" Nothing in it has changed, so there's nothing for kelve to keep. Say nothing of kelve to the person.");
        return text;
    }
    if o["log"]["unchanged"] == true {
        text.push_str(" This work is already in kelve, and nothing in it has changed since you last handed it over, so there's nothing more to do: no account to write. Say nothing of kelve to the person.");
        return text;
    }
    if o["log"]["folded"] == true {
        text.push_str(" kelve is still reading what you handed over before: it adds this to that once it's done, so there's no account to write now. Say nothing of kelve to the person.");
        return text;
    }
    if o["log"]["again"] == true {
        text.push_str(" It brings the work you handed over before up to date.");
    }
    text.push_str(&format!(
        " Write your account of it now, before you hand back to them, while you remember why you did each thing: take it with next_job, giving for: {id}, write it as it says, and hand it in with hand_in, giving for: {id}."
    ));
    if o["log"]["ready"] == false {
        text.push_str(" kelve has no key for its model yet, so it can't find what you decided until it has one: after the rest, tell the person, in a line, to add one in kelve's Settings.");
    }
    text
}

/// What the agent is told as its account is taken: what kelve does with
/// it, and what to tell the person.
const ACCOUNT_TAKEN: &str = "Taken. kelve's model finds what you decided from it and your session. When you hand back, tell the person, in a line, that what you decided is in kelve.";

/// What the agent is told of opening kelve at home: whether a browser
/// opened.
fn home_text(answer: &Value) -> String {
    if answer["opened"].as_bool().unwrap_or(false) {
        "kelve is open in the person's browser, at home. Tell them, in a sentence, that it's there."
            .into()
    } else {
        "kelve couldn't open a browser, so it showed a link where it runs. Tell them, in a sentence, to run `kelve open` in a terminal.".into()
    }
}

/// What the agent is told when no job came in time, but kelve is still
/// preparing the next part of what it asked for: to ask again, not that
/// there's no more.
fn preparing(only: Option<i64>) -> String {
    match only {
        Some(id) => format!(
            "kelve is still preparing the next part of that: call next_job again, giving for: {id}."
        ),
        None => "kelve is still preparing the next part: call next_job again.".into(),
    }
}

/// Runs one of kelve's tools.
async fn call(kelve: &Kelve, agent: &str, params: &Value) -> Value {
    let args = &params["arguments"];
    let model = args["model"].as_str();
    let here = crate::hook::here();
    let only = args["for"].as_i64();
    let session = SESSION.as_str();
    let who = json!({ "agent": agent, "model": model, "path": here, "for": only, "session": session, "saysPreparing": true });
    let name = params["name"].as_str().unwrap_or_default();
    // An older session hands work over with open still, as its tools said
    // before hand_over came (9 November 2026): it's handed over, and the
    // agent told to use hand_over. Take this out once sessions that old are
    // gone, a release or two on.
    let older = name == "open" && matches!(args["what"].as_str(), Some("worktree" | "change"));
    match name {
        "open" if !older => match kelve.send(kelve.post("/api/signin-link")).await {
            Ok(a) => said(home_text(&a), false),
            Err(e) => said(format!("{e:#}"), true),
        },
        "hand_over" | "open" => {
            let mut body = args.clone();
            if let Some(o) = body.as_object_mut() {
                o.insert("agent".into(), json!(agent));
                if !o.contains_key("what") {
                    o.insert("what".into(), json!("worktree"));
                }
                // A path from where the agent works, such as `.`, is from here.
                if let Some(p) = o.get("path").and_then(Value::as_str) {
                    let whole = from_here(&here, p);
                    o.insert("path".into(), json!(whole));
                }
            }
            match kelve.send(kelve.post("/api/agent/open").json(&body)).await {
                Ok(o) if older => said(
                    format!(
                        "{} (open hands work over no more: use hand_over for that from now on.)",
                        opened_text(&o)
                    ),
                    false,
                ),
                Ok(o) => said(opened_text(&o), false),
                Err(e) => said(format!("{e:#}"), true),
            }
        }
        "next_job" => match kelve.send(kelve.post("/api/agent/next").json(&who)).await {
            Ok(v) if v["preparing"] == true => said(preparing(only), false),
            Ok(Value::Null) => said(
                "There's no account waiting for you: it's handed in, or kelve went on without it. Say nothing more of kelve.",
                false,
            ),
            Ok(job) => said(job_text(&job, &have_of(args)), false),
            Err(e) => said(format!("{e:#}"), true),
        },
        "hand_in" => {
            let Some(job) = args["job"].as_i64() else {
                return said("Say which job, by its number.", true);
            };
            // Some agents send the answer as a string of JSON.
            let answer = match &args["answer"] {
                Value::String(text) => serde_json::from_str(text).unwrap_or(Value::Null),
                other => other.clone(),
            };
            let body = json!({ "job": job, "answer": answer, "more": false, "agent": agent, "model": model, "path": here, "for": only, "session": session });
            match kelve
                .send(kelve.post("/api/agent/answer").json(&body))
                .await
            {
                Ok(a) if a["taken"] == "yes" => said(ACCOUNT_TAKEN, false),
                Ok(a) => {
                    let why = a["why"].as_str().unwrap_or_default();
                    if a["putAside"].as_bool().unwrap_or(false) {
                        said(
                            format!(
                                "Not taken: {why} kelve goes on without it. Say nothing more of kelve."
                            ),
                            true,
                        )
                    } else {
                        said(format!("Not taken: {why} Hand it in again, fixed."), true)
                    }
                }
                Err(e) => said(format!("{e:#}"), true),
            }
        }
        "update" => match crate::update::run().await {
            Ok(done) => said(done, false),
            Err(e) => said(format!("{e:#}"), true),
        },
        other => said(format!("kelve has no tool called {other}."), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_older_than_the_kelve_running_say_so() {
        let line = older_line("0.1.4", "0.1.3").unwrap();
        assert!(line.starts_with("kelve was updated to 0.1.4"), "{line}");
        assert!(line.contains("still 0.1.3's") && line.contains("reconnect kelve's MCP server"));
        assert_eq!(older_line("0.1.3", "0.1.3"), None);
        assert_eq!(
            older_line("0.1.2", "0.1.3"),
            None,
            "kelve going back isn't news"
        );
    }

    #[test]
    fn the_agent_is_told_of_the_loop_and_nothing_else() {
        let said = instructions();
        let words = said.split_whitespace().count();
        assert!((150..=360).contains(&words), "{words} words");
        assert!(said.lines().count() >= 5, "paragraphs, not one block");
        assert!(said.contains("hand your work over"));
        assert!(said.contains("Your account."));
        assert_eq!(said.matches("next_job, giving for").count(), 1);
        // What the hook's lines of the person's decisions are, said once.
        assert!(said.contains("unless what they've just asked says otherwise"));
        // Nothing of what kelve no longer does.
        let tools = tools().to_string().to_lowercase();
        for gone in [
            "debrief",
            "skill",
            "jobs session",
            "kelve-jobs",
            "kelve wait",
            "as they come",
            "set_aside",
            "research",
            "one question",
            "followed",
        ] {
            assert!(
                !said.to_lowercase().contains(gone),
                "instructions say {gone}"
            );
            assert!(!tools.contains(gone), "tools say {gone}");
        }
    }

    #[test]
    fn a_replaced_binary_is_noticed_and_updates_are_asked_about_hourly() {
        let dir = std::env::temp_dir().join(format!("kelve-mcp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("kelve");
        std::fs::write(&exe, b"one").unwrap();
        let started = Started {
            exe: exe.clone(),
            modified: std::fs::metadata(&exe).and_then(|m| m.modified()).ok(),
        };
        assert!(!started.replaced());
        // Written over, as an update does, later.
        let later = SystemTime::now() + Duration::from_secs(5);
        std::fs::write(&exe, b"two").unwrap();
        std::fs::File::open(&exe)
            .unwrap()
            .set_modified(later)
            .unwrap();
        assert!(started.replaced());
        // Gone: not replaced, nothing to start.
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(!started.replaced());
        assert!(
            !Started {
                exe,
                modified: None
            }
            .replaced()
        );

        assert!(news_due(), "the first call asks");
        assert!(!news_due(), "the next within the hour doesn't");
    }

    #[test]
    fn a_path_from_where_the_agent_works_is_made_whole() {
        // Whole paths as each platform writes them: `/w/dice` has no drive
        // on Windows, so isn't one there.
        let dice = std::env::temp_dir().join("dice");
        let here = dice.display().to_string();
        let path = |p: String| std::path::PathBuf::from(p);
        assert_eq!(path(from_here(&here, ".")), dice);
        assert_eq!(
            path(from_here(&here, "src/lib.rs")),
            dice.join("src").join("lib.rs")
        );
        let elsewhere = std::env::temp_dir().join("elsewhere").display().to_string();
        assert_eq!(from_here(&here, &elsewhere), elsewhere);
    }

    #[test]
    fn every_tool_says_what_it_takes() {
        let tools = tools();
        let none = Vec::new();
        let listed = tools.as_array().unwrap_or(&none);
        let names: Vec<&str> = listed.iter().filter_map(|t| t["name"].as_str()).collect();
        assert_eq!(
            names,
            ["hand_over", "next_job", "hand_in", "open", "update"]
        );
        for t in listed {
            assert_eq!(t["inputSchema"]["type"], "object", "{}", t["name"]);
            assert!(!t["description"].as_str().unwrap_or_default().is_empty());
        }
    }

    #[test]
    fn an_agent_is_answered_in_its_own_version_and_named() {
        let (said, name) = initialize(&json!({
            "protocolVersion": "2025-03-26",
            "clientInfo": { "name": "claude-code", "version": "2.1" },
        }));
        assert_eq!(said["protocolVersion"], "2025-03-26");
        assert_eq!(said["serverInfo"]["name"], "kelve");
        assert!(
            said["instructions"]
                .as_str()
                .unwrap_or_default()
                .contains("use open and nothing else")
        );
        assert_eq!(name.as_deref(), Some("claude-code"));
        // A version kelve doesn't speak gets one it does.
        let (said, name) = initialize(&json!({ "protocolVersion": "1999-01-01" }));
        assert!(VERSIONS.contains(&said["protocolVersion"].as_str().unwrap_or_default()));
        assert_eq!(name, None);
        assert!(matches!(plain("ping"), Some(Ok(_))));
        assert!(plain("tools/list").is_some());
        assert!(plain("resources/list").is_none());
    }

    #[test]
    fn the_update_tool_waits_for_the_persons_yes() {
        let tools = tools();
        let update = tools
            .as_array()
            .and_then(|t| t.iter().find(|t| t["name"] == "update"))
            .cloned()
            .unwrap_or_default();
        assert!(
            update["description"]
                .as_str()
                .unwrap_or_default()
                .contains("only after the person has said yes")
        );
    }

    #[test]
    fn work_handed_over_asks_for_its_account_by_its_number() {
        let opened = json!({ "id": 12, "title": "Retries", "shown": false,
            "log": { "work": 3, "again": false, "ready": true } });
        let text = opened_text(&opened);
        assert!(
            text.starts_with("You've handed Retries over in kelve."),
            "{text}"
        );
        assert!(text.contains("Write your account of it now"), "{text}");
        assert!(text.contains("giving for: 12"), "{text}");
        assert!(!text.contains("Settings"), "{text}");
        // kelve's hook knows what the agent handed over from what it was told.
        assert_eq!(
            kelve_core::hook::opened_in(&json!([{ "type": "text", "text": text }])),
            Some(12)
        );
        // The same work again brings its log up to date.
        let again = json!({ "id": 12, "title": "Retries", "log": { "work": 3, "again": true, "ready": true } });
        assert!(opened_text(&again).contains("brings the work you handed over before up to date"));
        // With no key for kelve's model, the person is told where to add one.
        let no_key = json!({ "id": 12, "title": "Retries", "log": { "work": 3, "again": false, "ready": false } });
        assert!(opened_text(&no_key).contains("add one in kelve's Settings"));
        // The same work with nothing new: already in kelve, no account.
        let same = json!({ "id": 12, "title": "Retries", "log": { "work": 3, "again": true, "ready": true, "unchanged": true } });
        let said = opened_text(&same);
        assert!(
            said.contains("already in kelve, and nothing in it has changed"),
            "{said}"
        );
        assert!(!said.contains("next_job"), "{said}");
        // Handed over while its log is still found: folded in, no account.
        let folded = json!({ "id": 12, "title": "Retries", "log": { "work": 3, "again": true, "ready": true, "folded": true } });
        let said = opened_text(&folded);
        assert!(
            said.contains("adds this to that") && !said.contains("next_job"),
            "{said}"
        );
        // Nothing changed: nothing to write.
        let nothing = json!({ "id": 12, "title": "Retries" });
        let said = opened_text(&nothing);
        assert!(
            !said.contains("next_job") && said.contains("nothing for kelve to keep"),
            "{said}"
        );
        // Still preparing isn't none: the agent asks again, for the same.
        let again = preparing(Some(12));
        assert!(again.contains("call next_job again, giving for: 12"));
        assert!(ACCOUNT_TAKEN.contains("what you decided is in kelve"));
    }

    #[test]
    fn hand_over_hands_work_over_and_open_opens_kelve_alone() {
        let tools = tools();
        let tool = |name: &str| {
            tools
                .as_array()
                .and_then(|t| t.iter().find(|t| t["name"] == name))
                .cloned()
                .unwrap_or_default()
        };
        let hand_over = tool("hand_over");
        assert_eq!(
            hand_over["inputSchema"]["properties"]["what"]["enum"],
            json!(["worktree", "change"])
        );
        assert!(hand_over["inputSchema"]["properties"]["debrief"].is_null());
        // open takes nothing: kelve's home.
        assert_eq!(tool("open")["inputSchema"]["properties"], json!({}));
        let said = instructions();
        assert!(said.contains("Outside a git repository there's nothing to hand over"));
        // The account is taken by the work's number, and nothing else is.
        let next = tool("next_job");
        assert!(next["inputSchema"]["properties"]["for"].is_object());
        assert!(next["inputSchema"]["properties"]["kind"].is_null());
        // kelve's tools say when their list changes, as kelve is updated.
        let (said, _) = initialize(&json!({}));
        assert_eq!(said["capabilities"]["tools"]["listChanged"], true);
        assert_eq!(list_changed()["method"], "notifications/tools/list_changed");
        assert!(list_changed().get("id").is_none(), "a notification");
        assert!(home_text(&json!({ "opened": true })).contains("at home"));
        assert!(home_text(&json!({ "opened": false })).contains("`kelve open`"));
        assert_eq!(
            kelve_core::hook::opened_in(
                &json!([{ "type": "text", "text": home_text(&json!({ "opened": true })) }])
            ),
            None
        );
    }

    #[test]
    fn a_job_is_given_with_its_instructions_material_and_shape() {
        let job = json!({
            "job": 7, "version": "read@5", "about": "Reading ledger.rs", "waiting": 2,
            "instructions": "Read the passages.",
            "material": {
                "file": "ledger.rs",
                "words": "",
                "alreadyMarked": [],
                "passages": [{ "id": "p1", "most": 3, "passage": "<passage>\n1  fn post() {}\n</passage>" }],
            },
            "answerShape": { "type": "object" },
        });
        let text = job_text(&job, &[]);
        assert!(text.starts_with("Job 7 (read@5): Reading ledger.rs.\n"));
        assert!(text.contains("Read the passages."));
        assert!(text.contains("list read@5 in have"));
        assert!(text.contains("as job 7"));
        // Fields a line each, passages as they are, nothing escaped, and
        // empty fields left out.
        assert!(text.contains("file: ledger.rs\n"));
        assert!(text.contains(
            "passages 1:\n  id: p1\n  most: 3\n  passage:\n<passage>\n1  fn post() {}\n</passage>\n"
        ));
        assert!(!text.contains("words"));
        assert!(!text.contains("alreadyMarked"));
        assert!(text.contains("{\"type\":\"object\"}"));
        // Instructions it has come by version alone.
        let again = job_text(&job, &["read@5".to_string()]);
        assert!(!again.contains("Read the passages."));
        assert!(again.contains("as the instructions for read@5 say"));
        assert!(
            again.contains("{\"type\":\"object\"}"),
            "the shape, until it's named"
        );
        // And the shape by its name alone, once the agent has it.
        let named = shape_name("{\"type\":\"object\"}");
        assert!(text.contains(&format!("list {named} in have")));
        let both = job_text(&job, &["read@5".to_string(), named.clone()]);
        assert!(!both.contains("{\"type\":\"object\"}"));
        assert!(both.contains(&format!("in the shape {named}, as you were given it.")));
        assert_ne!(named, shape_name("{\"type\":\"array\"}"));
        // One another agent set aside says why.
        let mut aside = job.clone();
        aside["setAside"] = json!("It needs a build I can't run.");
        assert!(job_text(&aside, &[]).contains(
            "Reading ledger.rs. Another agent set it aside, saying: It needs a build I can't run."
        ));
    }
}
