//! The person's skills, read from disk into the store (docs/skills.md): their
//! own, in `config.skills_dir`, and each known project's, in its
//! `.kelve/skills/`. The files are the source of truth. kelve rereads them as
//! it starts, whenever the skills pages are looked at, and after each change
//! it makes itself (`agent_loop::files`), and keeps only what isn't in them:
//! what kind each skill is, and what each part's checks found. Every path
//! from a file to the store comes through `keep`, so a part is hashed one
//! way (`core::skills::part_hash`): a part whose words changed, by hand or
//! not, isn't checked any more (`store::skills::seen`), and one whose
//! whitespace alone changed keeps its checks; a part taken out is kept as
//! removed, with what its checks found, so putting it back brings them back.
//! Nothing here ever writes a skill: a skill edited by hand is reread, never
//! changed back. When checks run by themselves, new and changed parts are
//! checked once they're read (`skill_checks::auto`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use kelve_core::skills::{SectionKind, Skill, SkillKind, WorkKind, part_hash};
use kelve_store::skills::{self as kept, NewSkill, SeenPart};

use crate::pipeline;
use crate::skills_home;
use crate::state::Shared;

/// Where the skills of `root` are: the person's own for '', a project's
/// otherwise.
pub fn dir_of(app: &Shared, root: &str) -> PathBuf {
    if root.is_empty() {
        app.config.skills_dir.clone()
    } else {
        skills_home::project_dir(Path::new(root))
    }
}

/// The section a part is under, as the store has it.
pub fn section_name(kind: Option<SectionKind>) -> &'static str {
    kind.map_or("", section_kept)
}

/// The store's word for a section.
pub fn section_kept(kind: SectionKind) -> &'static str {
    match kind {
        SectionKind::HowYouLikeIt => "like",
        SectionKind::Steps => "steps",
        SectionKind::WatchOutFor => "watch",
    }
}

/// The section a store's word names.
pub fn section_of(word: &str) -> SectionKind {
    match word {
        "steps" => SectionKind::Steps,
        "watch" => SectionKind::WatchOutFor,
        _ => SectionKind::HowYouLikeIt,
    }
}

/// A skill's kind, from where it is and its name: a project's, one of the
/// person's own named for a kind of work ("how you like it"), or else a
/// procedure ("how you do something").
pub fn kind_of(root: &str, name: &str) -> SkillKind {
    if !root.is_empty() {
        SkillKind::Project
    } else if WorkKind::of(name).is_some_and(|k| k.name() == name) {
        SkillKind::Like
    } else {
        SkillKind::Do
    }
}

/// The store's word for a kind.
pub fn kind_word(kind: SkillKind) -> &'static str {
    match kind {
        SkillKind::Like => "like",
        SkillKind::Do => "do",
        SkillKind::Project => "project",
    }
}

/// Reads every skill on disk into the store: the person's own, then each
/// known project's. Skills whose folders are gone are forgotten, but only
/// where the folder they were in can still be read.
pub async fn sync(app: &Shared) -> pipeline::Result<()> {
    let roots = {
        let mut conn = app.db.acquire().await?;
        kelve_store::checking::known_roots(&mut conn).await?
    };
    sync_root(app, "").await?;
    for root in roots {
        if Path::new(&root).is_dir() {
            sync_root(app, &root).await?;
        }
    }
    checks_follow(app).await;
    Ok(())
}

/// Checks new and changed parts, when checks run by themselves.
async fn checks_follow(app: &Shared) {
    if let Err(e) = crate::skill_checks::auto(app).await {
        tracing::warn!(error = %e.message, "couldn't start checking new parts of skills");
    }
}

/// Reads the skills of one place, the person's own ('') or a project's.
pub async fn sync_root(app: &Shared, root: &str) -> pipeline::Result<()> {
    let dir = dir_of(app, root);
    let found = match skills_home::list(&dir) {
        Ok(found) => found,
        Err(e) => {
            tracing::warn!(error = %e, own = root.is_empty(), "couldn't list the skills folder");
            return Ok(());
        }
    };
    let mut names = HashSet::new();
    for f in &found {
        match std::fs::read_to_string(f.dir.join(skills_home::FILE)) {
            Ok(text) => {
                keep(app, root, &f.name, &text).await?;
                names.insert(f.name.clone());
            }
            Err(e) => tracing::warn!(error = %e, skill = %f.name, "couldn't read a skill"),
        }
    }
    let mut conn = app.db.acquire().await?;
    for skill in kept::all(&mut conn, "made").await? {
        if skill.root == root && !names.contains(&skill.name) {
            kept::forget(&mut conn, skill.id).await?;
        }
    }
    Ok(())
}

/// Rereads one skill from disk: its id, or none when it isn't there.
pub async fn sync_skill(app: &Shared, root: &str, name: &str) -> pipeline::Result<Option<i64>> {
    let text = skills_home::read(&dir_of(app, root), name)
        .map_err(|e| pipeline::Failed::Other(format!("couldn't read a skill: {e}")))?;
    match text {
        Some(text) => {
            let id = keep(app, root, name, &text).await?;
            checks_follow(app).await;
            Ok(Some(id))
        }
        None => {
            let mut conn = app.db.acquire().await?;
            if let Some(s) = kept::by_name(&mut conn, root, name).await?
                && s.state == "made"
            {
                kept::forget(&mut conn, s.id).await?;
            }
            Ok(None)
        }
    }
}

/// Keeps a skill as its file reads: its kind as kelve knows it, and each
/// part by its heading, hashed the one way. Its id.
pub async fn keep(app: &Shared, root: &str, name: &str, text: &str) -> pipeline::Result<i64> {
    let mut conn = app.db.acquire().await?;
    let known = kept::by_name(&mut conn, root, name).await?;
    let (kind, work) = match &known {
        Some(k) if k.state == "made" => (k.kind.clone(), k.work.clone()),
        _ => {
            let kind = kind_of(root, name);
            let work = if kind == SkillKind::Like { name } else { "" };
            (kind_word(kind).to_string(), work.to_string())
        }
    };
    let id = match &known {
        // Unchanged: the store has it as it is.
        Some(k) if k.state == "made" && k.kind == kind && k.work == work => k.id,
        _ => {
            kept::add(
                &mut conn,
                &NewSkill {
                    name,
                    kind: &kind,
                    work: &work,
                    root,
                    suggested: None,
                },
            )
            .await?
        }
    };
    let skill = Skill::parse(text);
    let sections = skill.sections();
    let parts: Vec<(String, String, &'static str, String)> = sections
        .iter()
        .flat_map(|s| {
            s.parts.iter().map(move |p| {
                (
                    p.key.clone(),
                    p.heading.clone(),
                    section_name(s.kind),
                    part_hash(&p.markdown),
                )
            })
        })
        .filter(|(key, ..)| !key.is_empty())
        .collect();
    // A heading written twice is one part, as the store knows it: the first.
    let mut seen_keys = HashSet::new();
    let seen: Vec<SeenPart> = parts
        .iter()
        .filter(|(key, ..)| seen_keys.insert(key.clone()))
        .map(|(key, heading, section, body_hash)| SeenPart {
            key,
            heading,
            section,
            body_hash,
        })
        .collect();
    kept::seen(&mut conn, id, &seen).await?;
    Ok(id)
}

/// Reads every skill once kelve has started, so its pages and its hook find
/// them in the store.
pub fn start(app: &Shared) {
    let app = app.clone();
    tokio::spawn(async move {
        if let Err(e) = sync(&app).await {
            tracing::warn!(error = %e, "couldn't read the skills on disk");
        }
    });
}
