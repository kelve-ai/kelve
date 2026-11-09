//! A check's runs on disk, in kelve's own folder for them (`<data>/runs`):
//! each prepared for the person's agent to start headless, and read back
//! once it's done (research/checks-design-round-two.md, "Paired runs,
//! isolated"). kelve writes files and reads them; it starts nothing.
//!
//! A run's folder holds the copy the agent works in (`work`: the commit the
//! task started from, alone, with the part taken out of any skill file in
//! it), its temporary home (`home`: the person's skills, installed where the
//! agent reads them, the same in both runs of a pair but for the part), the
//! request, and what kelve wrote, to read the change against. Nothing in a
//! run's path or files says whether it has the part, but its home's skill.

use std::path::{Path, PathBuf};

use kelve_core::skills::Skill;
use kelve_core::skills::compare::Line;
use kelve_core::skills::runs::{self, Place, Recipe, Transcript};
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
    use sha2::Digest;
    let hash = sha2::Sha256::digest(app.config.data.to_string_lossy().as_bytes());
    let short: String = hash.iter().take(5).map(|b| format!("{b:02x}")).collect();
    std::env::temp_dir().join(format!("kelve-runs-{short}"))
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

/// The person's skills as a run is given them: each by its name, with its
/// text; the one checked with the part or without it.
#[derive(Debug, Clone)]
pub struct Skills {
    pub all: Vec<(String, String)>,
    /// The checked skill's name, and the part's heading.
    pub checked: String,
    pub heading: String,
}

/// A skill file in a project, wherever an agent might find it.
fn is_skill_file(path: &str) -> bool {
    path == "SKILL.md" || path.ends_with("/SKILL.md")
}

/// Prepares a run, unless it's prepared already: the copy of `start` from
/// the repository at `root`, the home with the skills installed where the
/// recipe says, with the part when `with`, and the request.
#[allow(clippy::too_many_arguments)]
pub fn prepare(
    place: &Place,
    recipe: &Recipe,
    root: &Path,
    start: &str,
    request: &str,
    skills: &Skills,
    with: bool,
) -> Result<(), String> {
    let folder = Path::new(&place.folder);
    if folder.join(WRITTEN).is_file() {
        return Ok(());
    }
    // A run half prepared before is made again from nothing.
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    // The copy: every skill file in the project loses the part, in both
    // runs, so it reaches a run only through its home.
    let heading = skills.heading.clone();
    let copied = copy::export(root, start, Path::new(&place.work), &move |path, bytes| {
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
    let home = Path::new(&place.home);
    let installed = home.join(recipe.skills);
    for (name, text) in &skills.all {
        let text = if *name == skills.checked && !with {
            kelve_core::skills::compare::without_part(text, &skills.heading)
                .unwrap_or_else(|| text.clone())
        } else {
            text.clone()
        };
        let at = installed.join(name);
        std::fs::create_dir_all(&at).map_err(|e| e.to_string())?;
        std::fs::write(at.join("SKILL.md"), text).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(home).map_err(|e| e.to_string())?;
    std::fs::write(&place.request, request).map_err(|e| e.to_string())?;
    // Last: a run with this file is ready.
    let written = serde_json::to_string(&copied).map_err(|e| e.to_string())?;
    std::fs::write(folder.join(WRITTEN), written).map_err(|e| e.to_string())?;
    Ok(())
}

/// Prepares a blind judge's run: an empty home, an empty folder to work
/// in, and the question.
pub fn prepare_judge(place: &Place, prompt: &str) -> Result<(), String> {
    std::fs::create_dir_all(&place.home).map_err(|e| e.to_string())?;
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
    fn a_pairs_runs_differ_only_by_the_part_and_see_no_later_work() {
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
        let skills = Skills {
            all: vec![
                ("rust".into(), RUST.into()),
                ("everywhere".into(), "# Everywhere\n".into()),
            ],
            checked: "rust".into(),
            heading: "Walking directories".into(),
        };
        let recipe = runs::recipe(Agent::Claude).unwrap();
        let with = Place::new(&runs.to_string_lossy(), &name());
        let without = Place::new(&runs.to_string_lossy(), &name());
        prepare(
            &with,
            &recipe,
            &repo,
            &start,
            "List the folders.",
            &skills,
            true,
        )
        .unwrap();
        prepare(
            &without,
            &recipe,
            &repo,
            &start,
            "List the folders.",
            &skills,
            false,
        )
        .unwrap();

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
        // The same files, the same text, but the installed skill.
        assert_eq!(a.len(), b.len());
        let differ: Vec<&String> = a
            .iter()
            .zip(&b)
            .filter(|(x, y)| x != y)
            .map(|(x, _)| &x.0)
            .collect();
        assert_eq!(differ, ["/home/.claude/skills/rust/SKILL.md"]);
        let installed = |p: &Place| {
            std::fs::read_to_string(format!("{}/.claude/skills/rust/SKILL.md", p.home)).unwrap()
        };
        assert!(installed(&with).contains("### Walking directories"));
        assert!(!installed(&without).contains("Walking directories"));
        assert!(installed(&without).contains("### Never unwrap"));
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
        // Nothing in either run's paths names it.
        for (path, _) in a.iter().chain(&b) {
            assert!(!path.contains("with") && !path.contains("part"), "{path}");
        }

        // The run with the part walks with walkdir; kelve reads it back.
        std::fs::write(
            format!("{}/src/lib.rs", with.work),
            "pub fn a() {}\npub fn b() { WalkDir::new(\".\").max_depth(2); }\n",
        )
        .unwrap();
        std::fs::write(with.transcript(), "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Skill\",\"input\":{\"skill\":\"rust\"}}]}}\n{\"type\":\"result\",\"usage\":{\"input_tokens\":10,\"output_tokens\":5}}\n").unwrap();
        std::fs::write(with.guards(), "{\"build\":\"passed\",\"tests\":\"passed\"}").unwrap();
        let got = read(&with, &repo, "rust").unwrap();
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
        // Preparing again leaves the run as it is.
        prepare(
            &with,
            &recipe,
            &repo,
            &start,
            "List the folders.",
            &skills,
            true,
        )
        .unwrap();
        assert_eq!(read(&with, &repo, "rust").unwrap().lines().len(), 1);
        remove(&with);
        assert!(!Path::new(&with.folder).exists());
        assert!(read(&with, &repo, "rust").is_none());
        std::fs::remove_dir_all(&runs).ok();
        std::fs::remove_dir_all(&repo).ok();
    }
}
