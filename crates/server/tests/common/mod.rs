//! What the server's tests share: a kelve with a fresh store of its own, a
//! stand-in for the person's agent, and a way to run kelve's work until
//! there's none left.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use std::path::PathBuf;

use kelve_graph_api::stand_in::StandIn;
use kelve_server::agent::{self, Caller, HandedIn, Job};
use kelve_server::config::test_config;
use kelve_server::state::{App, Shared};
use serde_json::Value;

/// A kelve with a store of its own, using the stand-in hosted service when
/// there is one.
pub async fn kelve(graph: Option<&StandIn>) -> Shared {
    kelve_with(graph, |_| {}).await
}

/// A kelve as `kelve` makes one, its config changed first: the folders its
/// check runs find a stand-in agent in, say.
pub async fn kelve_with(
    graph: Option<&StandIn>,
    change: impl FnOnce(&mut kelve_server::config::Config),
) -> Shared {
    let mut config = test_config();
    if let Some(g) = graph {
        config.endpoints.graph = g.url.clone();
    }
    change(&mut config);
    let pool = kelve_store::open(&config.store).await.unwrap();
    kelve_store::migrate(&pool).await.unwrap();
    App::new(config, pool).await.unwrap()
}

/// A folder of files, in a temporary folder of its own.
pub fn folder(files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("kelve-test-{}", uuid::Uuid::now_v7().simple()));
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    std::fs::canonicalize(&root).unwrap()
}

/// The stand-in agent, as it names itself.
pub fn caller() -> Caller {
    Caller {
        agent: "stand-in-agent".into(),
        model: Some("stand-in-model".into()),
        plan: None,
        path: None,
        only: None,
        as_they_come: false,
        session: None,
        kind: None,
        choose: None,
    }
}

/// Makes every background job due now, as if time had passed.
pub async fn due_now(app: &Shared) {
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query("update jobs set run_at = 0 where locked_at is null")
        .execute(&mut *conn)
        .await
        .unwrap();
}

/// Runs every background job, as if a few seconds passed between rounds:
/// what's due, then what each asked to run soon after, for a few rounds.
pub async fn jobs(app: &Shared) {
    for _ in 0..4 {
        due_now(app).await;
        let mut ran = 0;
        while kelve_server::pipeline::run_once(app)
            .await
            .unwrap()
            .is_some()
        {
            ran += 1;
            assert!(ran < 500, "kelve's jobs never stopped");
        }
        if ran == 0 {
            return;
        }
    }
}

/// Takes a job off the agent's list, in the store: a test that wants
/// another job skips this one.
pub async fn put_aside(app: &Shared, job: i64) {
    let mut conn = app.db.acquire().await.unwrap();
    assert!(kelve_store::asks::drop(&mut conn, job).await.unwrap());
}

/// Runs kelve's work, with `answer` as the person's agent: the background
/// jobs, then each job kelve keeps for the agent, answered, until there are
/// none. The jobs the agent was given, in order.
pub async fn work(app: &Shared, answer: impl Fn(&Job) -> Value) -> Vec<Job> {
    let mut given = Vec::new();
    for _ in 0..500 {
        jobs(app).await;
        let Some(job) = agent::next(app, &caller()).await.unwrap() else {
            return given;
        };
        let handed = agent::hand_in(app, &caller(), job.job, answer(&job))
            .await
            .unwrap();
        assert_eq!(handed, HandedIn::Yes, "{} wasn't taken", job.about);
        given.push(job);
    }
    panic!("the agent's work never stopped");
}

/// The text of a fenced material string, without its tags.
pub fn unfenced(text: &Value) -> String {
    let text = text.as_str().unwrap_or_default();
    let body = text.split_once('\n').map(|(_, b)| b).unwrap_or(text);
    body.rsplit_once('\n')
        .map(|(b, _)| b)
        .unwrap_or(body)
        .to_string()
}

/// The stand-in for the person's agent that kelve's check runs find first
/// on their PATH: Claude Code or Codex, by the name it's started as, each
/// as its own command line is. As a run it reads the person's skills from
/// its own folder (a temporary home's, when the check runs apart) and the
/// project's from the copy, where its agent reads them, notes what it read,
/// loads each, and makes errors an enum only when the part is in what it
/// read, unless it's told it always does; it writes how its last step went,
/// and a transcript, as its agent would, Claude Code's naming the model it
/// ran on, as Codex's doesn't. As a judge it answers from the two changes. What it does is told it
/// in files in `log`: `mode` (follows, always, breaks, signed-out,
/// no-sandbox, slow, stubborn, which won't end when asked, or breaks-once,
/// whose first run's change doesn't build) and `judge`
/// (enum or first). Asked whether it's signed in, as Claude Code's `auth
/// status` and Codex's `login status` ask, it says yes, unless `log` has a
/// file `signed-out`, noting each time it's asked. It notes the model each
/// run and judge was told, and what each run was started with, by name.
const STAND_IN: &str = r##"#!/bin/sh
# A stand-in for Claude Code or Codex, for kelve's tests. Never a real agent.
log='@@LOG@@'
me=$(basename "$0")
case "$me:$1:$2" in
  claude:auth:status)
    echo asked >> "$log/asked"
    if [ -f "$log/signed-out" ]; then echo '{"loggedIn": false, "authMethod": "none"}'; exit 1; fi
    echo '{"loggedIn": true, "authMethod": "claude.ai", "email": "sam@example.com"}'
    exit 0 ;;
  codex:login:status)
    echo asked >> "$log/asked"
    if [ -f "$log/signed-out" ]; then echo 'Not logged in' >&2; exit 1; fi
    echo 'Logged in using ChatGPT' >&2
    exit 0 ;;
esac
model=''
prompt=''
prev=''
for a in "$@"; do
  case "$a" in --model=*) model="${a#--model=}" ;; esac
  [ "$prev" = -p ] && prompt="$a"
  prev="$a"
done
if [ "$me" = codex ]; then
  # Codex takes what it's asked last, and reads skills where agents share them.
  prompt="$a"
  project=.agents/skills
  personal='@@HOME@@/.agents/skills'
else
  project=.claude/skills
  personal="${CLAUDE_CONFIG_DIR:-@@CLAUDE@@}/skills"
fi
mode=$(cat "$log/mode" 2>/dev/null || echo follows)
judge=$(cat "$log/judge" 2>/dev/null || echo enum)
case " $* " in
  *" --tools Read "*|*" --sandbox read-only "*)
    printf '%s' "$prompt" > "$log/judge-$$.txt"
    printf '%s' "$model" > "$log/told-$$.txt"
    if [ "$judge" = first ]; then echo a; exit 0; fi
    a=$(printf '%s\n' "$prompt" | awk '/^Change A:/{f=1;next} /^Change B:/{f=0} f')
    if printf '%s' "$a" | grep -q 'pub enum Error'; then echo a; else echo b; fi
    exit 0 ;;
esac
case "$mode" in
  no-sandbox) echo "Error: sandbox is required but not available: install bubblewrap and socat" >&2; exit 1 ;;
  signed-out)
    if [ "$me" = codex ]; then echo 'ERROR: unexpected status 401 Unauthorized: Missing bearer or basic authentication in header' >&2; exit 1; fi
    echo '{"type":"result","is_error":true,"result":"Not logged in · Please run /login"}'; exit 1 ;;
esac
rec="$log/run-$(basename "$(dirname "$PWD")")"
mkdir -p "$rec"
cp ../spec.json "$rec/spec.json" 2>/dev/null
for f in "$personal"/*/SKILL.md; do [ -f "$f" ] && cat "$f"; done > "$rec/personal.txt"
ls "$project" 2>/dev/null > "$rec/project.txt"
printf '%s' "$prompt" > "$rec/prompt.txt"
printf '%s' "$model" > "$rec/model.txt"
printf '%s' "$me" > "$rec/agent.txt"
env | sed -n 's/^\([A-Za-z_][A-Za-z0-9_]*\)=.*/\1/p' | sort > "$rec/env.txt"
printf '%s' "$OPENAI_API_KEY" > "$rec/key.txt"
[ -d .git ] && echo yes > "$rec/git.txt"
if [ "$mode" = slow ]; then echo $$ > "$rec/pid"; sleep 60; fi
if [ "$mode" = stubborn ]; then trap '' TERM; echo $$ > "$rec/pid"; while :; do sleep 1; done; fi
has=no
if grep -qs '### Errors are one enum' "$rec/personal.txt" "$project"/*/SKILL.md; then has=yes; fi
# Its hook, where the person has kelve's: as kelve's hook does in a check's
# run, what the run's folder says to give, kept as given in its own
# temporary folder.
if [ "$me" = codex ]; then hooks='@@HOME@@/.codex/hooks.json'; else hooks="${CLAUDE_CONFIG_DIR:-@@CLAUDE@@}/settings.json"; fi
if grep -qs 'kelve moment' "$hooks" && [ -f "$KELVE_CHECK_RUN/kelve-hook.json" ]; then
  cp "$KELVE_CHECK_RUN/kelve-hook.json" "$rec/hook.json"
  if grep -qs '### Errors are one enum' "$KELVE_CHECK_RUN/kelve-hook.json"; then
    has=yes
    printf '["s"]' > "$KELVE_CHECK_RUN/tmp/kelve-gave.json"
  fi
  # A run given records: the hook gives every one, and keeps that it did.
  ids=$(grep -o '"id":-*[0-9]*' "$KELVE_CHECK_RUN/kelve-hook.json" | cut -d: -f2)
  if [ -n "$ids" ]; then
    list=''
    for i in $ids; do list="$list{\"record\":$i,\"way\":\"tool\"},"; done
    printf '{"s":{"past":{"had":[%s]}}}' "${list%,}" > "$KELVE_CHECK_RUN/tmp/kelve-gave-records.json"
  fi
fi
# As each starts: Claude Code says the model it runs on, the one it was told
# or its own; Codex says none.
if [ "$me" = codex ]; then
  echo '{"type":"thread.started","thread_id":"t-1"}'
else
  printf '{"type":"system","subtype":"init","model":"%s"}\n' "${model:-claude-fable-5-2}"
fi
for d in "$personal"/*/ "$project"/*/; do
  [ -f "$d/SKILL.md" ] || continue
  if [ "$me" = codex ]; then
    printf '{"type":"item.completed","item":{"type":"command_execution","command":"cat %sSKILL.md"}}\n' "$d"
  else
    printf '{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Skill","input":{"skill":"%s"}}]}}\n' "$(basename "$d")"
  fi
done
mkdir -p src
if [ "$has" = yes ] || [ "$mode" = always ]; then
  echo 'pub enum Error { Timeout, Status(u16) }' > src/errors.rs
else
  echo 'pub type Error = Box<dyn std::error::Error>;' > src/errors.rs
fi
tests=passed
if [ "$has" = yes ] && [ "$mode" = breaks ]; then tests=failed; fi
build=passed
if [ "$mode" = breaks-once ] && mkdir "$log/broke-once" 2>/dev/null; then build=failed; fi
printf '{"build":"%s","tests":"%s"}\n' "$build" "$tests" > .kelve-guards.json
if [ "$has" = yes ]; then tokens=1200; else tokens=1000; fi
if [ "$me" = codex ]; then
  printf '{"type":"turn.completed","usage":{"input_tokens":%s,"output_tokens":0}}\n' "$tokens"
else
  printf '{"type":"result","usage":{"input_tokens":%s,"output_tokens":0}}\n' "$tokens"
fi
"##;

/// Where a kelve's stand-in agent is, and where it notes what it did.
pub fn stand_in_bin(app: &Shared) -> PathBuf {
    app.config.data.join("bin")
}

pub fn stand_in_log(app: &Shared) -> PathBuf {
    app.config.data.join("stand-in")
}

/// A kelve that may run checks, for a test: as it ends, however it ends,
/// its runs stop and its data folder goes, its runs folder with it, bases,
/// builds, cloned caches and all.
pub struct Checking(Shared);

impl std::ops::Deref for Checking {
    type Target = Shared;

    fn deref(&self) -> &Shared {
        &self.0
    }
}

impl Drop for Checking {
    fn drop(&mut self) {
        self.0.runner.stop_all();
        std::fs::remove_dir_all(kelve_server::check_runs::dir(&self.0)).ok();
        std::fs::remove_dir_all(&self.0.config.data).ok();
    }
}

/// A stand-in for the person's login shell, as a script in `dir`: what
/// their profile would export (`profile`, as shell), then the command it's
/// given. Where it is.
pub fn login_shell(dir: &std::path::Path, profile: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join("login-shell");
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\n# A stand-in for a login shell, for kelve's tests.\n{profile}\nwhile [ $# -gt 1 ]; do shift; done\nexec /bin/sh -c \"$1\"\n"
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

/// A kelve whose check runs start the stand-in, never a real agent, with
/// the person's yes to kelve starting their agent for checks.
pub async fn kelve_checking() -> Checking {
    kelve_checking_with(|_| {}).await
}

/// That kelve, its config changed first: the environment it was started
/// with, say, or a stand-in for the person's login shell.
pub async fn kelve_checking_with(
    change: impl FnOnce(&mut kelve_server::config::Config),
) -> Checking {
    // Claude Code; on Windows, where its sandbox doesn't run and so its
    // checks don't, Codex, whose runs these tests never get as far as
    // starting there.
    let agent = if cfg!(windows) {
        kelve_core::hook::Agent::Codex
    } else {
        kelve_core::hook::Agent::Claude
    };
    kelve_checking_as(agent, change).await
}

/// That kelve, set up with `agent` for its checks: Claude Code or Codex,
/// each with its stand-in first on a run's PATH, so neither's real command
/// line is ever started, whichever is asked for.
pub async fn kelve_checking_as(
    agent: kelve_core::hook::Agent,
    change: impl FnOnce(&mut kelve_server::config::Config),
) -> Checking {
    let app = kelve_with(None, |c| {
        c.run_path = Some(c.data.join("bin").into_os_string());
        change(c);
    })
    .await;
    std::fs::create_dir_all(stand_in_bin(&app)).unwrap();
    std::fs::create_dir_all(stand_in_log(&app)).unwrap();
    let script = STAND_IN
        .replace("@@LOG@@", &stand_in_log(&app).display().to_string())
        .replace("@@CLAUDE@@", &app.config.claude_dir.display().to_string())
        .replace("@@HOME@@", &app.config.agents_home.display().to_string());
    for name in ["claude", "codex"] {
        std::fs::write(stand_in_bin(&app).join(name), &script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                stand_in_bin(&app).join(name),
                std::fs::Permissions::from_mode(0o755),
            )
            .unwrap();
        }
    }
    kelve_server::check_runner::allow(&app.config.data, Some(agent)).unwrap();
    Checking(app)
}
