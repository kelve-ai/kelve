//! A check's runs, in any agent: the portable run spec kelve writes for
//! each, close to Harbor's task format (an instruction, an environment, and
//! what comes back), and how kelve reads what comes back.
//!
//! kelve never starts an agent. Both runs of a pair are the person's own
//! agent as it is: their home, sign-in, settings, other skills and
//! instruction files, the same in both. What makes them a pair is the part
//! alone. While a part is checked it's held back from everything sent to the
//! agent (`server::skill_checks::held`), so their own skills don't carry it
//! in either run; and only the run with it gets it, in its own copy of the
//! project, through the agent's project skills folder, or, for an agent with
//! none, as a section of the copy's `AGENTS.md` (`addition`). Each run is a
//! fresh copy of the commit the task started from, with no history, and the
//! request, cleaned. The person's agent (kelve's jobs session) starts each
//! run headless, as its own agent, with the command here, and kelve reads
//! the folder, the transcript and what the agent says of the build and the
//! tests (research/checks-review-method.md, §5 and §7).
//!
//! Only when the agent's own set-up would carry the part in both runs, as a
//! copy of it kelve can't hold back, does a check fall back to a temporary
//! home for the agent's settings, with the person's skills as they're sent
//! installed there and a sign-in from the environment, or, for Claude Code,
//! the token kelve keeps for it. Said plainly, as the check's `apart`.

use serde::Serialize;
use serde_json::{Value, json};

use crate::hook::Agent;
use crate::skills::{MOST_NAME, Skill, normalise};

/// The spec's format.
pub const SPEC: &str = "kelve.run/1";
/// How long a run may take, in seconds: the job's hold covers it.
pub const TIMEOUT_S: u64 = 40 * 60;
/// The most turns a run takes, where the agent can be told.
pub const MOST_TURNS: u32 = 80;

/// How an agent is run headless for a check, and where it reads skills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub agent: Agent,
    /// The command the agent runs as.
    pub bin: &'static str,
    /// Where it reads a project's own skills, in the project: the run with
    /// the part gets it there. None for an agent with no such folder, which
    /// gets it as a section of the copy's `AGENTS.md`.
    pub project: Option<&'static str>,
    /// Where it reads the person's own skills, from their home: a copy of
    /// the part kelve can't hold back there means a temporary home. The
    /// first is where a temporary home has them.
    pub personal: &'static [&'static str],
    /// Its own config folder variable, set inside a temporary home, with the
    /// folder from the home: `CLAUDE_CONFIG_DIR`, `.claude`.
    pub config: Option<(&'static str, &'static str)>,
    /// What it signs in with in a temporary home, from the environment the
    /// jobs session runs in, which the run keeps. kelve never copies a
    /// sign-in.
    pub sign_in: &'static [&'static str],
}

/// The file in a run's folder holding the Claude Code token kelve keeps
/// sealed for check runs in a temporary home, when it keeps one: read into
/// the run's environment by its command, and gone with the folder.
pub const TOKEN_FILE: &str = "sign-in";

// Where each agent reads skills, from its docs (November 2026): its own
// project folder first, then the personal folders it reads, its own first.
const RECIPES: [Recipe; 8] = [
    Recipe {
        agent: Agent::Claude,
        bin: "claude",
        project: Some(".claude/skills"),
        personal: &[".claude/skills"],
        config: Some(("CLAUDE_CONFIG_DIR", ".claude")),
        sign_in: &["CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY"],
    },
    Recipe {
        agent: Agent::Codex,
        bin: "codex",
        project: Some(".agents/skills"),
        personal: &[".agents/skills", ".codex/skills"],
        config: Some(("CODEX_HOME", ".codex")),
        sign_in: &["CODEX_API_KEY"],
    },
    Recipe {
        agent: Agent::Gemini,
        bin: "gemini",
        project: Some(".gemini/skills"),
        personal: &[".gemini/skills", ".agents/skills"],
        config: Some(("GEMINI_CLI_HOME", "")),
        sign_in: &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
    },
    Recipe {
        agent: Agent::Qwen,
        bin: "qwen",
        project: Some(".qwen/skills"),
        personal: &[".qwen/skills", ".agents/skills"],
        config: None,
        sign_in: &["OPENAI_API_KEY", "DASHSCOPE_API_KEY"],
    },
    Recipe {
        agent: Agent::Copilot,
        bin: "copilot",
        project: Some(".github/skills"),
        personal: &[".copilot/skills", ".agents/skills", ".claude/skills"],
        config: Some(("COPILOT_HOME", ".copilot")),
        sign_in: &["COPILOT_GITHUB_TOKEN", "GH_TOKEN"],
    },
    Recipe {
        agent: Agent::Droid,
        bin: "droid",
        project: Some(".factory/skills"),
        personal: &[".factory/skills", ".agents/skills"],
        config: None,
        sign_in: &["FACTORY_API_KEY"],
    },
    Recipe {
        agent: Agent::Augment,
        bin: "auggie",
        project: Some(".augment/skills"),
        personal: &[".augment/skills", ".claude/skills", ".agents/skills"],
        config: None,
        sign_in: &["AUGMENT_SESSION_AUTH"],
    },
    Recipe {
        agent: Agent::Cursor,
        bin: "cursor-agent",
        project: Some(".cursor/skills"),
        personal: &[
            ".cursor/skills",
            ".agents/skills",
            ".claude/skills",
            ".codex/skills",
        ],
        config: Some(("CURSOR_CONFIG_DIR", ".cursor")),
        sign_in: &["CURSOR_API_KEY"],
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
    /// A temporary home, made only when a check can't run on the agent as
    /// it is.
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

/// The name the part goes by, as a skill of its own in the run with it: the
/// skill's name and the part's heading, as the format allows a name. Never
/// the skill's own name: an agent reading the person's skill of that name
/// first (Claude Code's personal skills win over a project's) would never
/// read it.
pub fn part_name(skill: &str, heading: &str) -> String {
    let mut slug = String::new();
    for c in normalise(heading).chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    let slug = if slug.is_empty() { "part" } else { slug };
    let name: String = format!("{skill}-{slug}").chars().take(MOST_NAME).collect();
    name.trim_end_matches('-').to_string()
}

/// What the run with the part gets in its copy of the project, and the run
/// without it doesn't: the file, from the copy's root, and its text, added
/// to what's there when `append`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Addition {
    pub path: String,
    pub text: String,
    pub append: bool,
    /// The skill it's read as, when it's one: whether a run loaded it says
    /// whether the part reached it.
    pub name: Option<String>,
}

/// The part with this heading of the skill `text`, as the run with it gets
/// it: a skill of its own in the agent's project skills folder, with the
/// skill's description, so the agent reads it when it would read the
/// skill; or, for an agent with none, a section of `AGENTS.md`. None when
/// the skill has no such part.
pub fn addition(r: &Recipe, skill: &str, text: &str, heading: &str) -> Option<Addition> {
    let parsed = Skill::parse(text);
    let part = parsed.part(heading)?;
    let title = parsed.title().unwrap_or_else(|| skill.to_string());
    let section = part.section.as_deref().filter(|s| !s.trim().is_empty());
    Some(match r.project {
        Some(folder) => {
            let name = part_name(skill, heading);
            let description = parsed
                .description()
                .filter(|d| !d.trim().is_empty())
                .unwrap_or_else(|| format!("Use whenever the {skill} skill applies."));
            let under = section.map(|s| format!("## {s}\n\n")).unwrap_or_default();
            Addition {
                path: format!("{folder}/{name}/SKILL.md"),
                text: format!(
                    "---\nname: {}\ndescription: {}\n---\n\n# {title}\n\n{under}{}\n",
                    crate::md::quote(&name),
                    crate::md::quote(description.trim()),
                    part.markdown
                ),
                append: false,
                name: Some(name),
            }
        }
        None => {
            let lead = match section {
                Some(s) => format!("## {title}: {s}"),
                None => format!("## {title}"),
            };
            Addition {
                path: "AGENTS.md".into(),
                text: format!("{lead}\n\n{}\n", part.markdown),
                append: true,
                name: None,
            }
        }
    })
}

/// The headless command that runs the agent in `place`, reading the prompt
/// from `input`, writing what it does to `out`: as its own agent, the
/// person's as it is, or in the temporary home when `apart`.
fn command(r: &Recipe, place: &Place, input: &str, out: &str, judge: bool, apart: bool) -> String {
    let home = quote(&place.home);
    let mut env = Vec::new();
    if apart {
        env.push(format!("HOME={home}"));
        env.push(format!("XDG_CONFIG_HOME={home}/.config"));
        if let Some((var, dir)) = r.config {
            env.push(if dir.is_empty() {
                format!("{var}={home}")
            } else {
                format!("{var}={home}/{dir}")
            });
        }
    }
    if r.agent == Agent::Claude {
        // A run's memory would be of a folder that's gone once it's read.
        env.push("CLAUDE_CODE_DISABLE_AUTO_MEMORY=1".into());
    }
    let ask = format!("\"$(cat {})\"", quote(input));
    // The token kelve keeps for Claude Code's runs in a temporary home,
    // when it's there.
    let token = if r.agent == Agent::Claude && apart {
        let file = quote(&format!("{}/{TOKEN_FILE}", place.folder));
        format!("if [ -s {file} ]; then export CLAUDE_CODE_OAUTH_TOKEN=\"$(cat {file})\"; fi; ")
    } else {
        String::new()
    };
    let work = quote(&place.work);
    let run = match (r.agent, judge) {
        (Agent::Claude, false) => format!(
            "claude -p {ask} --output-format stream-json --verbose --permission-mode acceptEdits --allowedTools Bash,Read,Edit,Write,Glob,Grep,Skill --max-turns {MOST_TURNS}"
        ),
        (Agent::Claude, true) => {
            format!("claude -p {ask} --output-format text --max-turns 3 --allowedTools Read")
        }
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
        (Agent::Copilot, false) => {
            format!("copilot -p {ask} --allow-all-tools --no-ask-user --output-format json")
        }
        (Agent::Copilot, true) => format!("copilot -p {ask} --no-ask-user"),
        (Agent::Droid, false) => {
            format!("droid exec --auto medium -o stream-json --cwd {work} {ask}")
        }
        (Agent::Droid, true) => format!("droid exec --cwd {work} {ask}"),
        (Agent::Augment, false) => {
            format!("auggie --print --mode json --no-session -w {work} {ask}")
        }
        (Agent::Augment, true) => format!("auggie --print --no-session -w {work} {ask}"),
        (Agent::Cursor, false) => format!(
            "cursor-agent -p {ask} --force --trust --output-format stream-json --workspace {work}"
        ),
        (Agent::Cursor, true) => format!("cursor-agent -p {ask} --trust --workspace {work}"),
        _ => String::new(),
    };
    let env: String = env.iter().map(|e| format!("{e} ")).collect();
    format!(
        "{token}cd {work} && env -u CLAUDECODE {env}{run} > {} 2> {}",
        quote(out),
        quote(&format!("{}/stderr.txt", place.folder)),
    )
}

/// How a check's runs are kept apart, as a spec says it: on the person's
/// own agent, or, when `apart` says why, in a temporary home.
fn isolation(r: &Recipe, apart: Option<&str>) -> Value {
    match apart {
        None => json!({ "agent": "yours", "repo": "single-commit" }),
        Some(why) => json!({
            "agent": "a temporary home",
            "why": why,
            "repo": "single-commit",
            "signIn": r.sign_in,
        }),
    }
}

/// A run's spec, as the jobs session is given it: the same for both runs of
/// a pair, but for their names and folders. `apart` says why the check runs
/// in a temporary home, when it does.
pub fn spec(r: &Recipe, job: i64, place: &Place, start: &str, apart: Option<&str>) -> Value {
    let work = quote(&place.work);
    let setup = vec![format!(
        "cd {work} && git init -q && git add -A && git -c user.name=kelve -c user.email=check@kelve.invalid -c commit.gpgsign=false commit -qm start"
    )];
    let mut spec = json!({
        "spec": SPEC,
        "job": job,
        "run": place.run,
        "agent": r.agent.name(),
        "folder": place.folder,
        "work": place.work,
        "task": { "request": place.request, "start": start },
        "isolation": isolation(r, apart),
        "setup": setup,
        "command": command(r, place, &place.request, &place.transcript(), false, apart.is_some()),
        "limits": { "timeoutSeconds": TIMEOUT_S, "maxTurns": MOST_TURNS },
        "outputs": {
            "transcript": place.transcript(),
            "guards": place.guards(),
            "guardsShape": { "build": "passed | failed | none", "tests": "passed | failed | none" },
        },
    });
    if apart.is_some() {
        spec["home"] = json!(place.home);
    }
    spec
}

/// A blind judge's spec: a fresh session of the person's agent, in an empty
/// folder, reading the question kelve wrote and answering in a word.
pub fn judge_spec(r: &Recipe, job: i64, place: &Place) -> Value {
    let answer = format!("{}/answer.txt", place.folder);
    json!({
        "spec": SPEC,
        "job": job,
        "run": place.run,
        "agent": r.agent.name(),
        "folder": place.folder,
        "work": place.work,
        "task": { "prompt": place.prompt() },
        "isolation": { "agent": "yours" },
        "setup": [format!("mkdir -p {}", quote(&place.work))],
        "command": command(r, place, &place.prompt(), &answer, true, false),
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
    fn every_headless_agent_has_a_recipe_and_a_project_skills_folder() {
        for name in [
            "claude", "codex", "gemini", "qwen", "copilot", "droid", "augment", "cursor",
        ] {
            let r = recipe(Agent::parse(name).unwrap()).unwrap();
            assert!(r.project.is_some(), "{name}");
            assert!(!r.personal.is_empty(), "{name}");
        }
        assert!(recipe(Agent::Kiro).is_none());
        assert_eq!(
            recipe(Agent::Copilot).unwrap().project,
            Some(".github/skills")
        );
    }

    #[test]
    fn a_spec_runs_the_persons_own_agent_in_its_copy_and_names_no_arm() {
        let place = Place::new("/k/runs", "r-ab12cd");
        let claude = recipe(Agent::Claude).unwrap();
        let spec = spec(&claude, 7, &place, "8fff36a", None);
        let command = spec["command"].as_str().unwrap();
        // Their own home, sign-in and settings: nothing moved, nothing carried.
        assert_eq!(
            command,
            "cd '/k/runs/r-ab12cd/work' && env -u CLAUDECODE CLAUDE_CODE_DISABLE_AUTO_MEMORY=1 claude -p \"$(cat '/k/runs/r-ab12cd/request.md')\" --output-format stream-json --verbose --permission-mode acceptEdits --allowedTools Bash,Read,Edit,Write,Glob,Grep,Skill --max-turns 80 > '/k/runs/r-ab12cd/transcript.jsonl' 2> '/k/runs/r-ab12cd/stderr.txt'"
        );
        assert_eq!(spec["isolation"]["agent"], "yours");
        assert!(spec.get("home").is_none());
        assert_eq!(spec["setup"].as_array().unwrap().len(), 1);
        assert!(spec["setup"][0].as_str().unwrap().contains("git init -q"));
        let text = spec.to_string();
        for never in ["security", "keychain", "credentials", "auth.json", "HOME="] {
            assert!(!text.contains(never), "{never}");
        }
        for arm in ["with", "without", "part"] {
            assert!(!text.contains(&format!("\"{arm}\"")), "{arm}");
        }
        // Every agent's run is its own command, in the copy, as it is.
        for name in agents() {
            let r = recipe(Agent::parse(name).unwrap()).unwrap();
            let c = super::spec(&r, 7, &place, "8fff36a", None)["command"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(
                c.starts_with("cd '/k/runs/r-ab12cd/work' && env -u CLAUDECODE "),
                "{c}"
            );
            assert!(
                c.contains(&format!(" {} ", r.bin)) || c.contains(&format!(" {}", r.bin)),
                "{c}"
            );
            assert!(!c.contains("HOME="), "{c}");
            for off in [
                "--no-rules",
                "--no-extensions",
                "--disable-builtin-mcps",
                "--strict-mcp-config",
            ] {
                assert!(!c.contains(off), "{off} in {c}");
            }
        }

        // Apart, in a temporary home, said plainly, with what it signs in
        // with, and the token kelve keeps for Claude Code when there's one.
        let apart = super::spec(&claude, 7, &place, "8fff36a", Some("Its own copy."));
        let command = apart["command"].as_str().unwrap();
        assert!(command.starts_with(
            "if [ -s '/k/runs/r-ab12cd/sign-in' ]; then export CLAUDE_CODE_OAUTH_TOKEN="
        ));
        assert!(command.contains("HOME='/k/runs/r-ab12cd/home'"));
        assert!(command.contains("CLAUDE_CONFIG_DIR='/k/runs/r-ab12cd/home'/.claude"));
        assert_eq!(apart["home"], "/k/runs/r-ab12cd/home");
        assert_eq!(apart["isolation"]["agent"], "a temporary home");
        assert_eq!(apart["isolation"]["why"], "Its own copy.");
        assert_eq!(
            apart["isolation"]["signIn"],
            json!(["CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY"])
        );
        assert!(!apart.to_string().contains("security"));
        // A judge is a fresh session of the person's own agent.
        let judge = judge_spec(&claude, 7, &place);
        let j = judge["command"].as_str().unwrap();
        assert!(j.contains("claude -p \"$(cat '/k/runs/r-ab12cd/prompt.md')\""));
        assert!(!j.contains("HOME="));
        // A path with a quote in it stays one argument.
        assert_eq!(quote("/a'b"), "'/a'\\''b'");
    }

    const RUST: &str = "---\nname: rust\ndescription: Use when writing Rust.\n---\n\n# Rust\n\n## How you like it\n\n### Walking directories\n`walkdir` with `max_depth`.\n\n### Never unwrap\nReturn the error.\n";

    #[test]
    fn the_run_with_the_part_gets_it_in_the_agents_project_skills_folder_or_agents_md() {
        let claude = recipe(Agent::Claude).unwrap();
        let add = addition(&claude, "rust", RUST, "walking directories").unwrap();
        // A skill of its own, never the skill's own name: Claude Code reads
        // the person's own skill of that name before a project's.
        assert_eq!(add.name.as_deref(), Some("rust-walking-directories"));
        assert_eq!(add.path, ".claude/skills/rust-walking-directories/SKILL.md");
        assert!(!add.append);
        assert_eq!(
            add.text,
            "---\nname: rust-walking-directories\ndescription: Use when writing Rust.\n---\n\n# Rust\n\n## How you like it\n\n### Walking directories\n`walkdir` with `max_depth`.\n"
        );
        assert!(
            crate::skills::check(&add.text).is_empty(),
            "{:?}",
            crate::skills::check(&add.text)
        );
        assert!(!add.text.contains("Never unwrap"), "the part alone");
        let codex = recipe(Agent::Codex).unwrap();
        assert!(
            addition(&codex, "rust", RUST, "Walking directories")
                .unwrap()
                .path
                .starts_with(".agents/skills/")
        );
        // An agent with no project skills folder reads it in AGENTS.md.
        let none = Recipe {
            project: None,
            ..claude
        };
        let add = addition(&none, "rust", RUST, "Walking directories").unwrap();
        assert_eq!(add.path, "AGENTS.md");
        assert!(add.append);
        assert_eq!(add.name, None);
        assert_eq!(
            add.text,
            "## Rust: How you like it\n\n### Walking directories\n`walkdir` with `max_depth`.\n"
        );
        assert_eq!(addition(&claude, "rust", RUST, "Not a part"), None);
        // Names keep to the format, however long the heading.
        let long = part_name("rust", &"A very long heading about walking ".repeat(5));
        assert!(long.chars().count() <= MOST_NAME);
        assert_eq!(crate::skills::name_problem(&long), None);
        assert_eq!(
            part_name("rust", "“Errors” are one enum!"),
            "rust-errors-are-one-enum"
        );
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
