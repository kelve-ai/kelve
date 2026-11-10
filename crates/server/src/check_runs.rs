//! A check's runs on disk, in kelve's own folder for them (`<data>/runs`):
//! each prepared for the person's agent to start headless, and read back
//! once it's done (research/checks-design-round-two.md, "Paired runs,
//! isolated"). kelve writes files and reads them; it starts nothing.
//!
//! A run's folder holds the copy the agent works in (`work`: the commit the
//! task started from, alone, with the part taken out of any skill file in
//! it, and, in the run with the part, the part added where the agent reads
//! a project's skills), the request, and what kelve wrote, to read the
//! change against. Both runs are the person's own agent as it is; only when
//! a check can't run that way is there a temporary home (`home`), the same
//! in both runs. Nothing in a run's path says whether it has the part.

use std::path::{Path, PathBuf};

use kelve_core::skills::Skill;
use kelve_core::skills::compare::Line;
use kelve_core::skills::runs::{self, Addition, Place, Recipe, Transcript};
use kelve_engine::copy::{self, Copied, Edit};
use serde_json::Value;

use crate::state::Shared;

/// What kelve wrote in a run's folder, to read its change against.
const WRITTEN: &str = "written.json";

/// Where a check's runs are kept: kelve's own folder in the system's
/// temporary folder, one for each kelve. Not under the person's home or a
/// project: an agent reads instruction files (`CLAUDE.md`, `AGENTS.md`)
/// from every folder above where it works, and none may reach a run.
pub fn dir(app: &Shared) -> PathBuf {
    dir_for(&app.config.data)
}

/// Where the runs of the kelve keeping its data in `data` are.
pub fn dir_for(data: &Path) -> PathBuf {
    use sha2::Digest;
    let hash = sha2::Sha256::digest(data.to_string_lossy().as_bytes());
    let short: String = hash.iter().take(5).map(|b| format!("{b:02x}")).collect();
    std::env::temp_dir().join(format!("kelve-runs-{short}"))
}

/// How long ago a check's run last wrote its transcript, of the runs of the
/// kelve keeping its data in `data`: a run the jobs session started, going.
/// None with none.
pub fn heard_lately(data: &Path) -> Option<std::time::Duration> {
    let now = std::time::SystemTime::now();
    std::fs::read_dir(dir_for(data))
        .ok()?
        .flatten()
        .filter_map(|e| std::fs::metadata(e.path().join("transcript.jsonl")).ok())
        .filter_map(|m| m.modified().ok())
        .filter_map(|at| now.duration_since(at).ok())
        .min()
}

/// Whether a path is in a check's run: what a run does there is never the
/// person's work.
pub fn inside(app: &Shared, path: &Path) -> bool {
    let runs = dir(app);
    let runs = std::fs::canonicalize(&runs).unwrap_or(runs);
    path.starts_with(&runs)
        || std::fs::canonicalize(path).is_ok_and(|p| p.starts_with(&runs))
        || path
            .ancestors()
            .find_map(|a| std::fs::canonicalize(a).ok())
            .is_some_and(|p| p.starts_with(&runs))
}

/// A run's name: `r-` and twelve random letters, saying nothing of the run.
pub fn name() -> String {
    let mut bytes = [0u8; 6];
    if getrandom::fill(&mut bytes).is_err() {
        // Never the same twice, even so.
        bytes.copy_from_slice(&uuid::Uuid::now_v7().as_bytes()[10..16]);
    }
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("r-{hex}")
}

/// A place for a run, in kelve's folder for them.
pub fn place(app: &Shared, run: &str) -> Place {
    Place::new(&dir(app).to_string_lossy(), run)
}

/// What a run is given beside its copy of the project.
#[derive(Debug, Clone)]
pub struct Given {
    /// The checked part's heading: no skill file in the copy carries it.
    pub heading: String,
    /// What the run with the part gets in its copy, and the run without it
    /// doesn't.
    pub addition: Addition,
    /// Only in a temporary home: the person's skills as they're sent, each
    /// by its name, installed where the agent reads them, the same in both
    /// runs. None on the person's own agent, as it is.
    pub home: Option<Vec<(String, String)>>,
}

/// A skill file in a project, wherever an agent might find it.
fn is_skill_file(path: &str) -> bool {
    path == "SKILL.md" || path.ends_with("/SKILL.md")
}

/// Where the person's agent reads their own skills, as its recipe says, in
/// their home: Claude Code's from its own folder, which may be elsewhere.
pub fn personal(recipe: &Recipe, home: &Path, claude: &Path) -> Vec<PathBuf> {
    recipe
        .personal
        .iter()
        .map(|rel| match rel.strip_prefix(".claude/") {
            Some(rest) if recipe.agent == kelve_core::hook::Agent::Claude => claude.join(rest),
            _ => home.join(rel),
        })
        .collect()
}

/// A skill in one of these folders, by its file, that has the part with
/// this heading, as an agent reading them would read it: a copy of the part
/// kelve can't hold back, when kelve's own links have none.
pub fn own_copy(folders: &[PathBuf], heading: &str) -> Option<PathBuf> {
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let file = entry.path().join("SKILL.md");
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            if Skill::parse(&text).part(heading).is_some() {
                return Some(file);
            }
        }
    }
    None
}

/// Prepares a run: the copy of `start` from the repository at `root`, with
/// the part added when `with`; a temporary home with the person's skills
/// installed where the recipe says, only when `given` has one; and the
/// request. Made from nothing each time it's `fresh`, so a run taken again
/// after its job lapsed never starts in a copy an earlier run changed;
/// else, as for collecting it, only when it isn't prepared.
#[allow(clippy::too_many_arguments)]
pub fn prepare(
    place: &Place,
    recipe: &Recipe,
    root: &Path,
    start: &str,
    request: &str,
    given: &Given,
    with: bool,
    fresh: bool,
    token: Option<&str>,
) -> Result<(), String> {
    let folder = Path::new(&place.folder);
    if !fresh && folder.join(WRITTEN).is_file() {
        return Ok(());
    }
    // A run prepared or half prepared before is made again from nothing.
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    // The copy: every skill file in the project loses the part, in both
    // runs, so it reaches a run only as it's added to the run with it.
    let heading = given.heading.clone();
    let mut copied = copy::export(root, start, Path::new(&place.work), &move |path, bytes| {
        if !is_skill_file(path) {
            return Edit::Keep;
        }
        let text = String::from_utf8_lossy(bytes);
        let mut skill = Skill::parse(&text);
        match skill.remove_part(&heading) {
            Ok(()) => Edit::Write(skill.write().into_bytes()),
            Err(_) => Edit::Keep,
        }
    })
    .map_err(|e| e.to_string())?;
    if with {
        let a = &given.addition;
        copy::add(
            Path::new(&place.work),
            &mut copied,
            &a.path,
            &a.text,
            a.append,
        )
        .map_err(|e| e.to_string())?;
    }
    // Apart from the person's agent: a temporary home, the same in both
    // runs, with their skills as they're sent, and nothing carried into it
    // but what kelve keeps for check runs.
    if let Some(skills) = &given.home {
        let home = Path::new(&place.home);
        let installed = home.join(recipe.personal.first().copied().unwrap_or("skills"));
        for (name, text) in skills {
            let at = installed.join(name);
            std::fs::create_dir_all(&at).map_err(|e| e.to_string())?;
            std::fs::write(at.join("SKILL.md"), text).map_err(|e| e.to_string())?;
        }
        std::fs::create_dir_all(home).map_err(|e| e.to_string())?;
        if recipe.agent == kelve_core::hook::Agent::Claude {
            // Its first run marked done, so it starts on the request.
            let config = home.join(".claude");
            std::fs::create_dir_all(&config).map_err(|e| e.to_string())?;
            std::fs::write(
                config.join(".claude.json"),
                "{\"hasCompletedOnboarding\":true}",
            )
            .map_err(|e| e.to_string())?;
        }
        // The token kept for check runs, for the run's command alone.
        if let Some(token) = token {
            write_private(&folder.join(runs::TOKEN_FILE), token).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(&place.request, request).map_err(|e| e.to_string())?;
    // Last: a run with this file is ready.
    let written = serde_json::to_string(&copied).map_err(|e| e.to_string())?;
    std::fs::write(folder.join(WRITTEN), written).map_err(|e| e.to_string())?;
    Ok(())
}

/// Whether a run was prepared apart from the person's agent, in a
/// temporary home.
pub fn apart(place: &Place) -> bool {
    Path::new(&place.home).is_dir()
}

/// Writes a file only the person can read.
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    use std::io::Write;
    options.open(path)?.write_all(text.as_bytes())
}

/// Whether a run ended because its agent couldn't sign in, as its
/// transcript or what it wrote on stderr says.
pub fn signed_out(place: &Place) -> bool {
    let read = |p: String| {
        std::fs::metadata(&p)
            .ok()
            .filter(|m| m.len() <= MOST_TRANSCRIPT)
            .and_then(|_| std::fs::read_to_string(p).ok())
            .unwrap_or_default()
    };
    let transcript = read(place.transcript());
    runs::read_transcript(&transcript, "").signed_out
        || (transcript.trim().is_empty() || transcript.lines().count() <= 3)
            && runs::signed_out(&read(format!("{}/stderr.txt", place.folder)))
}

/// Prepares a blind judge's run: an empty folder to work in, and the
/// question.
pub fn prepare_judge(place: &Place, prompt: &str) -> Result<(), String> {
    std::fs::create_dir_all(&place.work).map_err(|e| e.to_string())?;
    std::fs::write(place.prompt(), prompt).map_err(|e| e.to_string())
}

/// What kelve read of a run once it was done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Read {
    /// Its change, file by file.
    pub changed: Vec<copy::Changed>,
    pub transcript: Transcript,
    /// What the agent wrote of the build and the tests, if it did.
    pub guards: Option<Value>,
}

impl Read {
    pub fn lines(&self) -> Vec<Line> {
        self.changed
            .iter()
            .flat_map(|(path, lines)| lines.iter().map(move |(a, t)| Line::new(path, *a, t)))
            .collect()
    }
}

/// The most of a transcript kelve reads, in bytes.
const MOST_TRANSCRIPT: u64 = 50_000_000;

/// Reads a run back: what it changed in its copy against what was written
/// there, from the repository at `root`, and its transcript, for `skill`.
/// None when it was never prepared.
pub fn read(place: &Place, root: &Path, skill: &str) -> Option<Read> {
    let folder = Path::new(&place.folder);
    let copied: Copied =
        serde_json::from_str(&std::fs::read_to_string(folder.join(WRITTEN)).ok()?).ok()?;
    let changed = copy::changed_from(root, Path::new(&place.work), &copied).unwrap_or_default();
    let transcript = std::fs::metadata(place.transcript())
        .ok()
        .filter(|m| m.len() <= MOST_TRANSCRIPT)
        .and_then(|_| std::fs::read_to_string(place.transcript()).ok())
        .map(|t| runs::read_transcript(&t, skill))
        .unwrap_or_default();
    let guards = std::fs::read_to_string(place.guards())
        .ok()
        .and_then(|g| serde_json::from_str(&g).ok());
    Some(Read {
        changed,
        transcript,
        guards,
    })
}

/// Takes a run's folder away, once it's read.
pub fn remove(place: &Place) {
    let folder = Path::new(&place.folder);
    if let Err(e) = std::fs::remove_dir_all(folder)
        && folder.exists()
    {
        tracing::warn!(error = %e, run = %place.run, "couldn't take a check's run away");
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use kelve_core::hook::Agent;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    const RUST: &str = "---\nname: rust\ndescription: Use when writing Rust.\n---\n\n# Rust\n\n## How you like it\n\n### Walking directories\n`walkdir` with `max_depth`.\n\n### Never unwrap\nReturn the error.\n";

    fn walk(dir: &Path) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else if let Ok(t) = std::fs::read_to_string(&p) {
                out.push((p.display().to_string(), t));
            }
        }
        out
    }

    #[test]
    fn a_run_writing_its_transcript_is_the_jobs_session_heard() {
        let data =
            std::env::temp_dir().join(format!("kelve-data-{}", uuid::Uuid::now_v7().simple()));
        assert_eq!(heard_lately(&data), None, "no runs, nothing heard");
        let run = dir_for(&data).join(name());
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(run.join("transcript.jsonl"), "{}\n").unwrap();
        assert!(heard_lately(&data).is_some_and(|ago| ago < std::time::Duration::from_secs(60)));
        std::fs::remove_dir_all(dir_for(&data)).ok();
    }

    #[test]
    fn a_pairs_runs_differ_only_by_the_part_in_the_copy_and_see_no_later_work() {
        let repo =
            std::env::temp_dir().join(format!("kelve-runs-repo-{}", uuid::Uuid::now_v7().simple()));
        std::fs::create_dir_all(repo.join(".kelve/skills/rust")).unwrap();
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join("src/lib.rs"), "pub fn a() {}\n").unwrap();
        // The project's own copy of the skill, part and all.
        std::fs::write(repo.join(".kelve/skills/rust/SKILL.md"), RUST).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "start"]);
        let start = git(&repo, &["rev-parse", "HEAD"]);
        std::fs::write(repo.join("src/lib.rs"), "use walkdir::WalkDir;\n").unwrap();
        git(&repo, &["commit", "-q", "-am", "the answer"]);

        let runs =
            std::env::temp_dir().join(format!("kelve-runs-{}", uuid::Uuid::now_v7().simple()));
        let recipe = runs::recipe(Agent::Claude).unwrap();
        let given = Given {
            heading: "Walking directories".into(),
            addition: runs::addition(&recipe, "rust", RUST, "Walking directories").unwrap(),
            home: None,
        };
        let with = Place::new(&runs.to_string_lossy(), &name());
        let without = Place::new(&runs.to_string_lossy(), &name());
        let made = |p: &Place, w: bool, fresh: bool, g: &Given, token: Option<&str>| {
            prepare(
                p,
                &recipe,
                &repo,
                &start,
                "List the folders.",
                g,
                w,
                fresh,
                token,
            )
            .unwrap()
        };
        made(&with, true, true, &given, None);
        // A token is never written for a run on the person's own agent.
        made(&without, false, true, &given, Some("sk-ant-oat01-a-token"));
        assert!(!Path::new(&without.folder).join(runs::TOKEN_FILE).exists());

        let files = |p: &Place| -> Vec<(String, String)> {
            let mut f: Vec<(String, String)> = walk(Path::new(&p.folder))
                .into_iter()
                .map(|(path, t)| (path.replace(&p.folder, ""), t))
                .filter(|(path, _)| path != "/written.json")
                .collect();
            f.sort();
            f
        };
        let (a, b) = (files(&with), files(&without));
        // The same files, the same text, but the part, in the agent's project
        // skills folder of the run with it. No home in either: both are the
        // person's own agent.
        let only: Vec<&String> = a
            .iter()
            .filter(|f| !b.contains(f))
            .map(|(p, _)| p)
            .collect();
        assert_eq!(
            only,
            ["/work/.claude/skills/rust-walking-directories/SKILL.md"]
        );
        assert!(b.iter().all(|f| a.contains(f)));
        assert!(!apart(&with) && !apart(&without));
        let added = std::fs::read_to_string(format!(
            "{}/.claude/skills/rust-walking-directories/SKILL.md",
            with.work
        ))
        .unwrap();
        assert!(added.contains("### Walking directories"));
        assert!(!added.contains("Never unwrap"));
        // The project's .kelve copy of the skill doesn't carry the part, in either run.
        for p in [&with, &without] {
            let project =
                std::fs::read_to_string(format!("{}/.kelve/skills/rust/SKILL.md", p.work)).unwrap();
            assert!(!project.contains("Walking directories"), "{project}");
            assert!(project.contains("### Never unwrap"));
            // No history, no later work.
            assert!(!Path::new(&p.work).join(".git").exists());
            assert_eq!(
                std::fs::read_to_string(format!("{}/src/lib.rs", p.work)).unwrap(),
                "pub fn a() {}\n"
            );
            assert_eq!(
                std::fs::read_to_string(&p.request).unwrap(),
                "List the folders."
            );
        }
        // Nothing in either run's paths names it but the part's own file.
        for (path, _) in a.iter().chain(&b) {
            assert!(
                !path.contains("with") || path.contains("rust-walking-directories"),
                "{path}"
            );
        }

        // The run with the part walks with walkdir; kelve reads it back, and
        // the part it was given isn't its change.
        std::fs::write(
            format!("{}/src/lib.rs", with.work),
            "pub fn a() {}\npub fn b() { WalkDir::new(\".\").max_depth(2); }\n",
        )
        .unwrap();
        std::fs::write(with.transcript(), "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Skill\",\"input\":{\"skill\":\"rust-walking-directories\"}}]}}\n{\"type\":\"result\",\"usage\":{\"input_tokens\":10,\"output_tokens\":5}}\n").unwrap();
        std::fs::write(with.guards(), "{\"build\":\"passed\",\"tests\":\"passed\"}").unwrap();
        let got = read(&with, &repo, "rust-walking-directories").unwrap();
        assert_eq!(
            got.lines(),
            vec![Line::new(
                "src/lib.rs",
                true,
                "pub fn b() { WalkDir::new(\".\").max_depth(2); }"
            )]
        );
        assert_eq!(got.transcript.loaded, Some(true));
        assert_eq!(got.transcript.tokens, Some(15));
        assert!(!runs::broke(got.guards.as_ref().unwrap()));
        // Collecting it leaves the run as it is.
        made(&with, true, false, &given, None);
        assert_eq!(read(&with, &repo, "rust").unwrap().lines().len(), 1);
        // A run's not signed out while it says nothing of signing in.
        assert!(!signed_out(&with));
        // Prepared afresh, as when its job is taken again, it starts from
        // the commit, whatever an earlier run changed.
        made(&with, true, true, &given, None);
        assert!(read(&with, &repo, "rust").unwrap().lines().is_empty());
        std::fs::write(
            with.transcript(),
            "{\"type\":\"system\"}\n{\"type\":\"result\",\"is_error\":true,\"result\":\"Not logged in · Please run /login\"}\n",
        )
        .unwrap();
        assert!(signed_out(&with));

        // Apart, as a fallback: a temporary home, the same in both runs, with
        // the person's skills as sent, and the token kept for check runs in
        // the run's folder alone, readable only by the person.
        let apart_given = Given {
            home: Some(vec![("rust".into(), "# Rust, as sent\n".into())]),
            ..given.clone()
        };
        made(
            &with,
            true,
            true,
            &apart_given,
            Some("sk-ant-oat01-a-token"),
        );
        made(
            &without,
            false,
            true,
            &apart_given,
            Some("sk-ant-oat01-a-token"),
        );
        for p in [&with, &without] {
            assert!(apart(p));
            assert_eq!(
                std::fs::read_to_string(format!("{}/.claude/skills/rust/SKILL.md", p.home))
                    .unwrap(),
                "# Rust, as sent\n"
            );
            let token = Path::new(&p.folder).join(runs::TOKEN_FILE);
            assert_eq!(
                std::fs::read_to_string(&token).unwrap(),
                "sk-ant-oat01-a-token"
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(
                    std::fs::metadata(&token).unwrap().permissions().mode() & 0o777,
                    0o600
                );
            }
        }
        let (a, b) = (files(&with), files(&without));
        let only: Vec<&String> = a
            .iter()
            .filter(|f| !b.contains(f))
            .map(|(p, _)| p)
            .collect();
        assert_eq!(
            only,
            ["/work/.claude/skills/rust-walking-directories/SKILL.md"]
        );
        remove(&with);
        assert!(!Path::new(&with.folder).exists());
        assert!(read(&with, &repo, "rust").is_none());
        std::fs::remove_dir_all(&runs).ok();
        std::fs::remove_dir_all(&repo).ok();
    }

    #[test]
    fn a_copy_of_the_part_in_the_agents_own_skills_is_found_and_kelves_held_copy_isnt() {
        let base =
            std::env::temp_dir().join(format!("kelve-own-{}", uuid::Uuid::now_v7().simple()));
        let (home, claude) = (base.join("home"), base.join("claude"));
        let recipe = runs::recipe(Agent::Claude).unwrap();
        let folders = personal(&recipe, &home, &claude);
        assert_eq!(folders, [claude.join("skills")]);
        let codex = personal(&runs::recipe(Agent::Copilot).unwrap(), &home, &claude);
        assert!(codex.contains(&home.join(".claude/skills")), "{codex:?}");
        assert_eq!(own_copy(&folders, "Walking directories"), None);
        // kelve's copy as sent, without the part: nothing found.
        std::fs::create_dir_all(claude.join("skills/rust")).unwrap();
        std::fs::write(
            claude.join("skills/rust/SKILL.md"),
            kelve_core::skills::compare::without_part(RUST, "Walking directories").unwrap(),
        )
        .unwrap();
        assert_eq!(own_copy(&folders, "Walking directories"), None);
        // The agent's own skill with the part in it: found.
        std::fs::create_dir_all(claude.join("skills/mine")).unwrap();
        std::fs::write(claude.join("skills/mine/SKILL.md"), RUST).unwrap();
        assert_eq!(
            own_copy(&folders, "walking directories"),
            Some(claude.join("skills/mine/SKILL.md"))
        );
        std::fs::remove_dir_all(&base).ok();
    }
}
