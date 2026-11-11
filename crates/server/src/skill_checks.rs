//! Checking each part of the person's skills on their own past work
//! (research/checks-design-round-two.md): whether the part changes what
//! their agent does. kelve has no model. It starts the person's agent for
//! a check's runs, and for nothing else, each inside the agent's own
//! sandbox, with their yes at setup (`check_runner`); it keeps the signal
//! for the person's jobs session, and does the rest itself:
//!
//! 1. A signal: the agent proposes what kelve can look for in code to tell
//!    whether a run did what the part says (`signal` job, once for the
//!    part's text). With none, a blind judge reads the changes instead.
//! 2. The screen: on the task the part was taught from, whether the code at
//!    its start already does it (kelve reads it), and one run without the
//!    part.
//! 3. Pairs: on past tasks where the part is relevant, the task it came from
//!    left out, one run with it and one without, one task at a time, until
//!    the verdict is clear, at most `verdict::CAP` tasks. kelve prepares each
//!    run in its own folder (`check_runs`) and starts it headless, as its
//!    own agent, inside its sandbox; each run's last step builds its change
//!    and runs the project's tests there; kelve reads each change, how the
//!    build and tests went, and the transcript itself.
//! 4. Without a signal, a blind judge, both ways round: a fresh session of
//!    the person's agent kelve starts in an empty folder.
//! 5. The verdict, in code (`core::skills::verdict`), in the person's words.
//!
//! While a part is checked it's held back from everything sent to the agent
//! (`held`): the hook, the `skills` tool and the copies agents read in their
//! skills folders. So both runs are the person's own agent as it is, the
//! same but for the part, which only the run with it gets, in its copy of
//! the project. It's put back as the check ends, as its verdict says, or as
//! the check is stopped; and if nothing takes the check up for a while, as
//! when its signal waits for a jobs session that's gone, till it goes on.
//!
//! Before a check's first run kelve asks the agent whether its command line
//! is signed in, where it can without spending anything
//! (`check_runner::ready`); an agent that can't be asked says so in its first
//! run. Either way the check waits, not stopped and not counted, saying what
//! to do (`needs`), and carries on once the agent is signed in: when the
//! person presses Check again, or a while later. Each run is told the model
//! the person chose to check with (`runs::model`), the same in both runs of
//! a pair and for its judge, and the verdict says what it was checked with.
//!
//! Checks cost runs of the agent, so they run within the runs a week the
//! person allows, and as they set them in settings: unasked, for every new
//! and changed part, whatever taught it (`auto`), or never. The one Check on
//! a skill's page checks its parts again, verdict or not (`start`). Past
//! tasks come from what was handed over and from git history
//! (`from_history`), so a part can be checked on the first day.

use std::path::Path;

use kelve_core::fence::fence_with;
use kelve_core::hook::Agent;
use kelve_core::instructions::{SIGNAL, judge_prompt};
use kelve_core::skills::compare::{self, CheckJob, Does, Line};
use kelve_core::skills::runs::{self, Recipe, Route};
use kelve_core::skills::signal::{self, Signal};
use kelve_core::skills::tasks::{self, Candidate, Wanted};
use kelve_core::skills::verdict::{self, Arm, Next, Pair, Screen, Tally};
use kelve_core::skills::work::WorkKind;
use kelve_core::skills::{PartKey, Skill};
use kelve_core::views::{
    CheckOffer, CheckRun, CheckStage, CheckVerdict, ChecksWhen, OfferedPart, PartVerdict,
    ServerEvent,
};
use kelve_store::checking::{self, Decided, Ran, RunRead};
use kelve_store::checks::{self, PastTask};
use kelve_store::{asks, skills};
use serde_json::{Value, json};

use crate::agent::{self, Ask, Priority, Resume};
use crate::check_runner::{self, Ready};
use crate::check_runs;
use crate::error::{ApiError, ApiResult};
use crate::pipeline::{self, Then};
use crate::skills_home;
use crate::skills_sync::dir_of;
use crate::state::Shared;
use crate::v2jobs::{self, CHECK};

/// The most runs of the agent checking a part takes: a screen, then a pair
/// on each task up to the cap. Most stop sooner, at about 10 to 12
/// (research/checks-review-method.md, §9.6); a check going keeps this many
/// of the week's runs till it's done, then counts what it used.
pub const RUNS_A_PART: i64 = 1 + 2 * verdict::CAP as i64;

/// The past tasks read to pick a part's from, the newest first.
const MOST_TASKS: i64 = 60;

fn signal_key(part: i64, hash: &str) -> String {
    format!("signal:part:{part}:{}", &hash[..hash.len().min(16)])
}

/// Whether an answer to one of the checks' jobs is in the shape it asks
/// for: why not, in a sentence the agent can act on.
pub fn shape(kind: &str, value: &Value) -> Result<(), String> {
    match kind {
        SIGNAL => signal::read(value).map(|_| ()),
        _ => Ok(()),
    }
}

/// The secret a Claude Code token for check runs is kept sealed as: only
/// for checks that run apart from the person's own set-up, in a temporary
/// home.
const TOKEN: &str = "checks.claude-token";

/// How long after a run in a temporary home couldn't sign in kelve waits
/// before trying again without a token: a day.
const SIGNED_OUT_FOR_MS: i64 = 24 * 60 * 60 * 1000;

/// The Claude Code token kept for check runs, unsealed: never sent
/// anywhere but a run's own folder.
pub async fn token(app: &Shared) -> ApiResult<Option<String>> {
    let mut conn = app.db.acquire().await?;
    let sealed = kelve_store::settings::secret(&mut conn, TOKEN).await?;
    Ok(sealed
        .and_then(|s| app.config.key.open(&s))
        .and_then(|b| String::from_utf8(b).ok()))
}

/// Keeps a token from `claude setup-token` for check runs, sealed with the
/// install's key, or forgets it: why not, when it isn't one. Checks that
/// waited for a sign-in go on.
pub async fn keep_token(app: &Shared, token: Option<&str>) -> ApiResult<()> {
    let token = token.map(str::trim).filter(|t| !t.is_empty());
    if let Some(t) = token {
        if t.starts_with("sk-ant-api") {
            return Err(ApiError::bad_request(
                "That’s an API key. kelve needs only the token `claude setup-token` gives, which your subscription pays for.",
            ));
        }
        if t.len() < 20 || t.len() > 2_000 || t.chars().any(char::is_whitespace) {
            return Err(ApiError::bad_request(
                "That doesn’t look like a token from `claude setup-token`. Run it again, and paste the line it ends with.",
            ));
        }
    }
    {
        let mut conn = app.db.acquire().await?;
        match token {
            Some(t) => {
                let sealed = app.config.key.seal(t.as_bytes());
                kelve_store::settings::put_secret(&mut conn, TOKEN, &sealed).await?;
            }
            None => kelve_store::settings::delete_secret(&mut conn, TOKEN).await?,
        }
    }
    app.update_settings(|s| {
        s.check_sign_in = 0;
        Ok(())
    })
    .await?;
    app.publish(ServerEvent::Settings);
    app.publish(ServerEvent::Agent);
    resume(app).await
}

/// Whether a check's run in a temporary home couldn't sign in lately, so
/// checks wait for a token rather than ask for runs that would fail the
/// same way.
fn waiting_to_sign_in(app: &Shared) -> bool {
    let at = app.settings().check_sign_in;
    at > 0 && kelve_store::now() - at < SIGNED_OUT_FOR_MS
}

/// Whether the jobs step asks for a token: a Claude Code run in a temporary
/// home couldn't sign in lately, and none is kept.
pub async fn asks_for_token(app: &Shared) -> ApiResult<bool> {
    Ok(waiting_to_sign_in(app) && token(app).await?.is_none())
}

/// The parts of a skill held back from the agent while they're checked,
/// by id: each whose check is going and was begun or touched by an agent in
/// the time a check's job may go without a word before it's let go
/// (`asks::QUIET_MS`). A check no agent takes up for that long puts its
/// part back till one does.
pub async fn held(conn: &mut kelve_store::Conn, skill: i64) -> kelve_store::Result<Vec<i64>> {
    checking::held_for_checks(conn, skill, kelve_store::now() - asks::QUIET_MS).await
}

/// How often kelve looks again at what's held back, so a check that lapsed
/// puts its part back in the skills folders agents read too.
pub const HELD_EVERY_MIN: i64 = 10;

/// Checks are started one at a time, so two never take the same runs.
static STARTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Said where a check would be offered, when checks are off.
const OFF: &str =
    "Checks are off. To check new parts, turn them on in Settings, under Skill checks.";

/// Said where a check would be offered, when kelve may not start the
/// person's agent for checks: they didn't say yes at setup, or turned it off.
pub const NOT_STARTED: &str = "Checks don’t run until you let kelve start your agent for them. Turn it on in Settings, under Skill checks.";

/// Whether kelve may start the person's agent for check runs here, or why
/// not, in a sentence.
fn may_run(app: &Shared) -> Result<(), String> {
    match check_runner::agent(app) {
        None => Err(NOT_STARTED.into()),
        Some(Err(why)) => Err(why),
        Some(Ok(_)) => Ok(()),
    }
}

/// What checks wait for the person to do before their runs can start, as
/// kelve last found it, without asking again: sign their agent's command
/// line in, or put it where a run finds it. None when nothing's needed, or
/// kelve hasn't looked yet.
pub fn needs(app: &Shared) -> Option<runs::Needs> {
    let recipe = check_runner::agent(app)?.ok()?;
    match app.runner.found(recipe.agent)? {
        Ready::Yes => None,
        Ready::SignedOut => Some(runs::sign_in_first(&recipe)),
        Ready::Missing => Some(runs::install_first(&recipe)),
    }
}

/// What a check going waits for the person to do, for home's line: none
/// when no part is being checked.
pub async fn waits_for(app: &Shared) -> ApiResult<Option<kelve_core::views::CheckNeeds>> {
    let Some(needs) = needs(app) else {
        return Ok(None);
    };
    let mut conn = app.db.acquire().await?;
    let running = checking::parts_running(&mut conn).await?;
    Ok((running > 0).then(|| needs.into()))
}

/// Whether the agent kelve starts for checks is ready for runs: asked, when
/// what's known is old, or at once when `now`. Whatever it finds that's
/// new is told to every page that says it.
async fn agent_ready(app: &Shared, recipe: &Recipe, now: bool) -> bool {
    let before = app.runner.found(recipe.agent);
    let ready = check_runner::ready(app, recipe, now).await;
    if before != Some(ready) && (before.is_some() || ready != Ready::Yes) {
        told(app);
    }
    ready == Ready::Yes
}

/// Every page that says what checks wait for looks again.
fn told(app: &Shared) {
    app.publish(ServerEvent::Skills);
    app.publish(ServerEvent::Agent);
    app.publish(ServerEvent::Settings);
}

/// Checks that waited for the agent to be signed in carry on, once it is:
/// looked at every so often, as asking spends nothing.
async fn wake(app: &Shared) -> ApiResult<()> {
    if needs(app).is_none() {
        return Ok(());
    }
    let Some(Ok(recipe)) = check_runner::agent(app) else {
        return Ok(());
    };
    if agent_ready(app, &recipe, false).await {
        resume(app).await?;
    }
    Ok(())
}

/// Runs of the agent the person's checks have used this week: one for each
/// screen and two for each pair asked for, but for those stopped before
/// they were done; a check still going keeps the most it can take.
pub async fn runs_this_week(app: &Shared) -> ApiResult<u32> {
    let mut conn = app.db.acquire().await?;
    let since = crate::your_agent::week_start(app);
    let runs = checking::runs_since(&mut conn, since, RUNS_A_PART).await?;
    Ok(u32::try_from(runs).unwrap_or(u32::MAX))
}

/// Runs of the agent left this week, of the most the person allows.
pub(crate) async fn runs_left(app: &Shared) -> ApiResult<u32> {
    let most = app.settings().checks_a_week;
    Ok(most.saturating_sub(runs_this_week(app).await?))
}

/// Why parts not checked yet wait for this week's runs, in a sentence: none
/// of them fit, or `fit` do and `waiting` more don't.
/// When the week's limit is less than one check can take, so no part could
/// ever be checked under it, it says that instead.
fn over_limit_of(fit: usize, waiting: usize, most: Option<u32>) -> String {
    if let Some(most) = most.filter(|m| i64::from(*m) < RUNS_A_PART) {
        return format!(
            "A check takes up to {RUNS_A_PART} runs, more than the {most} a week you allow. To check new parts, raise the limit in Settings, under Skill checks."
        );
    }
    let raise = "unless you raise the limit in Settings, under Skill checks.";
    match (fit, waiting) {
        (0, _) => format!("This week’s check runs are used. New parts wait till Monday, {raise}"),
        (fit, 1) => format!(
            "This week’s runs are enough for {}. One more waits till Monday, {raise}",
            parts_said(fit)
        ),
        (fit, n) => format!(
            "This week’s runs are enough for {}. {n} more wait till Monday, {raise}",
            parts_said(fit)
        ),
    }
}

fn parts_said(n: usize) -> String {
    if n == 1 {
        "one part".into()
    } else {
        format!("{n} parts")
    }
}

/// A skill's text as it is on disk, read.
fn on_disk(app: &Shared, skill: &skills::Skill) -> Option<(String, Skill)> {
    let text = skills_home::read(&dir_of(app, &skill.root), &skill.name)
        .ok()
        .flatten()?;
    let parsed = Skill::parse(&text);
    Some((text, parsed))
}

/// Why a part can't be checked as it's written, if it can't.
pub fn uncheckable(parsed: &Skill, heading: &str) -> Option<&'static str> {
    let part = parsed.part(heading)?;
    tasks::uncheckable(&part.heading, &part.body)
}

/// The parts of a skill a check can take now: any not being checked, with a
/// verdict or not, checkable as written; those never checked at their text
/// first, so checking again comes after what's new. None of How you work's,
/// ever: it isn't checked (`how_you_work`), so nothing offers, starts or
/// takes up a check of it.
async fn checkable(
    app: &Shared,
    conn: &mut kelve_store::Conn,
    skill: &skills::Skill,
) -> ApiResult<Vec<skills::Part>> {
    if crate::how_you_work::is(&skill.root, &skill.name) {
        return Ok(Vec::new());
    }
    let parsed = on_disk(app, skill).map(|(_, p)| p);
    let mut parts: Vec<skills::Part> = skills::parts(conn, skill.id, false)
        .await?
        .into_iter()
        .filter(|p| p.state != "running")
        .filter(|p| {
            parsed
                .as_ref()
                .is_some_and(|s| uncheckable(s, &p.heading).is_none())
        })
        .collect();
    parts.sort_by_key(|p| p.tried.as_deref() == Some(p.body_hash.as_str()));
    Ok(parts)
}

/// What the one Check on a skill's page would take: its parts, checked
/// again if they have a verdict, as many as this week's runs allow, and why
/// the rest wait.
pub async fn offer(app: &Shared, skill: &skills::Skill) -> ApiResult<CheckOffer> {
    let when = app.settings().checks;
    let left = runs_left(app).await?;
    let mut conn = app.db.acquire().await?;
    let mut parts: Vec<OfferedPart> = checkable(app, &mut conn, skill)
        .await?
        .into_iter()
        .map(|p| OfferedPart {
            key: PartKey::new(&skill.name, &p.key).to_string(),
            heading: p.heading,
        })
        .collect();
    let tasks = checking::tasks_known(&mut conn)
        .await?
        .min(verdict::CAP as i64) as u32;
    let may = may_run(app);
    let fit = match when {
        ChecksWhen::Never => 0,
        _ if may.is_err() => 0,
        _ if tasks == 0 => parts.len(),
        _ => (i64::from(left) / RUNS_A_PART) as usize,
    };
    let waiting = parts.len().saturating_sub(fit);
    let most = app.settings().checks_a_week;
    let held = (waiting > 0).then(|| match (when, may) {
        (ChecksWhen::Never, _) => OFF.to_string(),
        (_, Err(why)) => why,
        _ => over_limit_of(fit, waiting, Some(most)),
    });
    parts.truncate(fit);
    let runs = if tasks == 0 {
        0
    } else {
        (RUNS_A_PART as u32).saturating_mul(parts.len() as u32)
    };
    Ok(CheckOffer {
        parts,
        tasks,
        runs,
        when,
        left,
        waiting: waiting as u32,
        held,
    })
}

/// Starts each part's check: a batch of its own, from the signal on, on
/// `model` when it's asked for on one of its own, else on the model
/// Settings names.
async fn begin(app: &Shared, parts: &[skills::Part], model: Option<&str>) -> ApiResult<usize> {
    let mut conn = app.db.acquire().await?;
    let batch = kelve_store::now();
    for part in parts {
        skills::checked(&mut conn, part.id, "running", None, None).await?;
        skills::tried(&mut conn, part.id).await?;
        skills::in_batch(&mut conn, part.id, batch, model).await?;
    }
    drop(conn);
    // Held back from the agent from now on, in its skills folders too.
    crate::agent_loop::links::sent_in_step(app).await;
    for part in parts {
        queue_advance(app, part.id, batch).await;
    }
    app.wake.notify_one();
    app.publish(ServerEvent::Skills);
    Ok(parts.len())
}

async fn queue_advance(app: &Shared, part: i64, batch: i64) {
    if let Err(e) = v2jobs::queue(
        app,
        CHECK,
        &format!("part:{part}:{batch}"),
        json!({ "part": part, "batch": batch }),
    )
    .await
    {
        tracing::warn!(error = %e, part, "couldn't queue a part's check");
    }
    app.wake.notify_one();
}

/// How many past tasks there are to check on, at most.
async fn tasks_known(conn: &mut kelve_store::Conn) -> kelve_store::Result<i64> {
    checking::tasks_known(conn).await
}

/// The most commits read from a repository's history as past tasks, of how
/// many looked through, newest first.
const FROM_HISTORY: usize = 30;
const HISTORY_LOOK: usize = 80;
/// The most files a commit may change and still be one task.
const MOST_TASK_FILES: usize = 40;
/// How often a repository's history is read again, for new commits.
const HISTORY_EVERY: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// When each repository's history was last read, by kelve's data folder and
/// the repository: reading it walks its commits.
static HISTORY_READ: std::sync::Mutex<std::collections::BTreeMap<String, std::time::Instant>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Whether a commit's files are a task: some, not too many, and not only
/// skills or kelve's own folder.
fn a_task_of(paths: &[String]) -> bool {
    !paths.is_empty()
        && paths.len() <= MOST_TASK_FILES
        && paths
            .iter()
            .any(|p| !p.starts_with(".kelve/") && !p.ends_with("SKILL.md"))
}

/// Keeps recent commits in each repository kelve knows as past tasks, so a
/// part has work to be checked on from the first day, before anything was
/// handed over in kelve: each from its parent to it, asking what its subject
/// asks without how it was done (`core::skills::tasks::from_commit`), kept
/// as the commit. Each repository is read again at most every ten minutes.
/// How many were new.
pub async fn from_history(app: &Shared) -> ApiResult<usize> {
    let mut roots = {
        let mut conn = app.db.acquire().await?;
        checking::known_roots(&mut conn).await?
    };
    if let Some(first) = app.settings().first_folder.clone() {
        roots.push(first);
    }
    roots.sort();
    roots.dedup();
    let data = app.config.data.display().to_string();
    let due: Vec<String> = {
        let mut read = HISTORY_READ.lock().unwrap_or_else(|p| p.into_inner());
        roots
            .into_iter()
            .filter(|r| !check_runs::inside(app, Path::new(r)))
            .filter(|r| {
                let key = format!("{data}|{r}");
                let fresh = read
                    .get(&key)
                    .is_some_and(|at| at.elapsed() < HISTORY_EVERY);
                if !fresh {
                    read.insert(key, std::time::Instant::now());
                }
                !fresh
            })
            .collect()
    };
    let mut added = 0;
    for root in due {
        let at = root.clone();
        let commits = tokio::task::spawn_blocking(move || {
            kelve_engine::git::recent_commits(Path::new(&at), FROM_HISTORY, HISTORY_LOOK)
        })
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default();
        let mut conn = app.db.acquire().await?;
        for c in commits.iter().filter(|c| a_task_of(&c.paths)) {
            let Some(request) = tasks::from_commit(&c.subject) else {
                continue;
            };
            if checks::add_commit_task(&mut conn, &root, &c.parent, &c.id, &request, c.at)
                .await?
                .is_some()
            {
                added += 1;
            }
        }
    }
    Ok(added)
}

/// Past tasks as a check picks from them: one for each piece of work, the
/// one handed over first, and none that's the work a part came from under
/// another id.
fn distinct(mut past: Vec<PastTask>, origin: Option<&PastTask>) -> Vec<PastTask> {
    past.sort_by_key(|t| t.handover.is_none());
    let mut seen = std::collections::BTreeSet::new();
    past.retain(|t| {
        let same_as_origin = origin.is_some_and(|o| {
            o.id != t.id && o.root == t.root && o.kept.is_some() && o.kept == t.kept
        });
        !same_as_origin && seen.insert((t.root.clone(), t.kept.clone()))
    });
    past.sort_by(|a, b| b.at.cmp(&a.at).then(b.id.cmp(&a.id)));
    past
}

/// Picks up the checks a restart left between steps: each part being
/// checked whose batch has nothing out takes its next step, and each check
/// whose runs kelve isn't running starts them again, from the start.
pub async fn resume(app: &Shared) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    for (id, _) in checking::open(&mut conn).await? {
        if !app.runner.going(id) {
            v2jobs::queue(app, CHECK, &id.to_string(), json!({ "check": id })).await?;
        }
    }
    let mut due = Vec::new();
    for skill in skills::all(&mut conn, "made").await? {
        for p in skills::parts(&mut conn, skill.id, false).await? {
            let Some(batch) = p.batch.filter(|_| p.state == "running") else {
                continue;
            };
            let out = checking::batch(&mut conn, p.id, batch)
                .await?
                .iter()
                .any(|r| matches!(r.state.as_str(), "waiting" | "running" | "judging"));
            if !out {
                due.push((p.id, batch));
            }
        }
    }
    drop(conn);
    for (part, batch) in due {
        queue_advance(app, part, batch).await;
    }
    Ok(())
}

/// When checks run by themselves, checks each skill's new and changed
/// parts, and those found not enough yet once there's more past work, as
/// many as this week's runs allow, for the agent to do when it's free. How
/// many runs it may take.
pub async fn auto(app: &Shared) -> ApiResult<u32> {
    if app.settings().checks != ChecksWhen::Never {
        resume(app).await?;
    }
    if app.settings().checks.now() != ChecksWhen::WhenFree || may_run(app).is_err() {
        return Ok(0);
    }
    let _one = STARTING.lock().await;
    from_history(app).await?;
    let mut left = i64::from(runs_left(app).await?);
    let mut conn = app.db.acquire().await?;
    let made = skills::all(&mut conn, "made").await?;
    let known = tasks_known(&mut conn).await?;
    drop(conn);
    if known == 0 {
        return Ok(0);
    }
    let mut asked = 0;
    for skill in &made {
        let mut conn = app.db.acquire().await?;
        let mut parts = Vec::new();
        for p in checkable(app, &mut conn, skill).await? {
            let fresh = p.tried.as_deref() != Some(p.body_hash.as_str());
            // Not enough yet: tried again once there's more past work.
            let more = checking::latest_decided(&mut conn, p.id, &p.body_hash)
                .await?
                .is_some_and(|d| d.verdict == CheckVerdict::NotEnough.name() && known > d.tasks);
            if fresh || more {
                parts.push(p);
            }
        }
        drop(conn);
        parts.truncate((left / RUNS_A_PART).max(0) as usize);
        if parts.is_empty() {
            continue;
        }
        // None starts by itself while the agent's command line isn't signed
        // in: those going wait, and say what to do.
        if let Some(Ok(recipe)) = check_runner::agent(app)
            && !agent_ready(app, &recipe, false).await
        {
            break;
        }
        let runs = RUNS_A_PART * begin(app, &parts, None).await? as i64;
        left -= runs;
        asked += runs;
    }
    Ok(u32::try_from(asked).unwrap_or(u32::MAX))
}

/// The parts of a skill kelve really is checking now: their runs started.
pub async fn being_done(conn: &mut kelve_store::Conn, skill: i64) -> kelve_store::Result<Vec<i64>> {
    checking::being_done(conn, skill).await
}

/// A skill's check, while it's asked for: how far kelve has got, and
/// whether it may start the agent for it.
pub async fn running(app: &Shared, skill: i64) -> ApiResult<Option<CheckRun>> {
    // Stopped, its runs still ending: said till they're gone, whatever its
    // rows say meanwhile. A run that was stopped is never done.
    let stopping = || {
        app.runner.stopping(skill).then(|| CheckRun {
            parts: 0,
            done: 0,
            runs: 0,
            stage: CheckStage::Stopping,
            quiet: false,
            agent: may_run(app).is_ok(),
            needs: None,
        })
    };
    if let Some(run) = stopping() {
        return Ok(Some(run));
    }
    let mut conn = app.db.acquire().await?;
    asks::let_go_of_lapsed(&mut conn).await?;
    let rows = checking::jobs_for(&mut conn, skill).await?;
    let parts_running = skills::parts(&mut conn, skill, false)
        .await?
        .into_iter()
        .filter(|p| p.state == "running")
        .count();
    drop(conn);
    // Stopped while its rows were read: they say nothing true of it now.
    if let Some(run) = stopping() {
        return Ok(Some(run));
    }
    let open = rows
        .iter()
        .any(|r| matches!(r.state.as_str(), "waiting" | "running" | "judging"));
    if !open && parts_running == 0 {
        return Ok(None);
    }
    let jobs: Vec<CheckJob> = rows
        .iter()
        .map(|r| {
            // Started by kelve: preparing and building warm count as going.
            let taken = r.job.is_some();
            CheckJob {
                runs: if r.kind == "screen" { 1 } else { 2 },
                done: !matches!(r.state.as_str(), "waiting" | "running" | "judging"),
                taken,
                answered: r.state == "judging",
                started: u32::try_from(r.runs_started).unwrap_or(0),
                finished: u32::try_from(r.runs_done).unwrap_or(0),
                fresh: taken && r.runs_started == 0,
                heard: false,
            }
        })
        .collect();
    let (stage, done, runs, quiet) = compare::progress(&jobs);
    let mut parts: Vec<i64> = rows.iter().map(|r| r.part).collect();
    parts.sort_unstable();
    parts.dedup();
    Ok(Some(CheckRun {
        parts: (parts.len()).max(parts_running) as u32,
        done,
        runs,
        stage,
        quiet,
        agent: may_run(app).is_ok(),
        // What it waits for the person to do, while no run is going.
        needs: needs(app)
            .filter(|_| stage == CheckStage::Waiting)
            .map(Into::into),
    }))
}

/// Said from the moment a check is stopped till its runs are gone.
pub const STOPPING: &str = "Stopping the runs";

/// The check kelve is running itself, for the jobs line: what it's for, and
/// its runs done of how many. None when kelve has none going.
pub async fn checking(app: &Shared) -> ApiResult<Option<kelve_core::views::KelveChecking>> {
    if !app.runner.any() {
        return Ok(None);
    }
    let stopping = || {
        app.runner
            .any_stopping()
            .then(|| kelve_core::views::KelveChecking {
                about: STOPPING.into(),
                progress: kelve_core::views::CheckProgress { done: 0, of: 0 },
                stopping: true,
            })
    };
    if let Some(line) = stopping() {
        return Ok(Some(line));
    }
    let mut conn = app.db.acquire().await?;
    let found = checking::checking(&mut conn).await?;
    drop(conn);
    // Stopped while it was read.
    if let Some(line) = stopping() {
        return Ok(Some(line));
    }
    let Some(c) = found else {
        return Ok(None);
    };
    let of: u32 = if c.kind == "screen" { 1 } else { 2 };
    Ok(Some(kelve_core::views::KelveChecking {
        about: about(&c.heading, &c.kind),
        progress: kelve_core::views::CheckProgress {
            done: u32::try_from(c.runs_done).unwrap_or(0).min(of),
            of,
        },
        stopping: false,
    }))
}

/// Starts checking a skill's parts, or those named by `keys`, again where
/// they have a verdict, as many as this week's runs allow, those never
/// checked at their text first: the check as it starts. On `model`, by its
/// ID, when it's asked for on one, as the way to a verified score asks for
/// the model the score will use; else on the model Settings names.
pub async fn start(
    app: &Shared,
    skill: &skills::Skill,
    keys: &[String],
    model: Option<&str>,
) -> ApiResult<CheckRun> {
    if app.settings().checks == ChecksWhen::Never {
        return Err(ApiError::conflict(OFF));
    }
    let model = model.map(str::trim).filter(|m| !m.is_empty());
    if model.is_some_and(|m| !runs::model_id(m)) {
        return Err(ApiError::bad_request(
            "kelve can’t check with that model. Choose one of those listed.",
        ));
    }
    may_run(app).map_err(ApiError::conflict)?;
    // Asked now, whatever was found before: the person may have signed
    // their agent in since. A check starts either way, and waits if not.
    let waited = needs(app).is_some();
    let ready = match check_runner::agent(app) {
        Some(Ok(recipe)) => agent_ready(app, &recipe, true).await,
        _ => true,
    };
    // Checking again while its check waited for that: the check carries on,
    // or goes on waiting, and nothing else is started.
    if waited && let Some(run) = running(app, skill.id).await? {
        if ready {
            resume(app).await?;
            return Ok(running(app, skill.id).await?.unwrap_or(run));
        }
        return Ok(run);
    }
    let _one = STARTING.lock().await;
    let left = runs_left(app).await?;
    let mut conn = app.db.acquire().await?;
    let named = |p: &skills::Part| {
        keys.is_empty()
            || keys
                .iter()
                .any(|k| *k == p.key || *k == PartKey::new(&skill.name, &p.key).to_string())
    };
    // A part named that can't be checked as written says why.
    if let Some((_, parsed)) = on_disk(app, skill) {
        for p in skills::parts(&mut conn, skill.id, false).await? {
            if !keys.is_empty()
                && named(&p)
                && let Some(why) = uncheckable(&parsed, &p.heading)
            {
                return Err(ApiError::conflict(format!(
                    "“{}” can’t be checked yet. {why}",
                    p.heading
                )));
            }
        }
    }
    let mut parts: Vec<skills::Part> = checkable(app, &mut conn, skill)
        .await?
        .into_iter()
        .filter(|p| named(p))
        .collect();
    if parts.is_empty() {
        drop(conn);
        // Already being checked, as checks start by themselves: that check,
        // carrying on if it waited for the agent to be signed in.
        if ready {
            resume(app).await?;
        }
        if let Some(run) = running(app, skill.id).await? {
            return Ok(run);
        }
        return Err(ApiError::conflict(
            "There’s no part of it to check yet. Write one, and it’s checked as you go.",
        ));
    }
    drop(conn);
    from_history(app).await?;
    let mut conn = app.db.acquire().await?;
    if tasks_known(&mut conn).await? == 0 {
        return Err(ApiError::conflict(
            "There’s no past work to check it on yet. Once you commit work in a project kelve knows, or your agent hands some over, kelve can check each part on it.",
        ));
    }
    drop(conn);
    let fit = (i64::from(left) / RUNS_A_PART) as usize;
    if fit == 0 {
        let most = app.settings().checks_a_week;
        return Err(ApiError::conflict(over_limit_of(
            0,
            parts.len(),
            Some(most),
        )));
    }
    parts.truncate(fit);
    begin(app, &parts, model).await?;
    match running(app, skill.id).await? {
        Some(run) => Ok(run),
        None => Ok(CheckRun {
            parts: parts.len() as u32,
            done: 0,
            runs: 0,
            stage: CheckStage::Waiting,
            quiet: false,
            agent: may_run(app).is_ok(),
            needs: needs(app).map(Into::into),
        }),
    }
}

/// Stops a skill's check: what's not done yet is dropped, from kelve and from
/// the agent's list, and its parts aren't checked. How many checks stopped.
pub async fn stop(app: &Shared, skill: &skills::Skill) -> ApiResult<u64> {
    let mut conn = app.db.acquire().await?;
    let mut stopped = 0;
    let checks = checking::open_checks(&mut conn, skill.id).await?;
    // Its runs are told to end first, so every page says it's stopping
    // from now till they're gone.
    for (check, _) in &checks {
        app.runner.stop(*check);
    }
    if app.runner.stopping(skill.id) {
        app.publish(ServerEvent::Skills);
        app.publish(ServerEvent::Asks);
    }
    let open: Vec<i64> = checks.into_iter().map(|(_, part)| part).collect();
    for part in skills::parts(&mut conn, skill.id, false).await? {
        if part.state == "running" || open.contains(&part.id) {
            stopped += stop_part(app, &mut conn, &part, None).await?;
        }
    }
    drop(conn);
    // Stopped once its runs' processes are gone: a few seconds at most.
    for _ in 0..200 {
        if !app.runner.stopping(skill.id) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    // Put back in what's sent, as before the check.
    crate::agent_loop::links::sent_in_step(app).await;
    sweep(app).await;
    app.publish(ServerEvent::Skills);
    app.publish(ServerEvent::Asks);
    Ok(stopped)
}

/// Stops every check going, its runs with it: the person turned off
/// kelve starting their agent for checks. How many checks stopped.
pub async fn stop_all(app: &Shared) -> ApiResult<u64> {
    let mut conn = app.db.acquire().await?;
    let made = skills::all(&mut conn, "made").await?;
    drop(conn);
    let mut stopped = 0;
    for skill in &made {
        stopped += stop(app, skill).await?;
    }
    Ok(stopped)
}

/// Stops one part's check, saying why when `note` does: its runs ended, its
/// signal's job off the agent's list, its runs' folders taken away, and the
/// part not checked.
/// How many checks stopped. What's sent changes: the caller keeps the
/// skills folders in step.
async fn stop_part(
    app: &Shared,
    conn: &mut kelve_store::Conn,
    part: &skills::Part,
    note: Option<&str>,
) -> kelve_store::Result<u64> {
    for (check, of) in checking::open_checks(conn, part.skill).await? {
        if of != part.id {
            continue;
        }
        // Its runs end, group and all, and their folders go.
        app.runner.stop(check);
        if let Some(ran) = checking::ran(conn, check).await? {
            let judges = [format!("j-{check}-1"), format!("j-{check}-2")];
            for run in [ran.with_run, ran.without_run]
                .into_iter()
                .flatten()
                .chain(judges)
            {
                check_runs::remove(&check_runs::place(app, &run));
            }
        }
    }
    if let Some(ask) = asks::by_key(conn, &signal_key(part.id, &part.body_hash)).await? {
        asks::drop(conn, ask.id).await?;
    }
    let stopped = checks::stop(conn, part.id).await?;
    skills::checked(conn, part.id, "unchecked", note, None).await?;
    Ok(stopped)
}

/// The past task a part was taught from, when its evidence leads to a
/// debrief kelve kept a past task of: its origin, where it screens.
async fn taught_from(
    conn: &mut kelve_store::Conn,
    part: i64,
) -> kelve_store::Result<Option<PastTask>> {
    for e in kelve_store::candidates::evidence_for_part(conn, part).await? {
        let Some(decision) = e.decision else {
            continue;
        };
        let Some(d) = kelve_store::debriefs::decision(conn, decision).await? else {
            continue;
        };
        if let Some(task) = checks::task_of_debrief(conn, d.debrief).await? {
            return Ok(Some(task));
        }
    }
    Ok(None)
}

/// A part's signal, as kept: Some(None) when nothing in code can show it,
/// None when there's none for its text yet.
fn signal_of(part: &skills::Part) -> Option<Option<Signal>> {
    if part.signal_for.as_deref() != Some(part.body_hash.as_str()) {
        return None;
    }
    let kept = part.signal.as_deref()?;
    Some(serde_json::from_str::<Signal>(kept).ok())
}

/// The lines a past task's work added and took out: what the agent handed
/// over, or, without that, what was committed from its start to what the
/// person kept.
async fn task_lines(
    conn: &mut kelve_store::Conn,
    task: &PastTask,
) -> kelve_store::Result<Vec<Line>> {
    let mut out = Vec::new();
    if let Some(handover) = task.handover {
        for f in kelve_store::handovers::files(conn, handover).await? {
            let hunks: Value = serde_json::from_str(&f.hunks).unwrap_or(Value::Null);
            for h in hunks.as_array().into_iter().flatten() {
                for l in h["lines"].as_array().into_iter().flatten() {
                    let added = match l["kind"].as_str() {
                        Some("added") => true,
                        Some("removed") => false,
                        _ => continue,
                    };
                    let text = l["text"].as_str().unwrap_or("");
                    if !text.trim().is_empty() {
                        out.push(Line::new(&f.path, added, text));
                    }
                }
            }
        }
    }
    if out.is_empty()
        && let Some(kept) = task.kept.clone()
    {
        let (root, start) = (task.root.clone(), task.start.clone());
        let change = tokio::task::spawn_blocking(move || {
            kelve_engine::git::between_commits(Path::new(&root), &start, &kept)
        })
        .await
        .ok()
        .and_then(Result::ok);
        for f in change.into_iter().flat_map(|c| c.files) {
            for l in f.hunks.iter().flat_map(|h| h.lines.iter()) {
                let added = match l.kind {
                    kelve_engine::git::LineKind::Added => true,
                    kelve_engine::git::LineKind::Removed => false,
                    kelve_engine::git::LineKind::Context => continue,
                };
                if !l.text.trim().is_empty() {
                    out.push(Line::new(&f.path, added, &l.text));
                }
            }
        }
    }
    Ok(out)
}

/// Whether the code at a task's start already does what the part says: the
/// static screen, read, never run. None without a signal that adds.
async fn already(task: &PastTask, signal: Option<&Signal>) -> Option<bool> {
    let signal = signal
        .filter(|s| s.kind == signal::SignalKind::Adds)?
        .clone();
    let (root, start) = (task.root.clone(), task.start.clone());
    tokio::task::spawn_blocking(move || {
        let at = kelve_engine::git::files_at(Path::new(&root), &start, 20_000, 50_000_000).ok()?;
        Some(
            signal.already(
                at.files
                    .iter()
                    .filter_map(|(p, t)| t.as_deref().map(|t| (p.as_str(), t))),
            ),
        )
    })
    .await
    .ok()
    .flatten()
}

/// What a batch's rows add up to, for the verdict: the screen, and the
/// pairs done.
fn evidence(rows: &[Ran]) -> (Option<Screen>, Vec<Pair>) {
    let mut screen = None;
    let mut pairs = Vec::new();
    for r in rows.iter().filter(|r| r.state == "done") {
        match r.kind.as_str() {
            "screen" => {
                screen = Some(Screen {
                    already: r.already.unwrap_or(false),
                    without: r.without_followed,
                });
            }
            "pair" => pairs.push(Pair {
                with: Arm {
                    followed: r.with_followed,
                    broke: r.with_broke.unwrap_or(false),
                    tokens: r.with_tokens.and_then(|t| u64::try_from(t).ok()),
                    loaded: r.with_loaded,
                },
                without: Arm {
                    followed: r.without_followed,
                    broke: r.without_broke.unwrap_or(false),
                    tokens: r.without_tokens.and_then(|t| u64::try_from(t).ok()),
                    loaded: r.without_loaded,
                },
            }),
            _ => {}
        }
    }
    (screen, pairs)
}

/// The checks' background work: a part's next step, a check's runs and its
/// blind judge, or a part's signal.
pub async fn check_job(app: &Shared, payload: &Value) -> pipeline::Result<Then> {
    if payload["held"] == true {
        // What's held back, looked at again: a check that lapsed puts its
        // part back in the skills folders agents read.
        crate::agent_loop::links::sent_in_step(app).await;
        sweep(app).await;
        // And checks that waited for the agent to be signed in.
        if let Err(e) = wake(app).await {
            tracing::warn!(error = %e.message, "couldn't take up the checks that waited");
        }
        return Ok(Then::Again(
            chrono::Utc::now() + chrono::Duration::minutes(HELD_EVERY_MIN),
        ));
    }
    if let (Some(part), Some(batch)) = (payload["part"].as_i64(), payload["batch"].as_i64()) {
        advance(app, part, batch).await?;
    } else if let (Some(part), Some(batch)) = (payload["signal"].as_i64(), payload["of"].as_i64()) {
        signal_job(app, part, batch).await?;
    } else if let Some(id) = payload["check"].as_i64().or(payload["judge"].as_i64()) {
        // A check's runs, or, from before kelve started them, its judge's.
        runs_job(app, id).await?;
    }
    Ok(Then::Done)
}

/// A part's check takes its next step: a signal, the screen, the next pair,
/// or the verdict, once nothing it asked for is still out.
async fn advance(app: &Shared, part_id: i64, batch: i64) -> pipeline::Result<()> {
    let mut conn = app.db.acquire().await?;
    let Some(part) = skills::part(&mut conn, part_id).await? else {
        return Ok(());
    };
    if part.state != "running" || part.batch != Some(batch) {
        return Ok(());
    }
    let Some(skill) = skills::get(&mut conn, part.skill).await? else {
        return Ok(());
    };
    let found = on_disk(app, &skill).and_then(|(_, s)| s.part(&part.heading));
    let Some(written) = found.filter(|_| part.removed_at.is_none()) else {
        skills::checked(&mut conn, part.id, "unchecked", None, None).await?;
        drop(conn);
        crate::agent_loop::links::sent_in_step(app).await;
        app.publish(ServerEvent::Skills);
        return Ok(());
    };
    let Some(signal) = signal_of(&part) else {
        drop(conn);
        if let Err(e) = v2jobs::queue(
            app,
            CHECK,
            &format!("signal:{part_id}"),
            json!({ "signal": part_id, "of": batch }),
        )
        .await
        {
            tracing::warn!(error = %e, part = part_id, "couldn't queue a part's signal");
        }
        return Ok(());
    };
    let rows = checking::batch(&mut conn, part.id, batch).await?;
    if rows
        .iter()
        .any(|r| matches!(r.state.as_str(), "waiting" | "running" | "judging"))
    {
        return Ok(());
    }
    // The tasks it could run on: those relevant, the origin apart, from
    // what was handed over and from git history.
    drop(conn);
    if let Err(e) = from_history(app).await {
        tracing::warn!(error = %e.message, "couldn't read past tasks from git history");
    }
    let mut conn = app.db.acquire().await?;
    let origin = taught_from(&mut conn, part.id).await?;
    // Only tasks whose project and start commit can still be read: a run
    // is a copy of it.
    let all = distinct(checks::tasks(&mut conn, MOST_TASKS).await?, origin.as_ref());
    let past: Vec<PastTask> = tokio::task::spawn_blocking(move || {
        all.into_iter()
            .filter(|t| kelve_engine::git::head(Path::new(&t.root), &t.start).is_some())
            .collect()
    })
    .await
    .unwrap_or_default();
    let mut lines = Vec::with_capacity(past.len());
    for t in &past {
        lines.push(task_lines(&mut conn, t).await?);
    }
    let candidates: Vec<Candidate<'_>> = past
        .iter()
        .zip(&lines)
        .map(|(t, l)| Candidate {
            id: t.id,
            request: &t.request,
            lines: l,
            at: t.at,
        })
        .collect();
    let wanted = Wanted {
        work: WorkKind::of(&skill.work),
        heading: &written.heading,
        body: &written.body,
        signal: signal.as_ref(),
        origin: origin.as_ref().map(|t| t.id),
    };
    let used: Vec<i64> = rows.iter().map(|r| r.task).collect();
    let next_task = tasks::pick(&wanted, &candidates)
        .into_iter()
        .find(|id| !used.contains(id));
    let (screen, pairs) = evidence(&rows);
    match verdict::decide(screen.as_ref(), &pairs, next_task.is_some()) {
        Next::Decided(v, line) => {
            let tally = Tally::of(screen.as_ref(), &pairs);
            // Said with the verdict: why its runs ran apart from the
            // person's own agent, and, for an agent with no sandbox, that
            // they could run only the project's build and tests.
            let confined = rows
                .iter()
                .rev()
                .find_map(|r| r.agent.as_deref())
                .and_then(Agent::parse)
                .and_then(runs::recipe)
                .and_then(|r| runs::confined_note(&r));
            let apart = [rows.iter().rev().find_map(|r| r.apart.clone()), confined]
                .into_iter()
                .flatten()
                .reduce(|a, b| format!("{a} {b}"));
            // What it was checked with, as its latest runs were: the agent,
            // and the model kelve told it.
            let latest = rows.iter().rev().find(|r| r.agent.is_some());
            // The model kelve told them, else the one the agent said it
            // used: the part holds on that, by name.
            let model = latest.and_then(|r| r.model.clone().or(r.reported.clone()));
            let with = latest.and_then(|r| {
                let agent = r.agent.as_deref().and_then(Agent::parse)?;
                Some(runs::checked_with(agent, model.as_deref()))
            });
            // How its runs with the part were given it, the same in them all.
            let route = Route::of(latest.and_then(|r| r.route.as_deref()));
            settle(
                app,
                &mut conn,
                &part,
                batch,
                v,
                &line,
                &tally,
                apart.as_deref(),
                with,
                model,
                route,
            )
            .await?;
            drop(conn);
            // Put back, as its verdict says: what agents read in their
            // folders too.
            crate::agent_loop::links::sent_in_step(app).await;
            sweep(app).await;
        }
        Next::Another if waiting_to_sign_in(app) => {
            // Runs can't sign in yet: they wait for a token (`keep_token`).
        }
        Next::Another => {
            // Its agent's command line, asked before a run starts: one
            // that isn't signed in makes the check wait, saying what to do.
            if let Some(Ok(recipe)) = check_runner::agent(app)
                && !agent_ready(app, &recipe, false).await
            {
                return Ok(());
            }
            // The screen first, on the task the part came from, when a signal
            // can read a run alone.
            let screened = rows.iter().any(|r| r.kind == "screen");
            let (task, kind) = match (&origin, &signal, screened) {
                (Some(o), Some(_), false) => (o.clone(), "screen"),
                _ => {
                    let Some(id) = next_task else {
                        return Ok(());
                    };
                    let Some(t) = past.iter().find(|t| t.id == id).cloned() else {
                        return Ok(());
                    };
                    (t, "pair")
                }
            };
            drop(conn);
            let static_screen = already(&task, signal.as_ref()).await;
            let mut conn = app.db.acquire().await?;
            let id =
                checking::ask_run(&mut conn, part.id, task.id, batch, kind, static_screen).await?;
            drop(conn);
            v2jobs::queue(app, CHECK, &id.to_string(), json!({ "check": id })).await?;
            app.wake.notify_one();
            app.publish(ServerEvent::Skills);
        }
    }
    Ok(())
}

/// Keeps a part's verdict: its state, the line that says why, and what the
/// batch decided, at the part's text, with why its runs ran apart from the
/// person's own agent, when they did, and what it was checked with.
#[allow(clippy::too_many_arguments)]
async fn settle(
    app: &Shared,
    conn: &mut kelve_store::Conn,
    part: &skills::Part,
    batch: i64,
    v: CheckVerdict,
    line: &str,
    tally: &Tally,
    apart: Option<&str>,
    checked_with: Option<String>,
    model: Option<String>,
    route: Route,
) -> kelve_store::Result<()> {
    let partial = apart.map(str::to_string);
    let known = checking::tasks_known(conn).await?;
    checking::decided(
        conn,
        &Decided {
            id: 0,
            part: part.id,
            batch,
            body_hash: part.body_hash.clone(),
            verdict: v.name().into(),
            line: line.into(),
            used: verdict::used(tally, route == Route::Hook),
            partial,
            checked_with,
            model,
            tasks: known,
            at: 0,
        },
    )
    .await?;
    crate::counts::count_on(app, conn, &crate::counts::verdict_kind(v)).await;
    // The first part ever found to change what the agent does: time to it
    // is one of the loop's measures.
    if v == CheckVerdict::Changes && checking::changes_found(conn).await? == 1 {
        crate::counts::count_on(app, conn, "parts.firstchanges").await;
    }
    skills::checked(conn, part.id, v.state(), Some(line), None).await?;
    app.publish(ServerEvent::Skills);
    Ok(())
}

/// Asks the agent for a part's signal, and keeps it once it's answered.
async fn signal_job(app: &Shared, part_id: i64, batch: i64) -> pipeline::Result<()> {
    let mut conn = app.db.acquire().await?;
    let Some(part) = skills::part(&mut conn, part_id).await? else {
        return Ok(());
    };
    let Some(skill) = skills::get(&mut conn, part.skill).await? else {
        return Ok(());
    };
    drop(conn);
    if part.state != "running" || signal_of(&part).is_some() {
        queue_advance(app, part_id, batch).await;
        return Ok(());
    }
    let Some(written) = on_disk(app, &skill).and_then(|(_, s)| s.part(&part.heading)) else {
        queue_advance(app, part_id, batch).await;
        return Ok(());
    };
    let work = WorkKind::of(&skill.work).map_or("any", WorkKind::label);
    let key = signal_key(part.id, &part.body_hash);
    let asked = agent::ask(
        app,
        &key,
        Ask {
            kind: SIGNAL,
            about: format!("What shows “{}” in code", part.heading),
            opened: None,
            material: json!({
                "part": fence_with("part", &[], &written.markdown),
                "skill": skill.name,
                "work": work,
            }),
            schema: signal::schema(),
            priority: Priority::Rest,
            follows: None,
        },
        Resume::job(
            CHECK,
            key.clone(),
            json!({ "signal": part_id, "of": batch }),
        ),
    )
    .await?;
    let Some(answer) = asked else {
        return Ok(());
    };
    // Read as the shape check did; one that can't be read is judged blind.
    let kept = match signal::read(&answer.value) {
        Ok(Some(s)) => serde_json::to_string(&s).unwrap_or_else(|_| "{}".into()),
        _ => "{}".into(),
    };
    let mut conn = app.db.acquire().await?;
    skills::set_signal(&mut conn, part.id, &kept, &part.body_hash).await?;
    drop(conn);
    queue_advance(app, part_id, batch).await;
    Ok(())
}

/// What a check is about, for the person.
pub(crate) fn about(heading: &str, kind: &str) -> String {
    if kind == "screen" {
        format!("Checking “{heading}” on the work it came from")
    } else {
        format!("Checking “{heading}” on past work")
    }
}

/// Why a check stopped when its runs couldn't sign in from the temporary
/// home they had to run in, apart from the person's own set-up, and what to
/// do: set what the agent signs in with there in their shell profile, which
/// a run starts with. (On the person's own agent a check waits instead:
/// `needs`.)
fn signed_out_note(recipe: &Recipe) -> String {
    if recipe.sign_in.is_empty() {
        return format!(
            "{} couldn’t sign in for this check’s runs, which had to run apart from your own set-up. Sign it in, then check again.",
            recipe.agent.shown()
        );
    }
    format!(
        "{} couldn’t sign in for this check’s runs, which had to run apart from your own set-up. Set {} in your shell profile, then check again.",
        recipe.agent.shown(),
        recipe.sign_in.join(" or ")
    )
}

/// Why a check stopped when its runs' sandbox couldn't start, and what to
/// do: kelve never has a run go without one.
fn sandbox_note(recipe: Option<&Recipe>) -> String {
    let (who, needs) = match recipe.map(|r| r.agent) {
        Some(Agent::Claude) => ("Claude Code", " On Linux it needs bubblewrap and socat."),
        Some(a @ (Agent::Gemini | Agent::Qwen)) => (
            a.shown(),
            " It needs Docker or Podman, or Seatbelt on macOS.",
        ),
        Some(a) => (a.shown(), ""),
        None => ("Your agent", ""),
    };
    format!(
        "{who} couldn’t start its sandbox for this check’s runs, and kelve never runs them without one.{needs} Set it up, then check again."
    )
}

/// How long a judge's fresh session may take.
const JUDGE_MOST: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Takes up a check's runs: kelve starts them itself, in the background,
/// when the person said it may start their agent for checks. A check
/// already going in this kelve is left to go on; one kelve may not run
/// waits, and one whose agent has no sandbox here stops, saying why.
async fn runs_job(app: &Shared, id: i64) -> pipeline::Result<()> {
    let mut conn = app.db.acquire().await?;
    let Some(ran) = checking::ran(&mut conn, id).await? else {
        return Ok(());
    };
    if !matches!(ran.state.as_str(), "waiting" | "running" | "judging") || app.runner.going(id) {
        return Ok(());
    }
    let Some(part) = skills::part(&mut conn, ran.part).await? else {
        checks::check_failed(&mut conn, id, "What it was checking is gone.").await?;
        return Ok(());
    };
    let recipe = match check_runner::agent(app) {
        // No yes: nothing starts; the check waits for one.
        None => return Ok(()),
        Some(Err(why)) => {
            tracing::info!(
                check = id,
                "a check's agent can't run here; the check stopped"
            );
            stop_part(app, &mut conn, &part, Some(&why)).await?;
            drop(conn);
            crate::agent_loop::links::sent_in_step(app).await;
            app.publish(ServerEvent::Skills);
            return Ok(());
        }
        Some(Ok(r)) => r,
    };
    // A check asked for before its agent was found not signed in waits too.
    if !agent_ready(app, &recipe, false).await {
        return Ok(());
    }
    // Each run's name, chosen once: the screen runs without the part alone.
    if ran.with_run.is_none() && ran.without_run.is_none() {
        let with = (ran.kind != "screen").then(check_runs::name);
        let without = check_runs::name();
        checking::name_runs(&mut conn, id, with.as_deref(), &without).await?;
    }
    if !app.runner.take(id, part.skill) {
        return Ok(());
    }
    checking::started(&mut conn, id).await?;
    drop(conn);
    app.publish(ServerEvent::Skills);
    app.publish(ServerEvent::Asks);
    let app = app.clone();
    tokio::spawn(async move {
        let _working = app.working();
        let went = run_check(&app, id, recipe).await;
        let stopped = app.runner.stopped(id);
        // Whatever came of it, nothing of its runs is left behind.
        tidy(&app, id).await;
        if let Err(e) = went {
            tracing::warn!(check = id, error = %e, "a check's runs couldn't be done");
            if !stopped && let Ok(mut conn) = app.db.acquire().await {
                let _ = checks::check_failed(&mut conn, id, "Its runs couldn’t be done.").await;
            }
        }
        // What comes next, once this check is done with, unless it was
        // stopped: a stopped part takes no step. Queued before the check is
        // let go, so kelve is never between steps with nothing going.
        if !stopped
            && let Ok(mut conn) = app.db.acquire().await
            && let Ok(Some(ran)) = checking::ran(&mut conn, id).await
        {
            drop(conn);
            queue_advance(&app, ran.part, ran.batch).await;
        }
        app.runner.done(id);
        // Bases no check needs go now, not when the next check starts.
        sweep(&app).await;
        app.publish(ServerEvent::Skills);
        app.publish(ServerEvent::Asks);
    });
    Ok(())
}

/// Keeps kelve's folder for runs small: with no check going and no part
/// being checked, everything in it goes, every base with its warm build and
/// its cloned caches; else the bases no check going uses, past the few kept
/// and the time they're kept (`check_runs::sweep`). As a check ends, a
/// verdict is kept or a check is stopped, and every ten minutes.
pub async fn sweep(app: &Shared) {
    // No check starts while it looks: one starting would find its base gone.
    let _one = STARTING.lock().await;
    let running = match app.db.acquire().await {
        Ok(mut conn) => checking::parts_running(&mut conn).await.unwrap_or(1),
        Err(_) => 1,
    };
    let idle = running == 0 && !app.runner.any();
    let (dir, keep) = (check_runs::dir(app), app.runner.bases());
    let swept = tokio::task::spawn_blocking(move || {
        if idle {
            check_runs::clear(&dir);
        } else {
            check_runs::sweep(&dir, &keep);
        }
    })
    .await;
    if let Err(e) = swept {
        tracing::warn!(error = %e, "couldn't sweep kelve's folder for check runs");
    }
}

/// Takes away what's left of a check's runs and its judge's: their folders.
async fn tidy(app: &Shared, id: i64) {
    let Ok(mut conn) = app.db.acquire().await else {
        return;
    };
    let ran = checking::ran(&mut conn, id).await.ok().flatten();
    drop(conn);
    let judges = [format!("j-{id}-1"), format!("j-{id}-2")];
    let runs = ran.map(|r| [r.with_run, r.without_run]).unwrap_or_default();
    for run in runs.into_iter().flatten().chain(judges) {
        let place = check_runs::place(app, &run);
        if Path::new(&place.folder).exists() {
            check_runs::remove(&place);
        }
    }
}

/// Why a check's runs couldn't go on: said in the log, never shown.
type Failed = String;

fn failed(e: impl std::fmt::Display) -> Failed {
    e.to_string()
}

/// A check's runs, as kelve does them: prepared, the warm build, both runs
/// of a pair at once, then what each did, read; a blind judge's runs where
/// nothing in code can say; and what it showed. A check found judging, as
/// after a restart, is judged from what its runs showed.
async fn run_check(app: &Shared, id: i64, recipe: Recipe) -> Result<(), Failed> {
    let mut conn = app.db.acquire().await.map_err(failed)?;
    let ran = checking::ran(&mut conn, id)
        .await
        .map_err(failed)?
        .ok_or("the check is gone")?;
    drop(conn);
    if ran.state != "judging" {
        let Some(ran) = pair(app, id, &recipe).await? else {
            return Ok(());
        };
        if ran.state != "judging" {
            return Ok(());
        }
    }
    judge(app, id, &recipe).await
}

/// Prepares a check's runs and starts them, then reads what each did. The
/// check, as it stands after; none when it ended here: stopped, or stopped
/// with why.
async fn pair(app: &Shared, id: i64, recipe: &Recipe) -> Result<Option<Ran>, Failed> {
    let Some(prepared) = prepare(app, id, recipe).await? else {
        return Ok(None);
    };
    let Prepared {
        part,
        skill,
        task,
        places,
        apart,
        route,
    } = prepared;
    // The two runs of a pair start at once, each waiting its turn when the
    // machine is building as much as it can.
    let ends = futures::future::join_all(places.iter().map(|(_, place)| async move {
        if let Ok(mut conn) = app.db.acquire().await {
            let _ = checking::run_went(&mut conn, id, false).await;
        }
        app.publish(ServerEvent::Skills);
        tracing::info!(check = id, run = %place.run, agent = recipe.agent.name(), "a check's run started");
        let ended = check_runner::run(
            app,
            id,
            Path::new(&place.script()),
            Path::new(&place.folder),
            std::time::Duration::from_secs(runs::TIMEOUT_S),
        )
        .await;
        tracing::info!(check = id, run = %place.run, ended = ?ended, "a check's run ended");
        // Done only when it ran to its end: a run that was stopped isn't.
        if matches!(ended, Ok(check_runner::Ended::Ran(_)))
            && !app.runner.stopped(id)
            && let Ok(mut conn) = app.db.acquire().await
        {
            let _ = checking::run_went(&mut conn, id, true).await;
        }
        app.publish(ServerEvent::Skills);
        ended
    }))
    .await;
    if app.runner.stopped(id) || ends.contains(&Ok(check_runner::Ended::Stopped)) {
        for (_, place) in &places {
            check_runs::remove(place);
        }
        return Ok(None);
    }
    if let Some(Err(why)) = ends.iter().find(|e| e.is_err()) {
        for (_, place) in &places {
            check_runs::remove(place);
        }
        if why == check_runner::NO_SHELL {
            stop_with(app, &part, why).await?;
            return Ok(None);
        }
        return Err(why.clone());
    }
    let finished: Vec<bool> = ends
        .iter()
        .map(|e| matches!(e, Ok(check_runner::Ended::Ran(_))))
        .collect();
    let signal = signal_of(&part).flatten();
    // A run that couldn't sign in shows nothing.
    let just_places: Vec<runs::Place> = places.iter().map(|(_, p)| p.clone()).collect();
    if just_places.iter().any(check_runs::signed_out) {
        for place in &just_places {
            check_runs::remove(place);
        }
        let mut conn = app.db.acquire().await.map_err(failed)?;
        match (apart, recipe.agent) {
            // Claude Code in a temporary home: the check waits for a token,
            // and its task is tried again then.
            (true, Agent::Claude) => {
                checking::signed_out(&mut conn, id).await.map_err(failed)?;
                drop(conn);
                tracing::info!(
                    check = id,
                    "a check's run couldn't sign in from its temporary home"
                );
                app.update_settings(|s| {
                    s.check_sign_in = kelve_store::now();
                    Ok(())
                })
                .await
                .map_err(|e| e.message)?;
                app.publish(ServerEvent::Agent);
            }
            // Any other in a temporary home: the check stops, saying what
            // to set, and the part is put back.
            (true, _) => {
                drop(conn);
                tracing::info!(
                    check = id,
                    "a check's run couldn't sign in from its temporary home; the check stopped"
                );
                stop_with(app, &part, &signed_out_note(recipe)).await?;
            }
            // The person's own agent: its command line isn't signed in. The
            // check is set aside, not stopped and not counted, and its part
            // waits, saying what to do, till it is.
            (false, agent) => {
                checking::signed_out(&mut conn, id).await.map_err(failed)?;
                drop(conn);
                tracing::info!(
                    check = id,
                    agent = agent.name(),
                    "a check's run said its agent isn't signed in; the check waits"
                );
                app.runner.signed_out(agent);
                told(app);
            }
        }
        return Ok(None);
    }
    // A run whose sandbox couldn't start did nothing: the check stops,
    // saying what to do, and the part is put back.
    if just_places.iter().any(check_runs::sandbox_failed) {
        for place in &just_places {
            check_runs::remove(place);
        }
        tracing::info!(
            check = id,
            "a check's run couldn't start its sandbox; the check stopped"
        );
        stop_with(app, &part, &sandbox_note(Some(recipe))).await?;
        return Ok(None);
    }
    // Whether the part reached a run: by kelve's hook, whether it gave it;
    // else whether it loaded the skill it was added as, where it was one;
    // where it was a section of AGENTS.md, it can't say.
    let added = recipe
        .project
        .filter(|_| route == Route::Folder)
        .map(|_| runs::part_name(&skill.name, &part.heading));
    let mut finished_any = false;
    for ((with, place), finished) in places.iter().zip(finished) {
        let (root, name, p) = (task.root.clone(), added.clone(), place.clone());
        let gave = (route == Route::Hook && *with).then(|| Path::new(&place.gave()).is_file());
        // It ran to its end when its script did and it wrote a transcript.
        let wrote = std::fs::metadata(place.transcript()).is_ok_and(|m| m.len() > 0);
        let read = tokio::task::spawn_blocking(move || {
            check_runs::read(&p, Path::new(&root), name.as_deref().unwrap_or_default())
        })
        .await
        .ok()
        .flatten();
        let Some(read) = read.filter(|_| finished && wrote) else {
            check_runs::remove(place);
            continue;
        };
        finished_any = true;
        let lines = read.lines();
        let followed = signal
            .as_ref()
            .and_then(|s| s.followed(&lines, &read.transcript.commands));
        let broke = read.guards.as_ref().is_some_and(runs::broke);
        let diff = kelve_core::redact::redact(&compare::diff_text(&read.changed));
        let r = RunRead {
            followed,
            broke,
            tokens: read.transcript.tokens.and_then(|t| i64::try_from(t).ok()),
            loaded: gave.or(read.transcript.loaded.filter(|_| added.is_some())),
            diff: kelve_core::text::clip(&diff, compare::MOST_DIFF),
        };
        let mut conn = app.db.acquire().await.map_err(failed)?;
        checking::run_read(&mut conn, id, *with, &r)
            .await
            .map_err(failed)?;
        // Told no model, it ran on its agent's own: which, as the agent
        // itself says, so the part holds on a model with a name.
        if let Some(model) = &read.transcript.model {
            checking::ran_on(&mut conn, id, model)
                .await
                .map_err(failed)?;
        }
        drop(conn);
        check_runs::remove(place);
    }
    let mut conn = app.db.acquire().await.map_err(failed)?;
    if !finished_any {
        checks::check_failed(&mut conn, id, "The runs didn’t finish.")
            .await
            .map_err(failed)?;
        return Ok(None);
    }
    let ran = checking::ran(&mut conn, id)
        .await
        .map_err(failed)?
        .ok_or("the check is gone")?;
    if ran.kind == "pair" && signal.is_none() {
        // Nothing in code can say: a blind judge, both ways round.
        checking::judging(&mut conn, id).await.map_err(failed)?;
        return checking::ran(&mut conn, id).await.map_err(failed);
    }
    shown(app, &mut conn, &ran).await.map_err(failed)?;
    Ok(Some(ran))
}

/// Stops a part's check, saying why, and puts the part back in what's sent.
async fn stop_with(app: &Shared, part: &skills::Part, why: &str) -> Result<(), Failed> {
    let mut conn = app.db.acquire().await.map_err(failed)?;
    stop_part(app, &mut conn, part, Some(why))
        .await
        .map_err(failed)?;
    drop(conn);
    crate::agent_loop::links::sent_in_step(app).await;
    app.publish(ServerEvent::Agent);
    app.publish(ServerEvent::Skills);
    Ok(())
}

/// A check's runs, prepared: what it checks, and each run's place, the run
/// with the part first.
struct Prepared {
    part: skills::Part,
    skill: skills::Skill,
    task: PastTask,
    places: Vec<(bool, runs::Place)>,
    /// Its runs ran in a temporary home, apart from the person's own agent.
    apart: bool,
    /// How its run with the part was given it.
    route: Route,
}

/// Prepares a check's runs for `recipe`'s agent: the part held back from
/// what it reads, a temporary home only when a copy of the part kelve can't
/// hold back is in the agent's own skills, the task's base, built warm
/// first where it can be, and each run made afresh. None when it was
/// stopped meanwhile.
async fn prepare(app: &Shared, id: i64, recipe: &Recipe) -> Result<Option<Prepared>, Failed> {
    let recipe = *recipe;
    let mut conn = app.db.acquire().await.map_err(failed)?;
    let ran = checking::ran(&mut conn, id)
        .await
        .map_err(failed)?
        .ok_or("the check is gone")?;
    let part = skills::part(&mut conn, ran.part)
        .await
        .map_err(failed)?
        .ok_or("the part it checks is gone")?;
    let skill = skills::get(&mut conn, part.skill)
        .await
        .map_err(failed)?
        .ok_or("the skill it checks is gone")?;
    let task = checks::task(&mut conn, ran.task)
        .await
        .map_err(failed)?
        .ok_or("the past task it checks is gone")?;
    drop(conn);
    // The checked skill as written, with the part.
    let (text, parsed) = on_disk(app, &skill).ok_or("the skill it checks is gone")?;
    let written = parsed
        .part(&part.heading)
        .ok_or("the part it checks isn't in the skill any more")?;
    let addition = runs::addition(&recipe, &skill.name, &text, &part.heading)
        .ok_or("the part it checks isn't in the skill any more")?;
    // Never the part's own answer in what the run is asked.
    let answer = tasks::answer_words(&written.body, signal_of(&part).flatten().as_ref());
    let request = tasks::without_the_answer(&task.request, &answer);
    // Both runs are the person's agent as it is, the part held back from
    // what it reads, in its skills folders too, before they start; unless a
    // copy of the part kelve can't hold back is there, which both runs
    // would read: then, and only then, a temporary home.
    crate::agent_loop::links::sent_in_step(app).await;
    let folders = check_runs::personal(&recipe, &app.config.agents_home, &app.config.claude_dir);
    let heading = part.heading.clone();
    let apart = tokio::task::spawn_blocking(move || check_runs::own_copy(&folders, &heading))
        .await
        .map_err(failed)?
        .map(|file| {
            format!(
                "Its runs used a temporary home: your {} has its own copy of this part, in {}, which kelve can’t hold back while it’s checked.",
                recipe.agent.shown(),
                crate::reader::shown(&file)
            )
        });
    // The model its runs are told to use, as the person chose: read once,
    // so both runs of a pair and its judge are on the same one.
    let model = match part.check_model.as_deref() {
        // Asked for on a model of its own.
        Some(runs::OWN_MODEL) => None,
        Some(id) => Some(id.to_string()),
        None => runs::model(&recipe, &app.settings().check_model).map(|(id, _)| id.to_string()),
    };
    let mut conn = app.db.acquire().await.map_err(failed)?;
    // The kind of work whose first file kelve's hook gives the skill on, as
    // the person's sessions get it: none for How you work and a project's
    // skills, given on their message. A skill the hook never gives them, as
    // one for how they do something, keeps to the folder.
    let kind = WorkKind::of(&skill.name)
        .filter(|k| skill.root.is_empty() && *k != WorkKind::Everywhere)
        .map(|k| k.name().to_string());
    let hooked_daily =
        !skill.root.is_empty() || skill.name == WorkKind::Everywhere.name() || kind.is_some();
    let route = route_of(app, &mut conn, &ran, &recipe, hooked_daily)
        .await
        .map_err(failed)?;
    checking::prepared(
        &mut conn,
        id,
        recipe.agent.name(),
        apart.as_deref(),
        model.as_deref(),
        route.name(),
    )
    .await
    .map_err(failed)?;
    // In a temporary home, the person's skills as they're sent, the part
    // held back, the same in both runs.
    let home = match &apart {
        None => None,
        Some(_) => {
            let mut all = Vec::new();
            for s in crate::agent_loop::files::all(app, Some(&task.root)) {
                let sent = crate::agent_loop::deliver::as_sent(&mut conn, &s)
                    .await
                    .map_err(|e| e.message)?;
                let sent = compare::without_part(&sent, &part.heading).unwrap_or(sent);
                all.push((s.name.clone(), sent));
            }
            Some(all)
        }
    };
    drop(conn);
    // Claude Code's token for check runs in a temporary home, when kelve
    // keeps one.
    let token = match (recipe.agent, &apart) {
        (Agent::Claude, Some(_)) => token(app).await.map_err(|e| e.message)?,
        _ => None,
    };
    // By kelve's hook: the part alone, under its skill's title and
    // section, as the person's sessions get their skills, on the same
    // moment: the first file of its kind for a kind's skill, else the
    // person's message.
    let push = (route == Route::Hook)
        .then(|| {
            let only = runs::only_part(&text, &part.heading)?;
            let path = crate::agent_loop::files::one(app, &skill.root, &skill.name)
                .map(|s| s.path)
                .unwrap_or_default();
            Some(runs::Pushed {
                kind: kind.clone(),
                text: crate::agent_loop::deliver::for_run(&crate::agent_loop::files::OnDisk {
                    root: skill.root.clone(),
                    name: skill.name.clone(),
                    path,
                    text: only,
                }),
                records: None,
            })
        })
        .flatten();
    if route == Route::Hook && push.is_none() {
        return Err("the part it checks isn't in the skill any more".into());
    }
    let given = std::sync::Arc::new(check_runs::Given {
        heading: part.heading.clone(),
        addition,
        home,
        push,
        agent: recipe.agent,
    });
    // The base for the task's start commit: exported once, shared by every
    // run on it, and built warm first, where it can be, so the runs start
    // warm.
    let runs_dir = check_runs::dir(app);
    let (dir, root, start) = (runs_dir.clone(), task.root.clone(), task.start.clone());
    let mut keep = app.runner.bases();
    let base = tokio::task::spawn_blocking(move || {
        let base = check_runs::base(&dir, Path::new(&root), &start)?;
        keep.push(base.name.clone());
        check_runs::sweep(&dir, &keep);
        Ok::<_, String>(base)
    })
    .await
    .map_err(failed)??;
    app.runner.uses(id, &base.name);
    let base = std::sync::Arc::new(base);
    let b = base.clone();
    let warm = tokio::task::spawn_blocking(move || check_runs::warm(&b))
        .await
        .map_err(failed)??;
    if let Some(warm) = warm {
        tracing::info!(check = id, "a check's warm build started");
        let ended = check_runner::run(
            app,
            id,
            Path::new(&warm.script()),
            Path::new(&warm.folder),
            std::time::Duration::from_secs(runs::TIMEOUT_S),
        )
        .await?;
        tracing::info!(check = id, ended = ?ended, "a check's warm build ended");
        if ended == check_runner::Ended::Stopped {
            return Ok(None);
        }
        if let Ok(mut conn) = app.db.acquire().await {
            let _ = checking::heard(&mut conn, id).await;
        }
    }
    let mut places = Vec::new();
    let mut conn = app.db.acquire().await.map_err(failed)?;
    let ran = checking::ran(&mut conn, id)
        .await
        .map_err(failed)?
        .ok_or("the check is gone")?;
    drop(conn);
    for (with, run) in [(true, &ran.with_run), (false, &ran.without_run)] {
        let Some(run) = run else {
            continue;
        };
        let place = check_runs::place(app, run);
        let (p, base, request, given, sign_in, model) = (
            place.clone(),
            base.clone(),
            request.clone(),
            given.clone(),
            token.clone(),
            model.clone(),
        );
        let setting = tokio::task::spawn_blocking(move || {
            check_runs::prepare(
                &p,
                &recipe,
                &base,
                &request,
                &given,
                with,
                true,
                sign_in.as_deref(),
                model.as_deref(),
            )
        })
        .await
        .map_err(failed)??;
        // How it was set up and confined, said plainly beside it.
        let spec = runs::spec(&recipe, &place, &task.start, apart.as_deref(), &setting);
        let _ = std::fs::write(
            Path::new(&place.folder).join("spec.json"),
            serde_json::to_string_pretty(&spec).unwrap_or_default(),
        );
        places.push((with, place));
    }
    if app.runner.stopped(id) {
        for (_, place) in &places {
            check_runs::remove(place);
        }
        return Ok(None);
    }
    Ok(Some(Prepared {
        part,
        skill,
        task,
        places,
        apart: apart.is_some(),
        route,
    }))
}

/// The route a check's runs were fixed on, by the first of them prepared:
/// none before any is.
fn fixed_route(rows: &[Ran]) -> Option<Route> {
    rows.iter()
        .filter(|r| r.agent.is_some())
        .min_by_key(|r| r.id)
        .map(|r| Route::of(r.route.as_deref()))
}

/// How a check's run with the part is given it, fixed by the first run its
/// check prepared, so a check never mixes them, even across an update of
/// kelve: a check whose first run was prepared before kelve chose stays on
/// the folder. Else by kelve's hook, where the agent's hook runs where it
/// can give it (`runs::pushes`), the person has kelve's hook in that agent,
/// and the hook gives the skill in their own sessions (`hooked_daily`);
/// else the folder.
async fn route_of(
    app: &Shared,
    conn: &mut kelve_store::Conn,
    ran: &Ran,
    recipe: &Recipe,
    hooked_daily: bool,
) -> kelve_store::Result<Route> {
    let rows = checking::batch(conn, ran.part, ran.batch).await?;
    if let Some(fixed) = fixed_route(&rows) {
        return Ok(fixed);
    }
    let hooked = hooked_daily
        && runs::pushes(recipe, runs::Os::this())
        && crate::hooks::installed(
            recipe.agent,
            &app.config.agents_home,
            &app.config.claude_dir,
        );
    Ok(if hooked { Route::Hook } else { Route::Folder })
}

/// Marks a check done with what it showed.
async fn shown(app: &Shared, conn: &mut kelve_store::Conn, ran: &Ran) -> kelve_store::Result<()> {
    let shown = if ran.kind == "screen" {
        match ran.without_followed {
            Some(true) => "did",
            Some(false) => "didnt",
            None => "skip",
        }
    } else {
        verdict::Outcome::of(&Pair {
            with: Arm {
                followed: ran.with_followed,
                ..Arm::default()
            },
            without: Arm {
                followed: ran.without_followed,
                ..Arm::default()
            },
        })
        .name()
    };
    checking::showed(conn, ran.id, shown).await?;
    app.publish(ServerEvent::Skills);
    Ok(())
}

/// The blind judge: a fresh session of the person's agent, in an empty
/// folder, both ways round at once, reading the part, the request and the
/// two changes as A and B; kelve alone knows which is which. Whether each
/// run did what the part says counts where both orders agree.
async fn judge(app: &Shared, id: i64, recipe: &Recipe) -> Result<(), Failed> {
    let mut conn = app.db.acquire().await.map_err(failed)?;
    let ran = checking::ran(&mut conn, id)
        .await
        .map_err(failed)?
        .ok_or("the check is gone")?;
    let part = skills::part(&mut conn, ran.part).await.map_err(failed)?;
    let skill = match &part {
        Some(p) => skills::get(&mut conn, p.skill).await.map_err(failed)?,
        None => None,
    };
    let task = checks::task(&mut conn, ran.task).await.map_err(failed)?;
    drop(conn);
    let markdown = skill
        .as_ref()
        .and_then(|s| on_disk(app, s))
        .zip(part.as_ref())
        .and_then(|((_, s), p)| s.part(&p.heading))
        .map(|p| p.markdown)
        .unwrap_or_default();
    let request = task.map(|t| t.request).unwrap_or_default();
    let (w, wo) = (
        ran.with_diff.clone().unwrap_or_default(),
        ran.without_diff.clone().unwrap_or_default(),
    );
    let said = futures::future::join_all([true, false].map(|first| {
        // First, the part's run is A; then B.
        let (a, b) = if first { (&w, &wo) } else { (&wo, &w) };
        let prompt = judge_prompt(&markdown, &request, a, b);
        let place = check_runs::place(app, &format!("j-{id}-{}", if first { 1 } else { 2 }));
        let recipe = *recipe;
        // On the model its runs used.
        let model = ran.model.clone();
        async move {
            let p = place.clone();
            tokio::task::spawn_blocking(move || {
                check_runs::prepare_judge(&p, &recipe, &prompt, model.as_deref())
            })
            .await
            .map_err(failed)??;
            let ended = check_runner::run(
                app,
                id,
                Path::new(&place.script()),
                Path::new(&place.folder),
                JUDGE_MOST,
            )
            .await?;
            let answer = std::fs::read_to_string(place.answer()).unwrap_or_default();
            check_runs::remove(&place);
            Ok::<_, Failed>((ended, compare::judge_answer(&answer)))
        }
    }))
    .await;
    if app.runner.stopped(id) {
        return Ok(());
    }
    let mut does = Vec::new();
    for s in said {
        let (ended, d) = s?;
        if ended == check_runner::Ended::Stopped {
            return Ok(());
        }
        does.push(if matches!(ended, check_runner::Ended::Ran(_)) {
            d
        } else {
            Does::Unclear
        });
    }
    let mut conn = app.db.acquire().await.map_err(failed)?;
    if let Ok(mut c) = app.db.acquire().await {
        let _ = checking::heard(&mut c, id).await;
    }
    checking::judge_said(&mut conn, id, true, does[0].name())
        .await
        .map_err(failed)?;
    checking::judge_said(&mut conn, id, false, does[1].name())
        .await
        .map_err(failed)?;
    let (with, without) = compare::judged(does[0], does[1]);
    checking::followed(&mut conn, id, with, without)
        .await
        .map_err(failed)?;
    let ran = checking::ran(&mut conn, id)
        .await
        .map_err(failed)?
        .ok_or("the check is gone")?;
    shown(app, &mut conn, &ran).await.map_err(failed)?;
    Ok(())
}

/// The latest verdict of a part, at its text now, in the person's words.
pub async fn verdict_of(
    conn: &mut kelve_store::Conn,
    part: &skills::Part,
) -> kelve_store::Result<Option<PartVerdict>> {
    Ok(checking::latest_decided(conn, part.id, &part.body_hash)
        .await?
        .and_then(|d| {
            let v = CheckVerdict::of(&d.verdict)?;
            Some(PartVerdict {
                verdict: v,
                words: v.words().into(),
                line: d.line,
                used: d.used,
                partial: d.partial,
                checked_with: d.checked_with,
                at: kelve_core::Timestamp(kelve_store::at(d.at)),
            })
        }))
}

/// How many checks at a part's text found it changed nothing, after which
/// it isn't sent to the agent.
pub const NOTHING_TWICE: usize = 2;

/// Whether a part is sent to the agent: not once two checks at its text
/// found it changed nothing, unless the person kept it anyway.
pub async fn sent(conn: &mut kelve_store::Conn, part: &skills::Part) -> kelve_store::Result<bool> {
    if part.kept {
        return Ok(true);
    }
    let nothing = checking::all_decided(conn, part.id, &part.body_hash)
        .await?
        .iter()
        .filter(|d| CheckVerdict::of(&d.verdict).is_some_and(CheckVerdict::changed_nothing))
        .count();
    Ok(nothing < NOTHING_TWICE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checks_route_is_fixed_by_its_first_run_even_from_an_older_kelve() {
        let row = |id, agent: Option<&str>, route: Option<&str>| Ran {
            id,
            agent: agent.map(str::to_string),
            route: route.map(str::to_string),
            ..Ran::default()
        };
        // None prepared yet: kelve chooses.
        assert_eq!(fixed_route(&[row(1, None, None)]), None);
        // Prepared by this kelve, on the hook: every later run too.
        assert_eq!(
            fixed_route(&[
                row(2, Some("claude"), Some("folder")),
                row(1, Some("claude"), Some("hook"))
            ]),
            Some(Route::Hook)
        );
        // Its first run prepared before kelve chose, by an older kelve: the
        // folder, as that run was, though this kelve would choose the hook.
        assert_eq!(
            fixed_route(&[row(1, Some("codex"), None), row(2, None, None)]),
            Some(Route::Folder)
        );
    }
}
