//! How you work: how the person wants an agent to work, whatever the work
//! is. It's kept as the skill `everywhere`, the name agents load it by,
//! always, and shown as "How you work" (`core::skills::work`). It comes
//! second to the skills for kinds of work: filled only from what the person
//! corrected (`core::debrief`), never checked, so every part of it is
//! always sent to the agent (`skill_checks`), with no track and no part in
//! a verified score (`your_agent`), and its questions asked after every
//! other skill's (`core::questions`).
//!
//! In a store from before it was called that, the skill was Everywhere, and
//! checked like any other: as kelve starts, its title is put right where
//! it's still kelve's own, any check of it going is stopped, and what
//! checks found of its parts is forgotten.

use kelve_core::skills::Skill;
use kelve_core::skills::work::WorkKind;

use crate::error::ApiResult;
use crate::skills_sync::dir_of;
use crate::state::Shared;

/// The title kelve gave the skill before it was How you work.
const WAS: &str = "Everywhere";

/// Whether a skill is How you work: the person's own, by its name.
pub fn is(root: &str, name: &str) -> bool {
    root.is_empty() && WorkKind::how_you_work(name)
}

/// A skill's text with kelve's old title for it put right: none when the
/// title isn't the old one, as when the person gave it their own.
fn retitled(text: &str) -> Option<String> {
    if Skill::parse(text).title().as_deref().map(str::trim) != Some(WAS) {
        return None;
    }
    let mut done = false;
    let lines: Vec<String> = text
        .lines()
        .map(|l| {
            if !done && l.trim() == format!("# {WAS}") {
                done = true;
                format!("# {}", WorkKind::Everywhere.label())
            } else {
                l.to_string()
            }
        })
        .collect();
    done.then(|| lines.join("\n") + if text.ends_with('\n') { "\n" } else { "" })
}

/// Puts a store from before How you work right, as kelve starts: its title
/// where it's still kelve's own, no check of it going, and nothing kept of
/// what checks found of its parts. It changes nothing once that's so.
pub async fn settle(app: &Shared) -> ApiResult<()> {
    let name = WorkKind::Everywhere.name();
    let dir = dir_of(app, "");
    if let Some(new) = crate::skills_home::read(&dir, name)
        .ok()
        .flatten()
        .as_deref()
        .and_then(retitled)
    {
        crate::skills_home::write(&dir, name, &new).map_err(crate::error::ApiError::internal)?;
        crate::skills_sync::sync_skill(app, "", name).await?;
        tracing::info!("the Everywhere skill is now How you work");
    }
    let skill = {
        let mut conn = app.db.acquire().await?;
        kelve_store::skills::all(&mut conn, "made")
            .await?
            .into_iter()
            .find(|s| is(&s.root, &s.name))
    };
    let Some(skill) = skill else {
        return Ok(());
    };
    let going = {
        let mut conn = app.db.acquire().await?;
        !kelve_store::checking::open_checks(&mut conn, skill.id)
            .await?
            .is_empty()
            || kelve_store::skills::parts(&mut conn, skill.id, false)
                .await?
                .iter()
                .any(|p| p.state == "running")
    };
    if going {
        crate::skill_checks::stop(app, &skill).await?;
    }
    let forgotten = {
        let mut conn = app.db.acquire().await?;
        kelve_store::skills::forget_checks(&mut conn, skill.id).await?
    };
    if forgotten > 0 {
        // Every part is sent again, in agents' skills folders too.
        crate::agent_loop::links::sent_in_step(app).await;
        app.publish(kelve_core::views::ServerEvent::Skills);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_kelves_own_old_title_is_put_right() {
        let old = "---\nname: everywhere\ndescription: Use always, in any project.\n---\n\n# Everywhere\n\nWhat holds in every kind of work.\n\n## How you like it\n\n### Ask first\nEverywhere I work, ask before a rewrite.\n";
        let new = retitled(old).expect("retitled");
        assert!(new.contains("\n# How you work\n"));
        // Nothing else changes: the name agents load it by, its description, its parts.
        assert_eq!(new.replace("# How you work", "# Everywhere"), old);
        // Done once, and a title the person gave it is theirs.
        assert_eq!(retitled(&new), None);
        assert_eq!(retitled(&old.replace("# Everywhere", "# My ways")), None);
        assert!(is("", "everywhere"));
        assert!(!is("/work/ledger", "everywhere"));
        assert!(!is("", "rust"));
    }
}
