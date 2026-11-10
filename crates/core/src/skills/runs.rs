//! A check's runs, in any agent: the portable run spec kelve writes for
//! each, close to Harbor's task format (an instruction, an environment, and
//! what comes back), and how kelve reads what comes back.
//!
//! kelve never starts an agent. It prepares each run in its own folder: a
//! fresh copy of the commit the task started from, with no history; a
//! temporary home for the agent's config, so no global skills, memory or
//! hook reach it; the person's skills installed in that home the way the
//! agent reads them, the same in both runs but for the part; and the
//! request, cleaned. The person's agent (kelve's jobs session) starts each
//! run headless, as its own agent, with the command here, and kelve reads
//! the folder, the transcript and what the agent says of the build and the
//! tests (research/checks-review-method.md, §5 and §7).

use serde::Serialize;
use serde_json::{Value, json};

use crate::hook::Agent;

/// The spec's format.
pub const SPEC: &str = "kelve.run/1";
/// How long a run may take, in seconds: the job's hold covers it.
pub const TIMEOUT_S: u64 = 40 * 60;
/// The most turns a run takes, where the agent can be told.
pub const MOST_TURNS: u32 = 80;

/// How an agent is run headless for a check, and kept apart from the
/// person's own set-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub agent: Agent,
    /// The command the agent runs as.
    pub bin: &'static str,
    /// Where it reads the person's own skills, from its home.
    pub skills: &'static str,
    /// Its own config folder variable, set inside the temporary home, with
    /// the folder from the home: `CLAUDE_CONFIG_DIR`, `.claude`.
    pub config: Option<(&'static str, &'static str)>,
    /// What it signs in with, from the environment the jobs session runs
    /// in, which the run keeps: none needed when the sign-in is carried by
    /// `setup`.
    pub sign_in: &'static [&'static str],
    /// A shell line that carries its sign-in into the temporary home, run
    /// before the run, with `{home}` for the home.
    pub carry: Option<&'static str>,
    /// What can't be kept apart in its runs, said plainly.
    pub partial: Option<&'static str>,
}

/// Carries Claude Code's sign-in into a run's temporary home, unless a
/// token or key is given another way: its credentials, from the macOS
/// keychain, where Claude Code keeps them for its own folder (a different
/// folder reads a different entry), else from its credentials file, written
/// so only the person can read them; and its first run marked done.
const CLAUDE_CARRY: &str = "mkdir -p {home}/.claude && printf '{\"hasCompletedOnboarding\":true}' > {home}/.claude/.claude.json && if [ -z \"$CLAUDE_CODE_OAUTH_TOKEN$ANTHROPIC_API_KEY\" ] && [ ! -s {folder}/sign-in ]; then (umask 077; c=$(security find-generic-password -s 'Claude Code-credentials' -w 2>/dev/null) && printf '%s' \"$c\" > {home}/.claude/.credentials.json || cp \"${CLAUDE_CONFIG_DIR:-$HOME/.claude}/.credentials.json\" {home}/.claude/.credentials.json 2>/dev/null || true); fi";

/// The file in a run's folder holding the Claude Code token kelve keeps
/// sealed for check runs, when it keeps one: read into the run's
/// environment by its command, and gone with the folder.
pub const TOKEN_FILE: &str = "sign-in";

const RECIPES: [Recipe; 8] = [
    // Claude Code on a subscription: its sign-in is carried into the
    // temporary home, from the macOS keychain or its credentials file
    // (`claude plugin eval` does the same for its own runs, but runs a suite
    // of graded cases in empty folders, not a task in a copy of the
    // project). A token from `claude setup-token`, or a key, in the
    // environment, or a token kelve keeps sealed (`TOKEN_FILE`), goes first.
    Recipe {
        agent: Agent::Claude,
        bin: "claude",
        skills: ".claude/skills",
        config: Some(("CLAUDE_CONFIG_DIR", ".claude")),
        sign_in: &[],
        carry: Some(CLAUDE_CARRY),
        partial: None,
    },
    Recipe {
        agent: Agent::Codex,
        bin: "codex",
        skills: ".agents/skills",
        config: Some(("CODEX_HOME", ".codex")),
        sign_in: &[],
        carry: Some(
            "mkdir -p {home}/.codex && cp \"$HOME/.codex/auth.json\" {home}/.codex/ 2>/dev/null || true",
        ),
        partial: None,
    },
    Recipe {
        agent: Agent::Gemini,
        bin: "gemini",
        skills: ".gemini/skills",
        config: Some(("GEMINI_CLI_HOME", "")),
        sign_in: &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
        carry: None,
        partial: None,
    },
    Recipe {
        agent: Agent::Qwen,
        bin: "qwen",
        skills: ".qwen/skills",
        config: None,
        sign_in: &["OPENAI_API_KEY", "DASHSCOPE_API_KEY"],
        carry: None,
        partial: None,
    },
    Recipe {
        agent: Agent::Copilot,
        bin: "copilot",
        skills: ".copilot/skills",
        config: Some(("COPILOT_HOME", ".copilot")),
        sign_in: &["COPILOT_GITHUB_TOKEN", "GH_TOKEN"],
        carry: None,
        partial: Some("Skills your GitHub organisation shares with Copilot load in both runs."),
    },
    Recipe {
        agent: Agent::Droid,
        bin: "droid",
        skills: ".factory/skills",
        config: None,
        sign_in: &["FACTORY_API_KEY"],
        carry: None,
        partial: None,
    },
    Recipe {
        agent: Agent::Augment,
        bin: "auggie",
        skills: ".agents/skills",
        config: None,
        sign_in: &["AUGMENT_SESSION_AUTH"],
        carry: None,
        partial: None,
    },
    Recipe {
        agent: Agent::Cursor,
        bin: "cursor-agent",
        skills: ".cursor/skills",
        config: Some(("CURSOR_CONFIG_DIR", ".cursor")),
        sign_in: &["CURSOR_API_KEY"],
        carry: None,
        partial: Some(
            "Your Cursor account’s own rules and plugins load in both runs: Cursor can’t run without them.",
        ),
    },
];

/// How an agent is run for a check: none for one that can't be run
/// headless.
pub fn recipe(agent: Agent) -> Option<Recipe> {
    RECIPES.into_iter().find(|r| r.agent == agent)
}

/// The agents a check can run in, by name.
pub fn agents() -> Vec<&'static str> {
    RECIPES.iter().map(|r| r.agent.name()).collect()
}

/// A path, quoted for a POSIX shell.
pub fn quote(path: &str) -> String {
    format!("'{}'", path.replace('\'', "'\\''"))
}

/// Where a run lives: every path is in kelve's own folder for runs, named
/// at random, the same way for both runs of a pair, so nothing in a path
/// says which had the part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Place {
    /// The run's name: `r-` and random letters.
    pub run: String,
    pub folder: String,
    /// The fresh copy the agent works in.
    pub work: String,
    /// Its temporary home.
    pub home: String,
    /// The request, as a file.
    pub request: String,
}

impl Place {
    pub fn new(runs: &str, run: &str) -> Place {
        let folder = format!("{}/{run}", runs.trim_end_matches('/'));
        Place {
            run: run.to_string(),
            work: format!("{folder}/work"),
            home: format!("{folder}/home"),
            request: format!("{folder}/request.md"),
            folder,
        }
    }

    pub fn transcript(&self) -> String {
        format!("{}/transcript.jsonl", self.folder)
    }

    pub fn guards(&self) -> String {
        format!("{}/guards.json", self.folder)
    }

    /// For a judge: the question, as a file, and its answer.
    pub fn prompt(&self) -> String {
        format!("{}/prompt.md", self.folder)
    }
}

/// The headless command that runs the agent in `place`, reading the prompt
/// from `input`, writing what it does to `out`: as its own agent, in the
/// temporary home, with the request as given.
fn command(r: &Recipe, place: &Place, input: &str, out: &str, judge: bool) -> String {
    let home = quote(&place.home);
    let mut env = vec![
        format!("HOME={home}"),
        format!("XDG_CONFIG_HOME={home}/.config"),
    ];
    if let Some((var, dir)) = r.config {
        env.push(if dir.is_empty() {
            format!("{var}={home}")
        } else {
            format!("{var}={home}/{dir}")
        });
    }
    if r.agent == Agent::Claude {
        env.push("CLAUDE_CODE_DISABLE_AUTO_MEMORY=1".into());
    }
    let ask = format!("\"$(cat {})\"", quote(input));
    // The token kelve keeps for check runs, when it's there.
    let token = if r.agent == Agent::Claude {
        let file = quote(&format!("{}/{TOKEN_FILE}", place.folder));
        format!("if [ -s {file} ]; then export CLAUDE_CODE_OAUTH_TOKEN=\"$(cat {file})\"; fi; ")
    } else {
        String::new()
    };
    let work = quote(&place.work);
    let run = match (r.agent, judge) {
        (Agent::Claude, false) => format!(
            "claude -p {ask} --output-format stream-json --verbose --permission-mode acceptEdits --allowedTools Bash,Read,Edit,Write,Glob,Grep,Skill --strict-mcp-config --max-turns {MOST_TURNS}"
        ),
        (Agent::Claude, true) => format!(
            "claude -p {ask} --output-format text --strict-mcp-config --max-turns 3 --allowedTools Read"
        ),
        (Agent::Codex, false) => format!(
            "codex exec --json --sandbox workspace-write --skip-git-repo-check --ephemeral {ask}"
        ),
        (Agent::Codex, true) => {
            format!("codex exec --sandbox read-only --skip-git-repo-check --ephemeral {ask}")
        }
        (Agent::Gemini, false) => format!("gemini -p {ask} -o stream-json --approval-mode yolo"),
        (Agent::Gemini, true) => format!("gemini -p {ask}"),
        (Agent::Qwen, false) => format!("qwen -p {ask} -o stream-json --approval-mode yolo"),
        (Agent::Qwen, true) => format!("qwen -p {ask}"),
        (Agent::Copilot, false) => format!(
            "copilot -p {ask} --allow-all-tools --no-ask-user --disable-builtin-mcps --output-format json"
        ),
        (Agent::Copilot, true) => format!("copilot -p {ask} --no-ask-user --disable-builtin-mcps"),
        (Agent::Droid, false) => {
            format!("droid exec --auto medium -o stream-json --cwd {work} {ask}")
        }
        (Agent::Droid, true) => format!("droid exec --cwd {work} {ask}"),
        (Agent::Augment, false) => format!(
            "auggie --print --mode json --no-session --no-rules --no-extensions -w {work} {ask}"
        ),
        (Agent::Augment, true) => {
            format!("auggie --print --no-session --no-rules --no-extensions -w {work} {ask}")
        }
        (Agent::Cursor, false) => {
            format!("cursor-agent -p {ask} --force --output-format stream-json --workspace {work}")
        }
        (Agent::Cursor, true) => format!("cursor-agent -p {ask} --workspace {work}"),
        _ => String::new(),
    };
    format!(
        "{token}cd {work} && env -u CLAUDECODE {} {run} > {} 2> {}",
        env.join(" "),
        quote(out),
        quote(&format!("{}/stderr.txt", place.folder)),
    )
}

/// A recipe's line carrying its sign-in, for a run's place.
fn carried(carry: &str, place: &Place) -> String {
    carry
        .replace("{home}", &quote(&place.home))
        .replace("{folder}", &quote(&place.folder))
}

/// A run's spec, as the jobs session is given it.
pub fn spec(r: &Recipe, job: i64, place: &Place, start: &str, skills: &[String]) -> Value {
    let work = quote(&place.work);
    let mut setup = vec![format!(
        "cd {work} && git init -q && git add -A && git -c user.name=kelve -c user.email=check@kelve.invalid -c commit.gpgsign=false commit -qm start"
    )];
    if let Some(carry) = r.carry {
        setup.push(carried(carry, place));
    }
    json!({
        "spec": SPEC,
        "job": job,
        "run": place.run,
        "agent": r.agent.name(),
        "folder": place.folder,
        "work": place.work,
        "home": place.home,
        "task": { "request": place.request, "start": start },
        "skills": { "installed": format!("{}/{}", place.home, r.skills), "names": skills },
        "isolation": {
            "home": "temporary",
            "repo": "single-commit",
            "signIn": r.sign_in,
            "partial": r.partial,
        },
        "setup": setup,
        "command": command(r, place, &place.request, &place.transcript(), false),
        "limits": { "timeoutSeconds": TIMEOUT_S, "maxTurns": MOST_TURNS },
        "outputs": {
            "transcript": place.transcript(),
            "guards": place.guards(),
            "guardsShape": { "build": "passed | failed | none", "tests": "passed | failed | none" },
        },
    })
}

/// A blind judge's spec: a fresh session in its own temporary home, with no
/// skills, reading the question kelve wrote and answering in a word.
pub fn judge_spec(r: &Recipe, job: i64, place: &Place) -> Value {
    let answer = format!("{}/answer.txt", place.folder);
    let mut setup = vec![format!("mkdir -p {}", quote(&place.work))];
    if let Some(carry) = r.carry {
        setup.push(carried(carry, place));
    }
    json!({
        "spec": SPEC,
        "job": job,
        "run": place.run,
        "agent": r.agent.name(),
        "folder": place.folder,
        "work": place.work,
        "home": place.home,
        "task": { "prompt": place.prompt() },
        "isolation": { "home": "temporary", "signIn": r.sign_in, "partial": r.partial },
        "setup": setup,
        "command": command(r, place, &place.prompt(), &answer, true),
        "limits": { "timeoutSeconds": 600 },
        "outputs": { "answer": answer },
    })
}

/// What a run's transcript shows: whether it loaded the skill, the tokens
/// it used, and the commands it ran.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Transcript {
    pub loaded: Option<bool>,
    pub tokens: Option<u64>,
    pub commands: Vec<String>,
    /// It ended because the agent couldn't sign in from the run's home.
    pub signed_out: bool,
}

/// What an agent says when it can't sign in: Claude Code's "Invalid API
/// key · Please run /login", "Not logged in", a token that's turned away.
const SIGNED_OUT: [&str; 6] = [
    "please run /login",
    "not logged in",
    "invalid api key",
    "invalid bearer token",
    "oauth token has expired",
    "authentication_error",
];

/// Whether what an agent wrote says it couldn't sign in.
pub fn signed_out(text: &str) -> bool {
    let lower = text.to_lowercase();
    SIGNED_OUT.iter().any(|s| lower.contains(s))
}

/// Reads a transcript, one JSON event a line, as each agent writes its own
/// (§6 of research/checks-review-method.md): a skill loaded is a tool call
/// to `Skill` or `activate_skill` naming it, or a read of its `SKILL.md`;
/// tokens are the final result's usage, or the turns' added up; commands
/// are every `command` a tool was given. Lines that aren't JSON are passed
/// over.
pub fn read_transcript(text: &str, skill: &str) -> Transcript {
    let mut t = Transcript::default();
    let mut any = false;
    let mut loaded = false;
    let (mut summed, mut last): (u64, Option<u64>) = (0, None);
    let path = format!("skills/{skill}/SKILL.md");
    for line in text.lines() {
        let Ok(event) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        any = true;
        visit(&event, &mut |key, v| match (key, v) {
            ("command", Value::String(c)) => t.commands.push(c.chars().take(500).collect()),
            ("command", Value::Array(parts)) => t.commands.push(
                parts
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
            _ => {}
        });
        if names_skill(&event, skill) || line.contains(&path) {
            loaded = true;
        }
        let usage = |u: &Value| -> Option<u64> {
            let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
            let total = n("input_tokens") + n("output_tokens") + n("cache_creation_input_tokens");
            (total > 0)
                .then_some(total)
                .or_else(|| u.get("total_tokens").and_then(Value::as_u64))
        };
        if event["type"] == "result" {
            if event["is_error"] == true && signed_out(&event.to_string()) {
                t.signed_out = true;
            }
            if let Some(u) = event.get("usage").and_then(usage) {
                last = Some(u);
            } else if let Some(n) = event.pointer("/stats/total_tokens").and_then(Value::as_u64) {
                last = Some(n);
            }
        } else if let Some(u) = event.get("usage").and_then(usage) {
            summed += u;
        }
    }
    if any {
        t.loaded = Some(loaded);
        t.tokens = last.or((summed > 0).then_some(summed));
    }
    t
}

/// Calls `f` with every key and value in a JSON value, however deep.
fn visit(v: &Value, f: &mut impl FnMut(&str, &Value)) {
    match v {
        Value::Object(map) => {
            for (k, x) in map {
                f(k, x);
                visit(x, f);
            }
        }
        Value::Array(xs) => xs.iter().for_each(|x| visit(x, f)),
        _ => {}
    }
}

/// Whether an event holds a tool call that loads `skill`: an object naming
/// `Skill`, `skill` or `activate_skill`, with the skill's name in it.
fn names_skill(v: &Value, skill: &str) -> bool {
    match v {
        Value::Object(map) => {
            let tool = ["name", "tool_name", "toolName"].iter().any(|k| {
                map.get(*k)
                    .and_then(Value::as_str)
                    .is_some_and(|n| matches!(n, "Skill" | "skill" | "activate_skill"))
            });
            if tool && v.to_string().contains(&format!("\"{skill}\"")) {
                return true;
            }
            map.values().any(|x| names_skill(x, skill))
        }
        Value::Array(xs) => xs.iter().any(|x| names_skill(x, skill)),
        _ => false,
    }
}

/// What the agent says of a run's build and tests, as it ran them in the
/// run's copy: whether the change broke either. Anything but `failed` is
/// not broken: a project with no tests breaks none.
pub fn broke(guards: &Value) -> bool {
    ["build", "tests"]
        .iter()
        .any(|k| guards.get(*k).and_then(Value::as_str) == Some("failed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_headless_agent_has_a_recipe_and_cursor_says_what_it_cant_keep_apart() {
        for name in [
            "claude", "codex", "gemini", "qwen", "copilot", "droid", "augment", "cursor",
        ] {
            assert!(recipe(Agent::parse(name).unwrap()).is_some(), "{name}");
        }
        assert!(recipe(Agent::Kiro).is_none());
        assert!(recipe(Agent::Cursor).unwrap().partial.is_some());
        assert!(recipe(Agent::Claude).unwrap().partial.is_none());
    }

    #[test]
    fn a_spec_runs_the_agent_in_its_own_home_and_copy_and_names_no_arm() {
        let place = Place::new("/k/runs", "r-ab12cd");
        let spec = spec(
            &recipe(Agent::Claude).unwrap(),
            7,
            &place,
            "8fff36a",
            &["rust".into()],
        );
        let command = spec["command"].as_str().unwrap();
        assert!(command.contains(
            "cd '/k/runs/r-ab12cd/work' && env -u CLAUDECODE HOME='/k/runs/r-ab12cd/home'"
        ));
        assert!(command.contains("CLAUDE_CONFIG_DIR='/k/runs/r-ab12cd/home'/.claude"));
        assert!(command.contains("claude -p \"$(cat '/k/runs/r-ab12cd/request.md')\""));
        assert!(command.contains("> '/k/runs/r-ab12cd/transcript.jsonl'"));
        assert_eq!(
            spec["skills"]["installed"],
            "/k/runs/r-ab12cd/home/.claude/skills"
        );
        assert!(spec["setup"][0].as_str().unwrap().contains("git init -q"));
        let text = spec.to_string();
        for arm in ["with", "without", "part"] {
            assert!(!text.contains(&format!("\"{arm}\"")), "{arm}");
        }
        // Claude Code carries its sign-in into the home, and takes the
        // token kelve keeps when there's one.
        let carry = spec["setup"][1].as_str().unwrap();
        assert!(carry.contains("security find-generic-password -s 'Claude Code-credentials'"));
        assert!(carry.contains("'/k/runs/r-ab12cd/home'/.claude/.credentials.json"));
        assert!(carry.contains("[ ! -s '/k/runs/r-ab12cd'/sign-in ]"));
        assert!(command.starts_with(
            "if [ -s '/k/runs/r-ab12cd/sign-in' ]; then export CLAUDE_CODE_OAUTH_TOKEN="
        ));
        assert_eq!(spec["isolation"]["signIn"], json!([]));
        // Codex carries its sign-in into the home by copying it.
        let codex = super::spec(&recipe(Agent::Codex).unwrap(), 7, &place, "8fff36a", &[]);
        assert!(
            codex["setup"][1]
                .as_str()
                .unwrap()
                .contains(".codex/auth.json")
        );
        assert!(
            codex["command"]
                .as_str()
                .unwrap()
                .contains("codex exec --json")
        );
        // A path with a quote in it stays one argument.
        assert_eq!(quote("/a'b"), "'/a'\\''b'");
    }

    #[test]
    fn a_transcript_says_whether_the_skill_loaded_its_tokens_and_its_commands() {
        let claude = r#"{"type":"system","subtype":"init","tools":["Bash","Skill"]}
{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Skill","input":{"skill":"rust"}}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"cargo test"}}],"usage":{"input_tokens":5,"output_tokens":5}}}
not json
{"type":"result","usage":{"input_tokens":1200,"output_tokens":300}}"#;
        let t = read_transcript(claude, "rust");
        assert_eq!(t.loaded, Some(true));
        assert_eq!(t.tokens, Some(1500));
        assert_eq!(t.commands, ["cargo test"]);
        assert_eq!(read_transcript(claude, "python").loaded, Some(false));

        // Codex: the skill read as a file, tokens turn by turn.
        let codex = r#"{"type":"item.completed","item":{"type":"command_execution","command":"cat /h/.agents/skills/rust/SKILL.md"}}
{"type":"turn.completed","usage":{"input_tokens":100,"output_tokens":20}}
{"type":"turn.completed","usage":{"input_tokens":50,"output_tokens":10}}"#;
        let t = read_transcript(codex, "rust");
        assert_eq!(t.loaded, Some(true));
        assert_eq!(t.tokens, Some(180));
        // Gemini's activate_skill.
        let gemini =
            r#"{"type":"tool_use","tool_name":"activate_skill","parameters":{"name":"rust"}}"#;
        assert_eq!(read_transcript(gemini, "rust").loaded, Some(true));
        // Nothing to read says nothing.
        assert_eq!(read_transcript("", "rust"), Transcript::default());
        // A run that couldn't sign in says so.
        let out =
            r#"{"type":"result","is_error":true,"result":"Invalid API key · Please run /login"}"#;
        assert!(read_transcript(out, "rust").signed_out);
        assert!(!read_transcript(claude, "rust").signed_out);
    }

    #[test]
    fn only_a_failed_build_or_test_run_is_broken() {
        assert!(broke(&json!({ "build": "passed", "tests": "failed" })));
        assert!(!broke(&json!({ "build": "passed", "tests": "none" })));
        assert!(!broke(&Value::Null));
    }
}
