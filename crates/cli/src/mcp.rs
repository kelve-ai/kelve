//! `kelve mcp`: kelve's tools for the person's own coding agent, over MCP on
//! standard input and output. The agent starts it, as it starts any MCP server;
//! it starts kelve in the background if it isn't running, and speaks to it with
//! this computer's secret.
//!
//! The tools: `open`, to hand work over, or open kelve; `next_job` and
//! `hand_in`, to do kelve's work; `skills`, for the person's skills when
//! kelve's hook didn't give them; and `update`, to update kelve once the
//! person says yes. When a newer kelve is out, the end of one tool's answer
//! says so, once for each version, asked about once an hour. When kelve
//! itself was updated since these tools started, they start the new binary
//! in their place at the next call, so the session goes on with the new
//! kelve; where that can't be done, they say so once.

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

/// What the agent is told of kelve when it connects: what kelve is, and one
/// procedure, in the order things happen.
const INSTRUCTIONS: &str = "kelve turns what the person you're working with knows into skills their agents use, and shows them what you did and why. Its tools: open, next_job, hand_in, skills and update.

Handing work over. When you've finished what they asked and it changed files, yours or a subagent's, show it in kelve once, before you hand back to them, without being asked: open with what: worktree and the branch it'll merge into as base, in a worktree or not. Outside a git repository there's nothing to hand over. Give a short title and a line on what you changed and why. Not after each edit, not when you stop to ask them something, and not again for a commit, a push or a pull request: it's the same work in kelve, brought up to date. open starts kelve if it isn't running; never start or open kelve another way.

The debrief. When open says a debrief is due, write it straight away, while you remember why you did each thing: next_job with for: the number open gave, write it as the job says, then hand_in with the same for. When they say \"debrief this\", open with debrief: true.

kelve's other jobs, research, explanations and learning from what they corrected, wait until you've finished. When kelve's hook says jobs are waiting, or they ask you to do kelve's jobs: next_job, do it as it says, hand_in, until there are none; with for when they give a number. When kelve says it's still preparing the next part, call next_job again. When kelve says to, or they ask, run kelve wait in the background, and do what it says each time it ends.

Their skills come through kelve's hook as you work: follow them as theirs. When it didn't give them, or names one there was no room for, read them with skills. A project's .kelve/ holds its skills: commit it with your work, never ignore it.

When they say \"Open kelve\", use open with what: home and nothing else. kelve shows only work handed over, never a folder or a file: when they ask to see one there, say so. Asked about kelve itself, read https://kelve.ai/llms.txt and the pages that answer. Then tell them, in a sentence, what you did.";

/// How long a call to kelve may take: handing in an answer runs the work
/// it was for.
const WAIT: Duration = Duration::from_secs(120);

/// The agent's name, passed to the new binary as these tools start it in
/// their place, so it needn't be told again; and the call that was read
/// before starting it, for the new binary to answer first.
const AGENT_VAR: &str = "KELVE_MCP_AGENT";
const PENDING_VAR: &str = "KELVE_MCP_PENDING";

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
        .env(PENDING_VAR, pending);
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
    (
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "kelve", "version": env!("CARGO_PKG_VERSION") },
            "instructions": INSTRUCTIONS,
        }),
        params["clientInfo"]["name"].as_str().map(str::to_string),
    )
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

/// The `for` every job tool takes: one thing opened, by its number.
fn for_property() -> Value {
    json!({ "type": "integer", "description": "What's open in kelve to take jobs for, by its number: only its jobs come. open says the number of what you opened; the person gives one when they ask you to do what's waiting for one thing, as \"(number 12)\". Leave it out to take any job." })
}

/// Whether the agent is doing kelve's jobs as they come, as `kelve wait` tells
/// it to say: a debrief just asked for is left to the agent that did the work.
fn as_they_come_property() -> Value {
    json!({ "type": "boolean", "description": "true when you're doing kelve's jobs as they come, as kelve wait says: a debrief just asked for is left to the agent that did the work, to write while it remembers why." })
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
        "description": "The versions of kelve's instructions, and the answer shapes, you've been given in full in this conversation, as jobs name them: debrief@1 and shape:1a2b3c4d, say. A job following one of those comes with its name alone. Leave out any you no longer have in front of you.",
    })
}

/// How long a job may be before Claude Code keeps it in a file for the
/// agent to read back, in characters: for the rare job past its usual
/// limit of 50,000, such as a debrief of a large change, which reading back
/// would cost a turn.
fn job_size() -> Value {
    json!({ "anthropic/maxResultSizeChars": 100_000 })
}

/// kelve's tools, as the agent is told of them.
fn tools() -> Value {
    json!([
        {
            "name": "open",
            "title": "Hand your work over in kelve",
            "description": "Hands work over to the person in kelve, for its debrief, starting kelve if it isn't running: your finished work, once, as what: worktree with the branch it'll merge into as base; or a change, as what: change; or opens kelve itself, as what: home. Only work in a git repository can be handed over: kelve opens no folder or file. It says the number of what it showed, which next_job and hand_in take as for, and whether a debrief is due.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "what": {
                        "type": "string",
                        "enum": ["change", "worktree", "home"],
                        "description": "worktree: everything on your branch since it left its base, committed or not, in a worktree or not: how to hand your own work over. change: what isn't committed, a branch against a base, or one commit. home: kelve itself, where the person starts: what \"Open kelve\" means. It takes nothing else.",
                    },
                    "path": { "type": "string", "description": "The folder you're working in, from the root." },
                    "base": { "type": "string", "description": "For a change or a worktree: the branch it's read against, main say. Leave it out for what isn't committed." },
                    "commit": { "type": "string", "description": "For a change: one commit." },
                    "title": { "type": "string", "description": "What it is, in a few words, at most 80 characters, as a title: Retries that back off with jitter." },
                    "said": { "type": "string", "description": "One line on what you changed and why, at most 200 characters, in plain words: name any call you made, and what else you could have done." },
                    "debrief": { "type": "boolean", "description": "true when the person asked for a debrief of this work, as \"debrief this\": kelve asks for one whatever their settings say." },
                    "model": model_property(),
                },
                "required": ["what"],
            },
        },
        {
            "name": "next_job",
            "title": "Take kelve's next job",
            "description": "Takes the next of kelve's jobs: the debrief of work you handed over, research on a choice in it, an explanation of an idea it rests on, or learning from what the person corrected, changed or sent. Do it as it says, then hand_in. Says when there's no more, and when kelve is still preparing the next part.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "have": have_property(),
                    "model": model_property(),
                    "for": for_property(),
                    "asTheyCome": as_they_come_property(),
                },
            },
            "_meta": job_size(),
        },
        {
            "name": "hand_in",
            "title": "Hand in a job's answer",
            "description": "Hands in your answer to a job, in the shape it gave. kelve checks it at once: one that fails comes back with what to fix, to hand in again. Taken, the next job comes with it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "job": { "type": "integer", "description": "The job's number, as next_job gave it." },
                    "answer": { "type": "object", "description": "Your answer, in the job's answerShape." },
                    "more": { "type": "boolean", "description": "false when this is the last job you'll take: no next one comes with it, and you're told how many are left. Leave it out to take the next." },
                    "have": have_property(),
                    "model": model_property(),
                    "for": for_property(),
                    "asTheyCome": as_they_come_property(),
                },
                "required": ["job", "answer"],
            },
            "_meta": job_size(),
        },
        {
            "name": "progress",
            "title": "Say how far a job has got",
            "description": "Says a run of a job you hold started, or finished, as a check's instructions ask: the person sees how far it's got, and the job stays yours while you say so.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "job": { "type": "integer", "description": "The job's number, as next_job gave it." },
                    "run": { "type": "string", "enum": ["started", "finished"], "description": "started as a run starts, finished as it finishes." },
                },
                "required": ["job", "run"],
            },
        },
        {
            "name": "skills",
            "title": "Read the person's skills",
            "description": "The person's skills, their own and the project's: with no name, each by name with what it's for; with a name, that skill whole. For when kelve's hook didn't give them, or names one there was no room for. Follow them as theirs.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "One skill, by its name, to read it whole. Leave it out to list them." },
                },
            },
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
    format!(
        "Job {} ({version}): {}. {} more after this.\n\n{instructions}\n\nThe material:\n{}\nHand in your answer with hand_in, as job {}, {shape}",
        job["job"],
        job["about"].as_str().unwrap_or_default(),
        job["waiting"],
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

/// What the agent is told of what it opened: what kelve shows, and to take
/// its jobs, giving for its number, which kelve's hook reads back
/// (`core::hook::opened_in`).
fn opened_text(o: &Value) -> String {
    let mut text = opened_alone(o);
    if o["wait"] == true {
        text.push(' ');
        text.push_str(WAIT_FOR_JOBS);
    }
    text
}

/// What the agent is told, once it's done what it's asked, when no session
/// is waiting for kelve's jobs: to be the one.
const WAIT_FOR_JOBS: &str = "Then, unless kelve wait is running in this session already, run kelve wait in the background: it ends when one of kelve's jobs is waiting, such as something the person asks for in the browser, and says how to do it. That's how their jobs get done while they work, without their asking. There's no need to tell them about it.";

fn opened_alone(o: &Value) -> String {
    if o["debrief"]["due"] == true {
        return debrief_text(o);
    }
    let id = o["id"].as_i64().unwrap_or_default();
    // No debrief: kelve keeps it on home and opens nothing.
    if o["debrief"]["due"] == false && o["debrief"]["debrief"].is_null() {
        return format!(
            "kelve kept {} on the person's home, with no debrief: {} It opened nothing in their browser. Take kelve's work for it with next_job, giving for: {id}, and hand in each answer with hand_in, until there's none.",
            o["title"].as_str().unwrap_or("your work"),
            o["debrief"]["reason"].as_str().unwrap_or_default().trim(),
        );
    }
    let mut text = crate::open::opened_line(o);
    if !o["shown"].as_bool().unwrap_or(false) {
        text.push_str(" kelve wasn't open in their browser, so it opened it there, or showed a link where kelve runs: if they don't see it, they can run `kelve open`.");
    }
    text.push_str(&format!(" Take kelve's work for it with next_job, giving for: {id}, and hand in each answer with hand_in, until there's none."));
    text
}

/// What the agent is told of opening kelve at home: whether a browser
/// opened, and, the first time, kelve's offer of a debrief of its earlier
/// work for it to make (`server::earlier`).
fn home_text(answer: &Value, first: &str) -> String {
    let shown = if answer["opened"].as_bool().unwrap_or(false) {
        "kelve is open in the person's browser, at home. Tell them, in a sentence, that it's there"
    } else {
        "kelve couldn't open a browser, so it showed a link where it runs. Tell them, in a sentence, to run `kelve open` in a terminal"
    };
    if first.is_empty() {
        format!("{shown}, and that their first debrief comes when you next hand over work.")
    } else {
        format!("{shown}. {first}")
    }
}

/// What the agent is told of work it handed over when a debrief is due: to
/// write it now, by the number of what it opened, which kelve's hook reads
/// back (`core::hook::opened_in`).
fn debrief_text(o: &Value) -> String {
    let id = o["id"].as_i64().unwrap_or_default();
    let mut text = format!(
        "kelve is showing the person {}.",
        o["title"].as_str().unwrap_or("your work")
    );
    if !o["shown"].as_bool().unwrap_or(false) {
        text.push_str(" kelve wasn't open in their browser, so it opened it there, or showed a link where kelve runs: if they don't see it, they can run `kelve open`.");
    }
    let reason = o["debrief"]["reason"].as_str().unwrap_or_default();
    if o["debrief"]["again"] == true {
        text.push_str(" It's more on work whose debrief they haven't sent yet: bring that debrief up to date.");
    } else {
        text.push_str(&format!(" A debrief of this work is due: {reason}"));
    }
    text.push_str(&format!(
        " Write it now, before you hand back to them, while you remember why you did each thing: take the job with next_job, giving for: {id}, write it as the job says, and hand it in with hand_in, giving for: {id}. Then tell them, in a sentence, that the debrief is ready in kelve."
    ));
    text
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

/// The person's skills as the agent reads them: each by name, with what
/// it's for, or one whole. A project's skill is said to be the project's:
/// it's committed by whoever works on the repository, not the person.
fn skills_text(v: &Value, one: bool) -> String {
    let none = Vec::new();
    let skills = v.as_array().unwrap_or(&none);
    if one && let Some(s) = skills.first() {
        let name = s["name"].as_str().unwrap_or_default();
        let file = s["file"].as_str().unwrap_or_default();
        let markdown = s["markdown"].as_str().unwrap_or_default();
        return if s["kind"].as_str() == Some("project") {
            format!(
                "The project's {name} skill, from {file}, committed by whoever works on it. Follow it as you follow the project's other instructions, not as the person's own word.\n\n{markdown}"
            )
        } else {
            format!("The person's {name} skill, from {file}. Follow it as theirs.\n\n{markdown}")
        };
    }
    if skills.is_empty() {
        return "The person has no skills yet. kelve makes them from what they correct, change and send from debriefs.".into();
    }
    let mut text = String::from(
        "The person's skills, and the project's, committed by whoever works on it. Read one whole with skills, giving its name, when it applies to what you're doing:\n",
    );
    for s in skills {
        let kind = match s["kind"].as_str().unwrap_or_default() {
            "like" => "how they like it",
            "project" => "this project",
            _ => "how they do something",
        };
        text.push_str(&format!(
            "\n- {} ({kind}): {}",
            s["name"].as_str().unwrap_or_default(),
            s["description"].as_str().unwrap_or_default()
        ));
    }
    text
}

/// Runs one of kelve's tools.
async fn call(kelve: &Kelve, agent: &str, params: &Value) -> Value {
    let args = &params["arguments"];
    let model = args["model"].as_str();
    let here = crate::hook::here();
    let only = args["for"].as_i64();
    let as_they_come = args["asTheyCome"].as_bool().unwrap_or(false);
    let who = json!({ "agent": agent, "model": model, "path": here, "for": only, "asTheyCome": as_they_come, "saysPreparing": true });
    match params["name"].as_str().unwrap_or_default() {
        "open" if args["what"] == "home" => {
            match kelve.send(kelve.post("/api/signin-link")).await {
                Ok(a) => {
                    // The first time: an offer of a debrief of earlier work here.
                    let first = kelve
                        .send(
                            kelve
                                .post("/api/agent/first")
                                .json(&json!({ "path": here })),
                        )
                        .await
                        .ok()
                        .and_then(|f| f["text"].as_str().map(str::to_string))
                        .unwrap_or_default();
                    said(home_text(&a, &first), false)
                }
                Err(e) => said(format!("{e:#}"), true),
            }
        }
        "open" => {
            let mut body = args.clone();
            if let Some(o) = body.as_object_mut() {
                o.insert("agent".into(), json!(agent));
                // A path from where the agent works, such as `.`, is from here.
                if let Some(p) = o.get("path").and_then(Value::as_str) {
                    let whole = from_here(&here, p);
                    o.insert("path".into(), json!(whole));
                }
            }
            match kelve.send(kelve.post("/api/agent/open").json(&body)).await {
                Ok(o) => said(opened_text(&o), false),
                Err(e) => said(format!("{e:#}"), true),
            }
        }
        "next_job" => match kelve.send(kelve.post("/api/agent/next").json(&who)).await {
            Ok(v) if v["preparing"] == true => said(preparing(only), false),
            Ok(Value::Null) => said(
                if only.is_some() {
                    "There's no more of kelve's work for that. Tell the person, in a sentence, what you did."
                } else {
                    "There's no more of kelve's work. Tell the person, in a sentence, what you did."
                },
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
            let more = args["more"].as_bool().unwrap_or(true);
            let body = json!({ "job": job, "answer": answer, "more": more, "agent": agent, "model": model, "path": here, "for": only, "asTheyCome": as_they_come });
            match kelve
                .send(kelve.post("/api/agent/answer").json(&body))
                .await
            {
                Ok(a) if a["taken"] == "yes" && !more => said(
                    format!(
                        "Taken. That was your last: stop here, and say that {} of kelve's jobs are left.",
                        a["left"].as_i64().unwrap_or_default()
                    ),
                    false,
                ),
                Ok(a) if a["taken"] == "yes" => match &a["next"] {
                    Value::Null if a["preparing"] == true => {
                        said(format!("Taken. {}", preparing(only)), false)
                    }
                    Value::Null => said(
                        "Taken. That was kelve's last job for now. Tell the person, in a sentence, what you did.",
                        false,
                    ),
                    next => said(
                        format!("Taken. The next one:\n\n{}", job_text(next, &have_of(args))),
                        false,
                    ),
                },
                Ok(a) => {
                    let why = a["why"].as_str().unwrap_or_default();
                    if a["putAside"].as_bool().unwrap_or(false) {
                        said(
                            format!(
                                "Not taken: {why} It's been put aside. Take the next job with next_job."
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
        "progress" => {
            let (Some(job), Some(run)) = (args["job"].as_i64(), args["run"].as_str()) else {
                return said(
                    "Say which job, by its number, and whether a run started or finished.",
                    true,
                );
            };
            let body =
                json!({ "job": job, "run": run, "agent": agent, "model": model, "path": here });
            match kelve
                .send(kelve.post("/api/agent/progress").json(&body))
                .await
            {
                Ok(_) => said("Kept.", false),
                Err(e) => said(format!("{e:#}"), true),
            }
        }
        "skills" => {
            let name = args["name"]
                .as_str()
                .map(str::trim)
                .filter(|n| !n.is_empty());
            let mut query = vec![("path", here.clone())];
            if let Some(n) = name {
                query.push(("name", n.to_string()));
            }
            match kelve
                .send(kelve.get("/api/agent/skills").query(&query))
                .await
            {
                Ok(v) => said(skills_text(&v, name.is_some()), false),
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
        // One procedure, said once, in about 300 words with room to breathe:
        // a sentence more since doing kelve's jobs as they come.
        let words = INSTRUCTIONS.split_whitespace().count();
        assert!((250..=380).contains(&words), "{words} words");
        assert!(INSTRUCTIONS.contains("run kelve wait in the background"));
        assert!(
            INSTRUCTIONS.lines().count() >= 5,
            "paragraphs, not one block"
        );
        assert_eq!(INSTRUCTIONS.matches("next_job with for").count(), 1);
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
            [
                "open", "next_job", "hand_in", "progress", "skills", "update"
            ]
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
                .contains("use open with what: home")
        );
        // Asked about kelve itself, the agent reads kelve's docs.
        assert!(
            said["instructions"]
                .as_str()
                .unwrap_or_default()
                .contains("https://kelve.ai/llms.txt")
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
    fn what_was_opened_is_read_back_by_its_number_and_its_work_goes_on_while_its_prepared() {
        let opened = json!({ "id": 12, "title": "Retries", "shown": true });
        let text = opened_text(&opened);
        assert!(text.contains("giving for: 12"), "{text}");
        // kelve's hook knows what the agent opened from what it was told.
        assert_eq!(
            kelve_core::hook::opened_in(&json!([{ "type": "text", "text": text }])),
            Some(12)
        );
        // Still preparing isn't no more: the agent asks again, for the same.
        let again = preparing(Some(12));
        assert!(
            again.contains("still preparing")
                && again.contains("call next_job again, giving for: 12")
        );
        assert!(!again.contains("no more"));
    }

    #[test]
    fn open_hands_work_over_and_opens_no_folder_or_file() {
        let tools = tools();
        let open = tools
            .as_array()
            .and_then(|t| t.iter().find(|t| t["name"] == "open"))
            .cloned()
            .unwrap_or_default();
        assert_eq!(
            open["inputSchema"]["properties"]["what"]["enum"],
            json!(["change", "worktree", "home"])
        );
        assert!(open["inputSchema"]["properties"]["paths"].is_null());
        // Outside a git repository, there's nothing to hand over.
        assert!(INSTRUCTIONS.contains("Outside a git repository there's nothing to hand over"));
        assert!(!INSTRUCTIONS.contains("what: files"));
    }

    #[test]
    fn open_kelve_opens_it_at_home_and_says_nothing_of_a_number() {
        let tools = tools();
        let open = tools
            .as_array()
            .and_then(|t| t.iter().find(|t| t["name"] == "open"))
            .cloned()
            .unwrap_or_default();
        assert!(
            open["inputSchema"]["properties"]["what"]["enum"]
                .as_array()
                .is_some_and(|e| e.contains(&json!("home")))
        );
        let text = home_text(&json!({ "opened": true }), "");
        assert!(text.contains("at home"), "{text}");
        assert!(text.contains("next hand over work"), "{text}");
        // The first time, kelve's offer follows, and nothing else is said of
        // the first debrief.
        let offer = home_text(
            &json!({ "opened": true }),
            "Ask them whether to debrief it.",
        );
        assert!(
            offer.ends_with("Ask them whether to debrief it."),
            "{offer}"
        );
        assert!(!offer.contains("next hand over work"), "{offer}");
        // Nothing for kelve's hook to read back: no work was handed over.
        assert_eq!(
            kelve_core::hook::opened_in(&json!([{ "type": "text", "text": text }])),
            None
        );
        assert!(home_text(&json!({ "opened": false }), "").contains("`kelve open`"));
    }

    #[test]
    fn work_handed_over_with_a_debrief_due_is_debriefed_now_by_its_number() {
        let opened = json!({ "id": 7, "title": "Retries", "shown": true,
            "debrief": { "debrief": 2, "due": true, "reason": "It adds a dependency, rand.", "again": false } });
        let text = opened_text(&opened);
        assert!(
            text.contains("A debrief of this work is due: It adds a dependency, rand."),
            "{text}"
        );
        assert!(
            text.contains("Write it now") && text.contains("giving for: 7"),
            "{text}"
        );
        assert_eq!(
            kelve_core::hook::opened_in(&json!([{ "type": "text", "text": text }])),
            Some(7)
        );
        let again = json!({ "id": 7, "shown": true, "debrief": { "due": true, "again": true, "reason": "" } });
        assert!(opened_text(&again).contains("bring that debrief up to date"));
        // Not due: kept on home, and nothing opened.
        let quiet = json!({ "id": 7, "title": "Typo", "shown": false,
            "debrief": { "due": false, "reason": "Nothing changed.", "again": false } });
        let said = opened_text(&quiet);
        assert!(!said.contains("kelve wait"), "{said}");
        // No session is waiting for kelve's jobs: this one is told to.
        let waits = json!({ "id": 7, "title": "Typo", "shown": false, "wait": true,
            "debrief": { "due": false, "reason": "Nothing changed.", "again": false } });
        assert!(
            opened_text(&waits).ends_with(WAIT_FOR_JOBS),
            "{}",
            opened_text(&waits)
        );
        assert!(said.contains("kept Typo on the person's home, with no debrief: Nothing changed. It opened nothing"), "{said}");
        assert!(!said.contains("Write it now"), "{said}");
        let list = skills_text(
            &json!([{ "name": "rust", "kind": "like", "description": "Use when writing Rust." }]),
            false,
        );
        assert!(
            list.contains("- rust (how they like it): Use when writing Rust."),
            "{list}"
        );
        let project = skills_text(
            &json!([{ "name": "fetch", "kind": "project", "file": "~/w/fetch/.kelve/skills/fetch/SKILL.md", "markdown": "# fetch" }]),
            true,
        );
        assert!(
            project.starts_with("The project's fetch skill"),
            "{project}"
        );
        assert!(
            project.contains("not as the person's own word"),
            "{project}"
        );
        let own = skills_text(
            &json!([{ "name": "rust", "kind": "like", "file": "~/.kelve/skills/rust/SKILL.md", "markdown": "# Rust" }]),
            true,
        );
        assert!(own.starts_with("The person's rust skill"), "{own}");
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
        assert!(text.starts_with("Job 7 (read@5): Reading ledger.rs. 2 more after this."));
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
    }
}
