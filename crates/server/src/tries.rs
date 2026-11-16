//! Try it and Compare with standard: the person's own coding agent, run
//! twice on a situation of the same kind as a task, once without kelve and
//! once with the persona's lines and character, each in a sandbox, with
//! their yes at setup (`Settings::start_agent`). Try it learns from their
//! flow first (`jobs::learn_from_flow`); Compare with standard doesn't.
//! Each part reaches the page as it's ready (`ServerEvent::Try`): what was
//! learnt, the situation, then each run as a flow, the steps of the run
//! with kelve that do what their flow does at the same moment marked
//! (`core::tries::marks`). Nothing says which run is better.
//!
//! How each agent is run is its adapter's (`core::agents::headless`). Each
//! run works in a fresh copy of the situation in kelve's own data folder
//! (`tries/<id>/without`, `tries/<id>/with`), never in the person's
//! projects, with what kelve writes for it beside the copy, never in it.
//! It starts with a clean environment, the person's login shell's `PATH`
//! and a few plain variables; the made-up person answers a run that asks
//! them something by resuming it. kelve's hook keeps out of the run
//! without kelve and gives the try's lines in the other, by the run's
//! folder (`persona::at_moment`); before a pair is shown, kelve checks its
//! hook ran in the run with kelve. Then the copies, and what the agent
//! kept of the runs where kelve knows where, are taken out.
//!
//! Where the person's agent can't be run, or they haven't said yes, it says
//! so plainly, and offers their model in kelve's own agent instead
//! (`core::tries::FALLBACK`), labelled so wherever it's shown.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use kelve_core::agents::headless::{
    self, Billing, Confined, Files, Headless, Reader, Run, System, Verdict,
};
use kelve_core::agents::{Agent, Side};
use kelve_core::flow::parse;
use kelve_core::instructions::{self as jobs, Alone};
use kelve_core::moments::Logged;
use kelve_core::session::{Event, Kind, as_flow};
use kelve_core::task::{Task, TaskFile, Twin};
use kelve_core::tries::{self, Situation};
use kelve_core::views::{
    Learnt, LearntLine, LearntView, ServerEvent, SituationView, TryIn, TryLine, TryRun, TryView,
};
use kelve_store::flows::{self, Whose};
use kelve_store::tries::{self as store, Try};
use kelve_store::{lines, persona as kept};
use serde_json::Value;
use tokio::process::Command;

use crate::error::{ApiError, ApiResult};
use crate::hooks::Places;
use crate::model;
use crate::state::Shared;

/// How long a try left running is taken to have stopped with kelve.
const STALE: i64 = 15 * 60 * 1000;

// ---------------------------------------------------------------- starting

/// Starts a try: Try it on a task's flow as kept, or Compare with standard
/// (on the task given, else the last one tried that taught something).
/// What the page shows at once; the rest comes as it's ready.
pub async fn start(app: &Shared, ask: TryIn) -> ApiResult<TryView> {
    let task_id = if ask.task.trim().is_empty() {
        default_task(app).await?
    } else {
        ask.task.trim().to_string()
    };
    let task = crate::sandbox::task(app, &task_id)
        .await?
        .ok_or_else(|| ApiError::not_found("kelve has no such task."))?;
    if ask.learn && !model::ready(app).await {
        return Err(crate::jobs::JobError::NeedsKey.into());
    }
    let mut conn = app.db.acquire().await?;
    // One at a time; one left running as kelve stopped has stopped.
    if let Some(id) = store::running(&mut conn).await? {
        let t = store::get(&mut conn, &id).await?;
        if t.as_ref()
            .is_some_and(|t| kelve_store::now() - t.started > STALE)
        {
            let mut view: TryView = t
                .and_then(|t| serde_json::from_str(&t.view).ok())
                .unwrap_or_default();
            view.state = "failed".into();
            view.said = Some("This try stopped as kelve did. Try it again.".into());
            store::set(&mut conn, &id, "failed", &json(&view)).await?;
        } else {
            return Err(ApiError::conflict(
                "A try is running. Wait for it to finish, then try again.",
            ));
        }
    }
    let now = kelve_store::now();
    let starts = store::starts(&mut conn, now - 60 * 60 * 1000).await?;
    if let Some(ms) = tries::wait(&starts, now) {
        return Err(ApiError::new(
            axum::http::StatusCode::TOO_MANY_REQUESTS,
            tries::wait_said(ms),
        ));
    }
    let id = uuid::Uuid::now_v7().simple().to_string();
    let view = TryView {
        id: id.clone(),
        task: task_id.clone(),
        state: if ask.learn { "learning" } else { "writing" }.into(),
        ..TryView::default()
    };
    store::add(
        &mut conn,
        &Try {
            id: id.clone(),
            task: task_id,
            key: String::new(),
            learn: ask.learn,
            agent: String::new(),
            model: String::new(),
            lines: "[]".into(),
            state: view.state.clone(),
            view: json(&view),
            started: now,
            ended: None,
        },
    )
    .await?;
    drop(conn);
    let app2 = app.clone();
    tokio::spawn(async move {
        let _working = app2.working();
        let id = view.id.clone();
        if let Err(e) = drive(&app2, view, task, ask).await {
            tracing::error!(error = ?e, "a try couldn't go on");
            let _ = fail(&app2, &id, "kelve couldn't finish this try. Try it again.").await;
        }
    });
    get(app, &id).await
}

/// A try as the page shows it.
pub async fn get(app: &Shared, id: &str) -> ApiResult<TryView> {
    let mut conn = app.db.acquire().await?;
    let t = store::get(&mut conn, id)
        .await?
        .ok_or_else(|| ApiError::not_found("That try isn't kept any more."))?;
    serde_json::from_str(&t.view).map_err(ApiError::internal)
}

/// The task Compare with standard opens on: the last one tried that
/// taught something, else the sandbox's first.
async fn default_task(app: &Shared) -> ApiResult<String> {
    let mut conn = app.db.acquire().await?;
    for t in store::recent(&mut conn, 50).await? {
        let view: TryView = serde_json::from_str(&t.view).unwrap_or_default();
        if view
            .learnt
            .as_ref()
            .is_some_and(|l| l.added + l.updated > 0)
        {
            return Ok(t.task);
        }
    }
    drop(conn);
    let nodes = crate::sandbox::tree(app).await?;
    nodes
        .iter()
        .find_map(|n| n.task.clone())
        .ok_or_else(|| ApiError::not_found("There's no task to compare on."))
}

fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

/// Keeps the view as it is now, and tells the page.
async fn show(app: &Shared, view: &TryView) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    store::set(&mut conn, &view.id, &view.state, &json(view)).await?;
    drop(conn);
    app.publish(ServerEvent::Try {
        id: view.id.clone(),
    });
    Ok(())
}

async fn fail(app: &Shared, id: &str, said: &str) -> ApiResult<()> {
    let mut view = get(app, id).await?;
    view.state = "failed".into();
    view.said = Some(said.to_string());
    show(app, &view).await
}

// ---------------------------------------------------------------- what was learnt

/// What a task's flow, as kept, taught: each line it added or updated, in
/// full, with its old words where it replaced one and the flow's lines it
/// came from. Empty when it taught nothing yet.
pub async fn learnt(app: &Shared, task: &str) -> ApiResult<LearntView> {
    let mut conn = app.db.acquire().await?;
    let flow = flows::get(&mut conn, task, Whose::You)
        .await?
        .unwrap_or_default();
    let Some(l) = flows::learnt_from(&mut conn, task, &flow).await? else {
        return Ok(LearntView::default());
    };
    let l: Learnt = serde_json::from_value(l).unwrap_or_default();
    learnt_view(&mut conn, &l).await
}

/// What was learnt, as "What Pip learnt" shows it: each kept part's line
/// as it is now (a line changed or taken out since, as it stands), new or
/// updated.
pub async fn learnt_view(conn: &mut kelve_store::Conn, l: &Learnt) -> ApiResult<LearntView> {
    // The lines a part replaced, by the line that replaced them.
    let mut old: std::collections::HashMap<i64, String> = std::collections::HashMap::new();
    for r in &l.replaced {
        if let Some(line) = lines::one(conn, *r).await?
            && let kelve_core::line::State::Replaced { by, .. } = line.state
        {
            old.insert(by, line.sentence);
        }
    }
    let mut out = LearntView {
        left: l.left.clone(),
        ..LearntView::default()
    };
    let mut seen = Vec::new();
    for part in &l.kept {
        if seen.contains(&part.line) {
            continue;
        }
        seen.push(part.line);
        // Where it stands now: one the person changed since is followed
        // to their words.
        let mut id = part.line;
        let mut line = None;
        for _ in 0..16 {
            let Some(found) = lines::one(conn, id).await? else {
                break;
            };
            match found.state {
                kelve_core::line::State::Replaced { by, .. } if by != id => {
                    id = by;
                    line = Some(found);
                }
                _ => {
                    line = Some(found);
                    break;
                }
            }
        }
        let Some(line) = line else {
            continue;
        };
        let (is, before) = if let Some(was) = old.get(&part.line) {
            ("updated", Some(was.clone()))
        } else if l.same.contains(&part.line) {
            ("updated", None)
        } else {
            ("new", None)
        };
        if is == "new" {
            out.added += 1;
        } else {
            out.updated += 1;
        }
        let mut view = crate::persona::line_view(&line);
        view.count = counted(conn, &line).await?;
        out.lines.push(LearntLine {
            line: view,
            is: is.into(),
            old: before,
            from: part.lines.clone(),
        });
    }
    Ok(out)
}

/// How a line's been used, said plainly (`core::followed::counted`).
pub async fn counted(
    conn: &mut kelve_store::Conn,
    l: &kelve_core::line::Line,
) -> ApiResult<String> {
    let checks = kelve_core::followed::Check::of(l).is_some();
    let (judged, followed) = kelve_store::followed::by_line(conn)
        .await?
        .into_iter()
        .find(|(id, _, _)| *id == l.id)
        .map_or((0, 0), |(_, j, f)| (j, f));
    Ok(kelve_core::followed::counted(
        checks,
        l.used.given,
        judged,
        followed,
    ))
}

// ---------------------------------------------------------------- driving a try

/// Who runs a pair: the person's agent (and, for one that runs through
/// another's command line, that one), as its adapter says.
struct Chosen {
    agent: Agent,
    runs: Agent,
    headless: &'static Headless,
}

async fn drive(
    app: &Shared,
    mut view: TryView,
    task: std::sync::Arc<Task>,
    ask: TryIn,
) -> ApiResult<()> {
    // Learnt lines first.
    let mut taught: Vec<u32> = Vec::new();
    if ask.learn {
        match crate::jobs::learn_from_flow(app, &task.id).await {
            Ok(l) => {
                taught = l.kept.iter().flat_map(|k| k.lines.clone()).collect();
                let mut conn = app.db.acquire().await?;
                view.learnt = Some(learnt_view(&mut conn, &l).await?);
            }
            Err(e) => {
                let said = ApiError::from(e).message;
                view.state = "failed".into();
                view.said = Some(said);
                return show(app, &view).await;
            }
        }
    } else {
        let mut conn = app.db.acquire().await?;
        let flow = flows::get(&mut conn, &task.id, Whose::You)
            .await?
            .unwrap_or_default();
        if let Some(l) = flows::learnt_from(&mut conn, &task.id, &flow).await? {
            let l: Learnt = serde_json::from_value(l).unwrap_or_default();
            taught = l.kept.iter().flat_map(|k| k.lines.clone()).collect();
        }
    }
    view.state = "writing".into();
    show(app, &view).await?;

    // Who runs it.
    let consent = crate::settings::Settings::read(&mut *app.db.acquire().await?)
        .await?
        .start_agent;
    let chosen = if ask.fallback {
        Err(String::new())
    } else if !consent {
        Err(tries::OFF.to_string())
    } else {
        choose(app).await
    };
    let mut conn = app.db.acquire().await?;
    let flow = flows::get(&mut conn, &task.id, Whose::You)
        .await?
        .unwrap_or_else(|| task.standard.clone());
    let live = lines::live(&mut conn).await?;
    let core = crate::persona::spoken(&mut conn).await?.core;
    drop(conn);
    let mut keyed: Vec<(i64, &str)> = live.iter().map(|l| (l.id, l.sentence.as_str())).collect();
    keyed.push((0, &core));
    let (agent_name, model) = match &chosen {
        Ok(c) => (c.runs.name().to_string(), default_model(app, c)),
        Err(_) => ("kelve".to_string(), String::new()),
    };
    let key = tries::key(&task.id, &flow, &keyed, &agent_name, &model);
    let ids: Vec<i64> = live.iter().map(|l| l.id).collect();
    let mut conn = app.db.acquire().await?;
    store::keyed(&mut conn, &view.id, &key, &agent_name, &model, &json(&ids)).await?;
    // The same pair, made already: at once, and not counted among the
    // runs an hour, since nothing ran.
    if let Some(done) = store::done_by_key(&mut conn, &key).await? {
        let before: TryView = serde_json::from_str(&done.view).unwrap_or_default();
        store::keyed(&mut conn, &view.id, &key, "", &model, &json(&ids)).await?;
        drop(conn);
        view.situation = before.situation.or(view.situation);
        view.agent = before.agent;
        view.fallback = before.fallback;
        view.without = before.without;
        view.with = before.with;
        view.said = before.said;
        view.state = "done".into();
        return show(app, &view).await;
    }
    drop(conn);
    // The situation: the task's twin, else one the person's model writes.
    let (twin, written) = match tries::twin_of(&task) {
        Some(t) => (t.clone(), false),
        None => match write_twin(app, &task).await {
            Ok(t) => (t, true),
            Err(said) => {
                view.state = "failed".into();
                view.said = Some(said);
                return show(app, &view).await;
            }
        },
    };
    let situation = Situation::of(&twin);
    view.situation = Some(SituationView {
        title: situation.title.clone(),
        text: situation.text.clone(),
        written,
    });
    view.state = "running".into();
    let person = parse(&flow, &task.names());
    match chosen {
        Ok(c) => {
            view.agent = tries::named(
                c.agent.shown(),
                (!model.is_empty()).then_some(model.as_str()),
            );
            show(app, &view).await?;
            pair(app, view, &c, &situation, &person, &taught).await
        }
        Err(why) => {
            view.fallback = true;
            view.agent = tries::FALLBACK.to_string();
            if !why.is_empty() {
                view.said = Some(why);
            }
            show(app, &view).await?;
            fallback(app, view, &twin, &person, &taught).await
        }
    }
}

/// The situation, written by the person's model from the task, checked.
/// What to say when it can't be.
async fn write_twin(app: &Shared, task: &std::sync::Arc<Task>) -> Result<Twin, String> {
    if !model::ready(app).await {
        return Err(
            "This task has no situation like it to run on, and kelve's model writes one with your key: give it one in Settings."
                .into(),
        );
    }
    let check_task = task.clone();
    let value = model::ask(
        app,
        model::Job {
            name: jobs::TWIN,
            material: jobs::twin_material(task),
            check: Box::new(move |v| {
                let twin: Twin = serde_json::from_value(v.clone()).map_err(|_| {
                    "Answer with title, situation, people and files, in the shape given."
                        .to_string()
                })?;
                tries::check_twin(&check_task, &twin)
            }),
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    serde_json::from_value(value)
        .map_err(|_| "kelve's model wrote a situation kelve can't read. Try again.".into())
}

// ---------------------------------------------------------------- the person's agent

/// The `PATH` a run gets: kelve's setting, else the person's login
/// shell's, read once.
fn agent_path(app: &Shared) -> String {
    static LOGIN: OnceLock<String> = OnceLock::new();
    if let Some(p) = &app.config.agent_path {
        return p.clone();
    }
    LOGIN
        .get_or_init(|| {
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
            std::process::Command::new(shell)
                .args(["-l", "-c", "printf %s \"$PATH\""])
                .stdin(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .filter(|p| !p.is_empty())
                .unwrap_or_else(|| std::env::var("PATH").unwrap_or_default())
        })
        .clone()
}

/// A command on a `PATH`, if it's there.
fn found(command: &str, path: &str) -> Option<PathBuf> {
    std::env::split_paths(path).find_map(|d| {
        let p = d.join(command);
        p.is_file().then_some(p)
    })
}

/// The person's agent to run: the connected one Try it works best with
/// that can be run here, or why none can, in a sentence.
async fn choose(app: &Shared) -> Result<Chosen, String> {
    let places = Places::of(&app.config);
    let mut connected: Vec<Agent> = Agent::ALL
        .into_iter()
        .filter(|a| crate::hooks::connected(*a, &places))
        .collect();
    connected.sort_by_key(|a| (a.verdict(), a.adapter().works));
    if connected.is_empty() {
        return Err(
            "kelve isn't connected to a coding agent here. Run `kelve setup`, then try again."
                .into(),
        );
    }
    let mut first_why = None;
    for agent in connected {
        match runnable(app, agent).await {
            Ok(c) => return Ok(c),
            Err(why) => {
                first_why.get_or_insert(why);
            }
        }
    }
    Err(first_why.unwrap_or_default())
}

/// Whether kelve can run an agent here: its command, a reader for its
/// runs, a sandbox on this system, and a sign-in or key. Why not, in a
/// sentence.
async fn runnable(app: &Shared, agent: Agent) -> Result<Chosen, String> {
    let path = agent_path(app);
    let (runs, headless) = match agent.headless() {
        Some(h) => (agent, h),
        None => match agent.runs_through() {
            Some(other) if found(other.headless().map_or("", |h| h.program), &path).is_some() => {
                (other, other.headless().ok_or_default()?)
            }
            _ => {
                return Err(format!(
                    "{} can't be run with no one at it, so Try it uses your model in kelve's own agent.",
                    agent.shown()
                ));
            }
        },
    };
    if headless.transcript.reader == Reader::None {
        return Err(format!(
            "kelve can't read {}'s runs yet, so Try it uses your model in kelve's own agent.",
            runs.shown()
        ));
    }
    match headless.sandbox.on(System::this()) {
        Confined::Own => {}
        Confined::Kelve => {
            let tool = if System::this() == System::MacOs {
                "sandbox-exec"
            } else {
                "bwrap"
            };
            if found(tool, &format!("/usr/bin:/bin:{path}")).is_none() {
                return Err(format!(
                    "kelve runs {} in a sandbox of its own, which needs {tool}: install it, then try again.",
                    runs.shown()
                ));
            }
        }
        Confined::Wsl => {
            return Err(format!(
                "On Windows, {} runs in a sandbox only inside WSL2: run kelve there to try it.",
                runs.shown()
            ));
        }
        Confined::No => {
            return Err(format!(
                "kelve can't run {} in a sandbox on this system.",
                runs.shown()
            ));
        }
    }
    if found(headless.program, &path).is_none() {
        return Err(format!(
            "kelve can't find `{}` where your shell looks for commands. Install {}, then try again.",
            headless.program,
            runs.shown()
        ));
    }
    if let Billing::Key(var) = headless.sign_in.billing
        && std::env::var(var).map_or(true, |v| v.trim().is_empty())
    {
        return Err(headless.sign_in.how.to_string());
    }
    if let Some((program, args)) = headless.sign_in.probe.split_first() {
        let mut probe = Command::new(found(program, &path).unwrap_or_else(|| program.into()));
        probe.args(args);
        clean_env(&mut probe, app, runs, &path, None, &std::env::temp_dir());
        let out = tokio::time::timeout(Duration::from_secs(15), probe.output()).await;
        let said = match out {
            Ok(Ok(o)) => format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            )
            .to_lowercase(),
            _ => String::new(),
        };
        if headless
            .sign_in
            .signed_out
            .iter()
            .any(|s| said.contains(&s.to_lowercase()))
        {
            return Err(headless.sign_in.how.to_string());
        }
    }
    Ok(Chosen {
        agent,
        runs,
        headless,
    })
}

trait OrDefault<T> {
    fn ok_or_default(self) -> Result<T, String>;
}

impl<T> OrDefault<T> for Option<T> {
    fn ok_or_default(self) -> Result<T, String> {
        self.ok_or_else(String::new)
    }
}

/// The agent's own folder, where it keeps its settings and sessions.
fn agent_root(app: &Shared, agent: Agent) -> PathBuf {
    Places::of(&app.config).root(agent)
}

/// The person's default model for the agent, where its settings say:
/// part of what a pair is kept by. Empty where kelve can't tell.
fn default_model(app: &Shared, c: &Chosen) -> String {
    let Some((file, key)) = c.headless.model.default_at else {
        return String::new();
    };
    let text = std::fs::read_to_string(agent_root(app, c.runs).join(file)).unwrap_or_default();
    if file.ends_with(".toml") {
        return text
            .lines()
            .find_map(|l| {
                let (k, v) = l.split_once('=')?;
                (k.trim() == key).then(|| v.trim().trim_matches('"').to_string())
            })
            .unwrap_or_default();
    }
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let pointer = format!("/{}", key.replace('.', "/"));
    v.pointer(&pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// A clean environment for a run: kelve's own few plain variables, the
/// person's `PATH`, `TMPDIR` the run's, `HOME` the agents' home (or the
/// run's own), the agent's own folder where the person moved it, and its
/// key where it runs only on one.
fn clean_env(
    command: &mut Command,
    app: &Shared,
    agent: Agent,
    path: &str,
    home: Option<&Path>,
    tmp: &Path,
) {
    command.env_clear();
    for k in tries::KEPT_ENV {
        if let Ok(v) = std::env::var(k) {
            command.env(k, v);
        }
    }
    command.env("PATH", path);
    command.env("HOME", home.unwrap_or(&app.config.agents_home));
    command.env("TMPDIR", tmp);
    if agent == Agent::Claude {
        if app.config.claude_dir != app.config.agents_home.join(".claude") {
            command.env("CLAUDE_CONFIG_DIR", &app.config.claude_dir);
        }
    } else if let Some(var) = agent.adapter().root.var
        && let Ok(v) = std::env::var(var)
    {
        command.env(var, v);
    }
    if let Some(Billing::Key(var)) = agent.headless().map(|h| h.sign_in.billing)
        && let Ok(v) = std::env::var(var)
    {
        command.env(var, v);
    }
}

/// A word for a shell, quoted.
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// What one run left: its events, its session, what it said of its model
/// and cost, how long it took, and how it ended.
#[derive(Default)]
struct Ran {
    events: Vec<Event>,
    session: Option<String>,
    model: Option<String>,
    seconds: i64,
    cost: Option<String>,
    error: Option<String>,
    /// Where it kept what it did: its transcript, to take out after.
    transcript: Option<PathBuf>,
}

/// Where one run works and what's written beside it.
struct Place {
    work: PathBuf,
    tmp: PathBuf,
    home: Option<PathBuf>,
    out: PathBuf,
}

/// Runs the pair at once, reads each into a flow, checks kelve's hook ran
/// in the run with kelve, marks what follows the person's flow, and takes
/// the runs out.
async fn pair(
    app: &Shared,
    mut view: TryView,
    c: &Chosen,
    situation: &Situation,
    person: &kelve_core::flow::Flow,
    taught: &[u32],
) -> ApiResult<()> {
    let dir = app.config.data.join(tries::ROOT).join(&view.id);
    // The run without kelve, shown as soon as it's read, while the other
    // may still be going: it needs nothing from it.
    let early = view.clone();
    let plain = async {
        let ran = run_side(app, &view.id, &dir, c, Side::Without, situation).await;
        if let Ok(r) = &ran
            && r.error.is_none()
        {
            let mut v = early;
            if let Some(model) = r.model.as_deref() {
                v.agent = tries::named(c.agent.shown(), Some(model));
            }
            let work = dir.join(Side::Without.folder()).display().to_string();
            v.without = Some(run_view(tries::WITHOUT, r, c.runs, &work, &[], None));
            if let Err(e) = show(app, &v).await {
                tracing::warn!(error = ?e, "the run without kelve couldn't be shown early");
            }
        }
        ran
    };
    let (without, with) = tokio::join!(
        plain,
        run_side(app, &view.id, &dir, c, Side::With, situation),
    );
    let without = without.unwrap_or_else(|e| Ran {
        error: Some(e),
        ..Ran::default()
    });
    let with = with.unwrap_or_else(|e| Ran {
        error: Some(e),
        ..Ran::default()
    });
    let mut conn = app.db.acquire().await?;
    let sessions = store::sessions(&mut conn, &view.id).await?;
    let hooked: Vec<String> = sessions
        .iter()
        .filter(|(_, side, _)| side == "with")
        .map(|(s, _, _)| s.clone())
        .collect();
    let mut gifts = Vec::new();
    for s in &hooked {
        gifts.extend(kept::given_to(&mut conn, s).await?);
    }
    // Cursor's transcript has no call ids or results: kelve's own log of
    // the run, where its hook kept it.
    let mut with = with;
    if c.runs == Agent::Cursor
        && let Some(s) = hooked.first()
    {
        let logged = kelve_store::session_log::events(&mut conn, s).await?;
        if !logged.is_empty() {
            with.events = logged;
        }
    }
    let p = kelve_store::persona::get(&mut conn).await?;
    drop(conn);
    if let Some(model) = with.model.as_deref().or(without.model.as_deref()) {
        view.agent = tries::named(c.agent.shown(), Some(model));
    }
    // Where each run worked, as the agent saw it (macOS's /private
    // included), read while the folders are there: a step's paths are
    // taken as relative to it.
    let works: Vec<String> = [Side::Without, Side::With]
        .iter()
        .map(|s| {
            let at = dir.join(s.folder());
            std::fs::canonicalize(&at)
                .unwrap_or(at)
                .display()
                .to_string()
        })
        .collect();
    cleanup(app, &dir, c, &[&without, &with], &view.id).await;
    if hooked.is_empty() && with.error.is_none() {
        let what = c
            .agent
            .adapter()
            .then
            .unwrap_or("Run `kelve setup` to connect it again, then try again.");
        view.state = "failed".into();
        view.said = Some(format!(
            "kelve's hook didn't run in {}'s run with kelve, so there's nothing to compare. {what}",
            c.runs.shown()
        ));
        return show(app, &view).await;
    }
    view.without = Some(run_view(
        tries::WITHOUT,
        &without,
        c.runs,
        &works[0],
        &[],
        None,
    ));
    let label = if p.name.trim().is_empty() {
        "With kelve".to_string()
    } else {
        p.name.clone()
    };
    view.with = Some(run_view(
        &label,
        &with,
        c.runs,
        &works[1],
        &gifts,
        Some((person, taught)),
    ));
    view.state = "done".into();
    show(app, &view).await
}

/// Makes a run's copy of the situation, as a git repository with one
/// commit where git is here, and what's written beside it.
fn make_place(
    dir: &Path,
    side: Side,
    situation: &Situation,
    git: Option<&Path>,
) -> Result<Place, String> {
    let failed = |e: std::io::Error| format!("kelve couldn't make a folder for the run: {e}.");
    let work = dir.join(side.folder());
    let tmp = dir.join(format!("tmp-{}", side.folder()));
    std::fs::create_dir_all(&work).map_err(failed)?;
    std::fs::create_dir_all(&tmp).map_err(failed)?;
    for (path, text) in &situation.files {
        let to = work.join(path);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(failed)?;
        }
        std::fs::write(&to, text).map_err(failed)?;
    }
    let work = std::fs::canonicalize(&work).map_err(failed)?;
    let tmp = std::fs::canonicalize(&tmp).map_err(failed)?;
    if let Some(git) = git {
        for args in [
            &["init", "-q"][..],
            &["add", "-A"],
            &[
                "-c",
                "user.name=kelve",
                "-c",
                "user.email=kelve@localhost",
                "commit",
                "-q",
                "-m",
                "The situation",
            ],
        ] {
            let _ = std::process::Command::new(git)
                .args(args)
                .current_dir(&work)
                .env_clear()
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("HOME", &tmp)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        }
    }
    Ok(Place {
        work,
        tmp,
        home: None,
        out: dir.join(format!("{}.out", side.folder())),
    })
}

/// One run, and its goings on while it asks the made-up person something.
async fn run_side(
    app: &Shared,
    id: &str,
    dir: &Path,
    c: &Chosen,
    side: Side,
    situation: &Situation,
) -> Result<Ran, String> {
    let path = agent_path(app);
    let mut place = make_place(dir, side, situation, found("git", &path).as_deref())?;
    let h = c.headless;
    let kelve = app.config.kelve.display().to_string();
    let mut env_vars = vec![
        (
            "KELVE_DATA".to_string(),
            app.config.data.display().to_string(),
        ),
        (
            "KELVE_SECRET_FILE".to_string(),
            app.config.secret_file.display().to_string(),
        ),
    ];
    if let Ok(store) = std::env::var("KELVE_STORE") {
        env_vars.push(("KELVE_STORE".into(), store));
    }
    let hook = format!(
        "{} KELVE_TRY={} {} moment --agent {}",
        env_vars
            .iter()
            .map(|(k, v)| format!("{k}={}", quote(v)))
            .collect::<Vec<_>>()
            .join(" "),
        quote(id),
        quote(&kelve),
        c.runs.name()
    );
    let mcp = vec![kelve.clone(), "mcp".to_string()];
    let with_env = |mut v: Value| {
        if let Some(server) = v.pointer_mut("/mcpServers/kelve")
            && let Some(o) = server.as_object_mut()
        {
            let env: serde_json::Map<String, Value> = env_vars
                .iter()
                .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                .collect();
            o.insert("env".into(), Value::Object(env));
        }
        v
    };
    let write = |name: &str, v: &Value| -> Result<String, String> {
        let p = dir.join(name);
        std::fs::write(&p, serde_json::to_string_pretty(v).unwrap_or_default())
            .map_err(|e| format!("kelve couldn't write the run's settings: {e}."))?;
        Ok(p.display().to_string())
    };
    let mut settings = None;
    let mut mcp_file = None;
    let mut extra = Vec::new();
    match h.files {
        Files::None => {}
        Files::Claude => {
            settings = Some(write(
                &format!("{}.settings.json", side.folder()),
                &headless::run_settings(c.runs, side, &hook),
            )?);
            mcp_file = Some(write(
                &format!("{}.mcp.json", side.folder()),
                &with_env(headless::run_mcp(side, &mcp)),
            )?);
        }
        Files::Mcp => {
            mcp_file = Some(write(
                &format!("{}.mcp.json", side.folder()),
                &with_env(headless::run_mcp(side, &mcp)),
            )?);
        }
        Files::Codex => extra = headless::codex_overrides(side, &mcp),
        Files::RunHome => {
            let home = dir.join(format!("home-{}", side.folder()));
            let dot = home.join(c.runs.adapter().root.home);
            std::fs::create_dir_all(&dot)
                .map_err(|e| format!("kelve couldn't make the run's home: {e}."))?;
            if side == Side::With {
                let hooks = headless::run_home_hooks(c.runs, &hook)?;
                let text = serde_json::to_string_pretty(&hooks).unwrap_or_default();
                if !headless::reads_as_cursor_does(&text) {
                    return Err(format!(
                        "{} would read kelve's hooks file wrongly, so the run can't have kelve.",
                        c.runs.shown()
                    ));
                }
                std::fs::write(dot.join("hooks.json"), text).map_err(|e| e.to_string())?;
                std::fs::write(
                    dot.join("mcp.json"),
                    serde_json::to_string_pretty(&with_env(headless::run_mcp(side, &mcp)))
                        .unwrap_or_default(),
                )
                .map_err(|e| e.to_string())?;
            }
            // Its sign-in, in the login keychain, found through HOME.
            #[cfg(target_os = "macos")]
            {
                let keychains = app.config.agents_home.join("Library").join("Keychains");
                if keychains.is_dir() {
                    let lib = home.join("Library");
                    let _ = std::fs::create_dir_all(&lib);
                    let _ = std::os::unix::fs::symlink(&keychains, lib.join("Keychains"));
                }
            }
            place.home = Some(home);
        }
    }
    let session = (h
        .run
        .iter()
        .any(|g| g.iter().any(|p| p.contains("{session}"))))
    .then(|| uuid::Uuid::now_v7().hyphenated().to_string());
    let work = place.work.display().to_string();
    let mut ran = Ran::default();
    let started = Instant::now();
    let prompt = situation.request();
    let mut answers = 0;
    let mut resume: Option<(String, String)> = None;
    loop {
        let run = Run {
            prompt: &prompt,
            dir: &work,
            session: session.as_deref(),
            settings: settings.as_deref(),
            mcp: mcp_file.as_deref(),
            model: None,
            budget: Some(headless::BUDGET),
            resume: resume.as_ref().map(|(i, a)| (i.as_str(), a.as_str())),
            extra: extra.clone(),
        };
        let inv = h.invocation(side, &run);
        let said = launch(app, c, &place, &path, &inv.program, &inv.args).await?;
        read_stream(&said, c, &mut ran);
        ran.session = ran.session.clone().or_else(|| session.clone());
        ran.events = events_of(app, c, side, id, &place, &mut ran).await;
        let last = ran
            .events
            .iter()
            .rev()
            .find(|e| matches!(e.kind, Some(Kind::Words | Kind::TurnEnd)))
            .and_then(|e| e.text.clone())
            .unwrap_or_default();
        if ran.error.is_some() || answers >= tries::MOST_ANSWERS || !tries::asks(&last) {
            break;
        }
        let Some(s) = ran.session.clone() else {
            break;
        };
        answers += 1;
        resume = Some((s, tries::answer(situation, &last)));
    }
    ran.seconds = i64::try_from(started.elapsed().as_secs()).unwrap_or_default();
    Ok(ran)
}

/// Starts one invocation in its place, confined as its adapter says, and
/// waits for it, for `LONGEST_RUN` at most: what it printed this time.
async fn launch(
    app: &Shared,
    c: &Chosen,
    place: &Place,
    path: &str,
    program: &str,
    args: &[String],
) -> Result<String, String> {
    let program_path = found(program, path).unwrap_or_else(|| program.into());
    let (program, args): (PathBuf, Vec<String>) = match c.headless.sandbox.on(System::this()) {
        Confined::Kelve => {
            let root = place
                .home
                .clone()
                .unwrap_or_else(|| agent_root(app, c.runs));
            let writes = [
                place.work.display().to_string(),
                place.tmp.display().to_string(),
                root.display().to_string(),
            ];
            let writes: Vec<&str> = writes.iter().map(String::as_str).collect();
            let deny: Vec<String> = headless::DENY_READ
                .iter()
                .map(|d| d.replacen('~', &app.config.agents_home.display().to_string(), 1))
                .collect();
            let deny: Vec<&str> = deny.iter().map(String::as_str).collect();
            let mut all = Vec::new();
            if System::this() == System::MacOs {
                all.extend(["-p".to_string(), tries::seatbelt(&writes, &deny)]);
                all.push(program_path.display().to_string());
                all.extend(args.iter().cloned());
                (PathBuf::from("/usr/bin/sandbox-exec"), all)
            } else {
                all.extend(tries::bubblewrap(&writes, &deny));
                all.push(program_path.display().to_string());
                all.extend(args.iter().cloned());
                (
                    found("bwrap", &format!("/usr/bin:/bin:{path}"))
                        .unwrap_or_else(|| "bwrap".into()),
                    all,
                )
            }
        }
        _ => (program_path, args.to_vec()),
    };
    let mut command = Command::new(&program);
    command.args(&args).current_dir(&place.work);
    clean_env(
        &mut command,
        app,
        c.runs,
        path,
        place.home.as_deref(),
        &place.tmp,
    );
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    command.process_group(0);
    let child = command
        .spawn()
        .map_err(|e| format!("kelve couldn't start {}: {e}.", c.runs.shown()))?;
    let out = tokio::time::timeout(
        Duration::from_secs(tries::LONGEST_RUN),
        child.wait_with_output(),
    )
    .await;
    match out {
        Ok(Ok(o)) => {
            let text = String::from_utf8_lossy(&o.stdout).to_string();
            let mut all = std::fs::read_to_string(&place.out).unwrap_or_default();
            all.push_str(&text);
            let _ = std::fs::write(&place.out, all);
            if !o.status.success() && text.trim().is_empty() {
                let err = String::from_utf8_lossy(&o.stderr);
                tracing::info!(agent = c.runs.name(), status = ?o.status.code(), said = %kelve_core::text::clip(&kelve_core::redact::redact(&err), 400), "a run of the person's agent ended with nothing");
                return Err(format!(
                    "{} stopped before it began. Check it runs in a terminal, then try again.",
                    c.runs.shown()
                ));
            }
            Ok(text)
        }
        Ok(Err(e)) => Err(format!("kelve lost {} as it ran: {e}.", c.runs.shown())),
        Err(_) => Err(format!(
            "{} took longer than {} minutes, so kelve stopped it.",
            c.runs.shown(),
            tries::LONGEST_RUN / 60
        )),
    }
}

/// What a run's stream says of itself: its session, its model, what it
/// cost or the tokens it used, and whether it ended in an error.
fn read_stream(text: &str, c: &Chosen, ran: &mut Ran) {
    let mut tokens: i64 = 0;
    for v in text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        if ran.session.is_none() {
            ran.session = ["session_id", "thread_id", "sessionId", "chat_id"]
                .iter()
                .find_map(|k| v.get(*k).and_then(Value::as_str))
                .map(str::to_string);
        }
        if let Some((pointer, kind, sub)) = c.headless.model.reported
            && v.get("type").and_then(Value::as_str) == Some(kind)
            && v.get("subtype").and_then(Value::as_str) == Some(sub)
            && let Some(m) = v.pointer(pointer).and_then(Value::as_str)
        {
            ran.model = Some(m.to_string());
        }
        match v.get("type").and_then(Value::as_str) {
            Some("result") => {
                // A run can say `success` and still have failed.
                if v.get("is_error").and_then(Value::as_bool) == Some(true) {
                    ran.error = Some(format!("{} ended with an error.", c.runs.shown()));
                }
                // Claude Code's cost is the conversation's so far: the last
                // one is the run's.
                if let Some(cost) = v.get("total_cost_usd").and_then(Value::as_f64) {
                    ran.cost = Some(format!("${cost:.2}"));
                }
                if let Some(u) = v.get("usage") {
                    tokens += usage_tokens(u);
                }
            }
            Some("turn.completed") => {
                // Codex's is the thread's so far.
                if let Some(u) = v.get("usage") {
                    tokens = usage_tokens(u);
                }
            }
            Some("turn.failed") => {
                ran.error = Some(format!("{} ended with an error.", c.runs.shown()));
            }
            _ => {}
        }
    }
    if ran.cost.is_none() && tokens > 0 {
        ran.cost = Some(format!("{tokens} tokens"));
    }
}

fn usage_tokens(u: &Value) -> i64 {
    [
        "input_tokens",
        "output_tokens",
        "inputTokens",
        "outputTokens",
    ]
    .iter()
    .filter_map(|k| u.get(*k).and_then(Value::as_i64))
    .sum()
}

/// A run's events, read with its adapter's reader: its session's file,
/// found from its folder, else where its hook said, else by looking where
/// the agent keeps them; or its stream.
async fn events_of(
    app: &Shared,
    c: &Chosen,
    side: Side,
    id: &str,
    place: &Place,
    ran: &mut Ran,
) -> Vec<Event> {
    let root = place
        .home
        .as_ref()
        .map(|h| h.join(c.runs.adapter().root.home))
        .unwrap_or_else(|| agent_root(app, c.runs));
    let work = place.work.display().to_string();
    let path = match c.headless.transcript.reader {
        Reader::None => return Vec::new(),
        Reader::Stream(format) => {
            return tokio::task::spawn_blocking({
                let out = place.out.clone();
                move || kelve_engine::transcript::read_as(format, &out)
            })
            .await
            .unwrap_or_default();
        }
        Reader::Session(_) => {
            let from_dir = c.headless.transcript.at.and_then(|at| {
                headless::transcript_path(at, &work, ran.session.as_deref().unwrap_or_default())
                    .map(|p| root.join(p))
            });
            let from_hook = async {
                let mut conn = app.db.acquire().await.ok()?;
                store::sessions(&mut conn, id)
                    .await
                    .ok()?
                    .into_iter()
                    .filter(|(_, s, _)| s == side.folder())
                    .find_map(|(_, _, t)| t.map(PathBuf::from))
            };
            match from_dir.filter(|p| p.is_file()) {
                Some(p) => Some(p),
                None => match from_hook.await {
                    Some(p) => Some(p),
                    None => look_for(&root, &work).await,
                },
            }
        }
    };
    let Some(path) = path else {
        return Vec::new();
    };
    if c.runs == Agent::Codex && ran.model.is_none() {
        ran.model = kelve_engine::transcript::codex_model(&path);
    }
    ran.transcript = Some(path.clone());
    let agent = c.runs;
    tokio::task::spawn_blocking(move || kelve_engine::transcript::read(agent, &path, 0))
        .await
        .unwrap_or_default()
}

/// A session's file for a run, by looking: the newest JSONL file under the
/// agent's folder written in the last hour that names the run's folder.
async fn look_for(root: &Path, work: &str) -> Option<PathBuf> {
    let root = root.to_path_buf();
    let work = work.to_string();
    tokio::task::spawn_blocking(move || {
        let since = std::time::SystemTime::now() - Duration::from_secs(60 * 60);
        let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
        let mut stack = vec![(root, 0)];
        while let Some((dir, depth)) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for e in entries.flatten() {
                let p = e.path();
                let Ok(meta) = e.metadata() else {
                    continue;
                };
                if meta.is_dir() && depth < 6 {
                    stack.push((p, depth + 1));
                } else if p.extension().is_some_and(|x| x == "jsonl")
                    && let Ok(at) = meta.modified()
                    && at >= since
                    && best.as_ref().is_none_or(|(b, _)| at > *b)
                    && names_folder(&p, &work)
                {
                    best = Some((at, p));
                }
            }
        }
        best.map(|(_, p)| p)
    })
    .await
    .ok()
    .flatten()
}

/// Whether a session's file names the run's folder near its start.
fn names_folder(path: &Path, work: &str) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = vec![0; 16 * 1024];
    let n = f.read(&mut head).unwrap_or(0);
    let head = String::from_utf8_lossy(&head[..n]);
    head.contains(work) || head.contains(&work.replace("/private/", "/"))
}

/// A run as the page shows it: its flow, with kelve's lines where it gave
/// them in the run with kelve, and the steps that do what the person's
/// flow does at the same moment marked.
fn run_view(
    label: &str,
    ran: &Ran,
    agent: Agent,
    work: &str,
    gifts: &[kelve_store::persona::Gave],
    person: Option<(&kelve_core::flow::Flow, &[u32])>,
) -> TryRun {
    let work =
        std::fs::canonicalize(work).map_or_else(|_| work.to_string(), |p| p.display().to_string());
    let read: Vec<(kelve_core::session::FlowLine, Option<String>)> = ran
        .events
        .iter()
        .filter_map(|e| as_flow(e, Some(agent), Some(&work)).map(|l| (l, e.call.clone())))
        .collect();
    let logged: Vec<Logged> = read
        .iter()
        .map(|(l, _)| Logged {
            kind: l.kind,
            text: &l.text,
            failed: l.failed,
        })
        .collect();
    let marks = person.map_or_else(Vec::new, |(flow, taught)| {
        tries::marks(flow, taught, &logged)
    });
    // kelve's lines, before the step they were given at, or after the last
    // one by then.
    let mut at: Vec<(usize, String)> = Vec::new();
    for g in gifts
        .iter()
        .filter(|g| g.line != kelve_core::persona::CHARACTER)
    {
        let place = g
            .call
            .as_deref()
            .and_then(|c| read.iter().position(|(_, call)| call.as_deref() == Some(c)))
            .unwrap_or_else(|| {
                read.iter()
                    .rposition(|(l, _)| l.at.is_some_and(|t| t <= g.at))
                    .map_or(0, |i| i + 1)
            });
        at.push((place, format!("line {}", g.line)));
    }
    let mut lines = Vec::new();
    for i in 0..=read.len() {
        let here: Vec<&String> = at.iter().filter(|(p, _)| *p == i).map(|(_, t)| t).collect();
        if !here.is_empty() {
            lines.push(TryLine {
                n: u32::try_from(lines.len() + 1).unwrap_or(u32::MAX),
                kind: "kelve".into(),
                text: format!("kelve gave {} of your lines", here.len()),
                ..TryLine::default()
            });
        }
        let Some((l, _)) = read.get(i) else {
            continue;
        };
        let theirs = marks
            .iter()
            .find(|m| m.n == u32::try_from(i + 1).unwrap_or(0))
            .map(|m| m.line);
        lines.push(TryLine {
            n: u32::try_from(lines.len() + 1).unwrap_or(u32::MAX),
            kind: l.kind.to_string(),
            text: l.text.clone(),
            back: l.back.clone(),
            failed: l.failed,
            theirs,
        });
    }
    TryRun {
        label: label.to_string(),
        lines,
        seconds: ran.seconds,
        cost: ran.cost.clone(),
        error: ran.error.clone(),
    }
}

/// Takes out the runs: their copies and what kelve wrote beside them, what
/// the agent keeps of each where kelve knows where, any process the agent
/// left running for their folders, and their sessions in kelve's own log.
async fn cleanup(app: &Shared, dir: &Path, c: &Chosen, runs: &[&Ran], id: &str) {
    let root = agent_root(app, c.runs);
    for (side, ran) in [Side::Without, Side::With].iter().zip(runs) {
        let work = dir.join(side.folder());
        let work = std::fs::canonicalize(&work)
            .map_or_else(|_| work.display().to_string(), |p| p.display().to_string());
        let session = ran.session.clone().unwrap_or_default();
        for leave in c.headless.transcript.leaves {
            if let Some(rel) = headless::transcript_path(leave, &work, &session) {
                remove(&root.join(rel));
            }
        }
        // Its session's file, where it's in the agent's own folder.
        if let Some(t) = &ran.transcript
            && t.starts_with(&root)
        {
            remove(t);
        }
        #[cfg(unix)]
        {
            // A worker the agent left running for the run's folder
            // (Cursor's), named by it.
            let _ = Command::new("pkill")
                .args(["-f", &work])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .await;
        }
    }
    remove(dir);
    if let Ok(mut conn) = app.db.acquire().await
        && let Err(e) = store::forget_sessions(&mut conn, id).await
    {
        tracing::warn!(error = %e, "couldn't take a try's runs out of the log");
    }
}

fn remove(p: &Path) {
    let gone = if p.is_dir() && !p.is_symlink() {
        std::fs::remove_dir_all(p)
    } else {
        std::fs::remove_file(p)
    };
    if let Err(e) = gone
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(path = %p.display(), error = %e, "couldn't take out what a try left");
    }
}

// ---------------------------------------------------------------- the fallback

/// The person's model, in kelve's own agent: it writes the flow it would
/// follow on the situation twice, once with nothing of theirs and once
/// with their lines and character. Labelled so wherever it's shown.
async fn fallback(
    app: &Shared,
    mut view: TryView,
    twin: &Twin,
    person: &kelve_core::flow::Flow,
    taught: &[u32],
) -> ApiResult<()> {
    if !model::ready(app).await {
        view.state = "failed".into();
        let why = view
            .said
            .take()
            .map(|s| format!("{s} "))
            .unwrap_or_default();
        view.said = Some(format!(
            "{why}Your model in kelve's own agent needs a key: give one in Settings."
        ));
        return show(app, &view).await;
    }
    let file = TaskFile {
        kelve: kelve_core::task::VERSION.to_string(),
        title: twin.title.clone(),
        situation: twin.situation.clone(),
        people: twin.people.clone(),
        files: twin.files.clone(),
        flow: Vec::new(),
        ..TaskFile::default()
    };
    let task = std::sync::Arc::new(file.task(&format!("try-{}", view.id), "", &[]));
    let mut conn = app.db.acquire().await?;
    let p = kept::get(&mut conn).await?;
    let have: Vec<String> = lines::live(&mut conn)
        .await?
        .into_iter()
        .map(|l| l.sentence)
        .collect();
    let core = crate::persona::spoken(&mut conn).await?.core;
    drop(conn);
    let write = |lines: Vec<String>, character: String, name: String| {
        let task = task.clone();
        async move {
            let check_task = task.clone();
            let started = Instant::now();
            let value = model::ask(
                app,
                model::Job {
                    name: jobs::ALONE,
                    material: jobs::alone_material(&task, &name, &lines, &character),
                    check: Box::new(move |v| {
                        serde_json::from_value::<Alone>(v.clone())
                            .map_err(|_| "Answer with flow: the flow, as text.".to_string())?
                            .check(&check_task)
                    }),
                },
            )
            .await;
            (value, started.elapsed().as_secs())
        }
    };
    let ((plain, plain_s), (theirs, theirs_s)) = tokio::join!(
        write(Vec::new(), String::new(), String::new()),
        write(have, core, p.name.clone()),
    );
    let names = task.names();
    let as_run = |label: &str, value: Result<Value, model::Error>, secs: u64, marked: bool| {
        let text = value
            .as_ref()
            .ok()
            .and_then(|v| serde_json::from_value::<Alone>(v.clone()).ok())
            .map(|a| a.flow)
            .unwrap_or_default();
        let flow = parse(&text, &names);
        let marks = if marked {
            tries::marks_between(person, taught, &flow)
        } else {
            Vec::new()
        };
        TryRun {
            label: label.to_string(),
            lines: text
                .lines()
                .enumerate()
                .filter(|(_, l)| !l.trim().is_empty())
                .map(|(i, l)| {
                    let n = u32::try_from(i + 1).unwrap_or(u32::MAX);
                    TryLine {
                        n,
                        kind: flow
                            .line(n)
                            .and_then(|x| x.verb)
                            .map_or("say", |v| v.name())
                            .to_string(),
                        text: l.to_string(),
                        theirs: marks.iter().find(|m| m.n == n).map(|m| m.line),
                        ..TryLine::default()
                    }
                })
                .collect(),
            seconds: i64::try_from(secs).unwrap_or_default(),
            cost: None,
            error: value.err().map(|e| e.to_string()),
        }
    };
    view.without = Some(as_run(tries::WITHOUT, plain, plain_s, false));
    let label = if p.name.trim().is_empty() {
        "With kelve".to_string()
    } else {
        p.name
    };
    view.with = Some(as_run(&label, theirs, theirs_s, true));
    view.state = "done".into();
    show(app, &view).await
}

/// Whether Try it works with an agent, for what Settings says of it.
pub fn works(agent: Agent) -> Verdict {
    agent.verdict()
}
