//! Someone's first run (board LoopFirstRun): install, then kelve opens on
//! their first question, on their latest work in a language with a verified
//! benchmark (`first_skill::VERIFIED`), with nothing to set up first. The
//! first skill is that work's kind. When their latest commit isn't in one,
//! the question is on the latest work that is, across their recent
//! repositories (`earlier`); when none of it is, kelve says so plainly and
//! starts nothing it can't score. The first question is the debrief's own
//! first, or its first in a kind with a verified benchmark when that one
//! isn't, and the first skill follows it: what the page says the answer goes
//! into is what it goes into; once answered, the first skill is the one the
//! first answer went into. Then the jobs step, on the question's own page;
//! the part held, that afternoon, on home; and meeting the agent.

use chrono::{DateTime, Utc};
use kelve_core::first_skill;
use kelve_core::skills::work::WorkKind;
use kelve_core::views::{FirstNone, FirstRunView, FirstWork};
use serde::{Deserialize, Serialize};

use crate::earlier::Found;
use crate::error::ApiResult;
use crate::state::Shared;

/// What kelve chose for someone's first question, kept in settings: the
/// facts, said afresh each time they're shown.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    /// The first question's debrief, once it's started.
    pub debrief: Option<i64>,
    /// The first skill's kind, by name: `rust`.
    pub skill: Option<String>,
    /// The work it's on.
    pub title: String,
    pub project: String,
    /// When it was done (ms), and how many commits: none for what isn't
    /// committed yet.
    pub at: i64,
    pub commits: usize,
    /// The latest work, when it wasn't one kelve can score: how many commits,
    /// and the language it's in, when kelve could tell.
    pub passed_over: Option<(usize, Option<String>)>,
    /// None of the recent work fits: the languages it's in, most first.
    pub none: Option<Vec<String>>,
}

/// The first question's work, chosen from what was found, latest first:
/// the latest in a kind with a verified benchmark, and the latest of all
/// when that one isn't.
pub fn choose(found: &[Found]) -> Kept {
    let fits = |f: &&Found| f.kind.is_some_and(first_skill::has_tasks);
    let Some(chosen) = found.iter().find(fits) else {
        let mut languages: Vec<String> = Vec::new();
        for l in found.iter().filter_map(|f| f.language.clone()) {
            if !languages.contains(&l) {
                languages.push(l);
            }
        }
        return Kept {
            none: Some(languages),
            ..Kept::default()
        };
    };
    let latest = found.first().filter(|l| l.key() != chosen.key());
    Kept {
        debrief: None,
        skill: chosen.kind.map(|k| k.name().to_string()),
        title: chosen.title.clone(),
        project: chosen.project.clone(),
        at: chosen.at,
        commits: chosen.commits,
        passed_over: latest.map(|l| (l.commits, l.language.clone())),
        none: None,
    }
}

/// When work was done, as the line above the first question says it: "12
/// minutes ago", "3 hours ago", "yesterday", "on Thursday".
fn ago(app: &Shared, at: i64, now: i64) -> String {
    let minutes = (now - at).max(0) / 60_000;
    let today = app.config.today();
    let day = app
        .config
        .day_of(DateTime::<Utc>::from_timestamp_millis(at).unwrap_or_default());
    match minutes {
        0 => "just now".into(),
        1 => "a minute ago".into(),
        2..=59 => format!("{minutes} minutes ago"),
        60..=119 if day == today => "an hour ago".into(),
        _ if day == today => format!("{} hours ago", minutes / 60),
        _ => crate::earlier::when_said(app, at),
    }
}

/// The work as the line above the first question says it.
fn work_said(app: &Shared, k: &Kept, now: i64) -> FirstWork {
    let when = ago(app, k.at, now);
    let what = |commits: usize| match commits {
        0 => "work not yet committed".to_string(),
        1 => "commit".to_string(),
        n => format!("{n} commits"),
    };
    match &k.passed_over {
        None => FirstWork {
            lead: match k.commits {
                0 => "What you haven’t committed yet in".into(),
                n => format!("Your latest {},", what(n)),
            },
            title: if k.commits == 0 {
                k.project.clone()
            } else {
                k.title.clone()
            },
            tail: format!(", {when}."),
        },
        Some((commits, language)) => {
            let skill = k
                .skill
                .as_deref()
                .and_then(WorkKind::of)
                .map_or("", |w| w.label());
            let latest = match commits {
                0 => "Your work not yet committed".to_string(),
                n => format!("Your latest {}", what(*n)),
            };
            let passed = match language {
                Some(l) => format!("{latest}, in {l}, isn’t one kelve can score."),
                None => format!("{latest} isn’t in a language kelve can score."),
            };
            FirstWork {
                lead: format!("From your latest {skill} work,"),
                title: k.title.clone(),
                tail: format!(" in {}, {when}. {passed}", k.project),
            }
        }
    }
}

/// The plain screen for someone none of whose recent work fits.
fn none_said(languages: &[String]) -> FirstNone {
    let scored = first_skill::verified_said(false);
    let first = if languages.is_empty() {
        format!(
            "kelve earns your agent verified scores in {scored}. There’s no recent work of your agent’s to start from yet."
        )
    } else {
        let shown: Vec<&str> = languages.iter().take(3).map(String::as_str).collect();
        format!(
            "kelve earns your agent verified scores in {scored}. Your recent work is in {}, so there’s nothing yet to start from.",
            kelve_core::text::listed(&shown, "and")
        )
    };
    let n = first_skill::VERIFIED.len();
    let those = match n {
        2 => "those two".to_string(),
        3 => "those three".to_string(),
        _ => "those".to_string(),
    };
    FirstNone {
        title: format!("Hand over some {}", first_skill::verified_said(true)),
        lines: vec![
            first,
            format!(
                "Next time your agent hands over work in one of {those}, kelve asks its first question."
            ),
        ],
        later: format!(
            "Later, any work can teach your agent, in any language. Only {} can earn a score for now.",
            if n == 3 { "these three" } else { "these" }
        ),
    }
}

/// Whether the first question has been answered: its debrief went through,
/// or the first skill has a part.
async fn answered(app: &Shared, k: &Kept) -> ApiResult<bool> {
    let Some(id) = k.debrief else {
        return Ok(false);
    };
    let mut conn = app.db.acquire().await?;
    let sent = kelve_store::debriefs::get(&mut conn, id)
        .await?
        .is_some_and(|d| d.state == "sent");
    if sent {
        return Ok(true);
    }
    // The first skill as it stands: the first question's, or the first
    // answer's, which can differ from the work's kind kelve began with.
    let skill = app
        .settings()
        .first_skill
        .clone()
        .or_else(|| k.skill.clone());
    match skill {
        Some(skill) => has_parts(&mut conn, &skill).await,
        None => Ok(false),
    }
}

/// Whether the person's skill for a kind of work has a part.
async fn has_parts(conn: &mut kelve_store::Conn, skill: &str) -> ApiResult<bool> {
    Ok(match kelve_store::skills::like_for(conn, skill).await? {
        Some(s) => !kelve_store::skills::parts(conn, s.id, false)
            .await?
            .is_empty(),
        None => false,
    })
}

/// The first question's debrief, while the first run waits for its first
/// answer.
pub async fn waiting(app: &Shared) -> ApiResult<Option<i64>> {
    let Some(k) = app.settings().first_run.clone() else {
        return Ok(None);
    };
    let Some(debrief) = k.debrief else {
        return Ok(None);
    };
    Ok((!answered(app, &k).await?).then_some(debrief))
}

/// The first skill is a kind of work with a verified benchmark that the
/// first run's question, or its first answer, is in: the one the page said
/// the answer goes into. Kinds without one are never the first skill.
pub async fn chose(app: &Shared, skill: &str) -> ApiResult<()> {
    if !WorkKind::of(skill).is_some_and(first_skill::has_tasks)
        || app.settings().first_skill.as_deref() == Some(skill)
    {
        return Ok(());
    }
    app.update_settings(|s| {
        s.first_skill = Some(skill.to_string());
        Ok(())
    })
    .await?;
    app.publish(kelve_core::views::ServerEvent::Settings);
    Ok(())
}

/// At start-up: a first skill with no parts, when the person's first answer
/// went into another skill with a verified benchmark, becomes that one. Before
/// the first skill followed the question asked, an answer could go into one
/// skill while the first skill stayed the work's kind.
pub async fn repair(app: &Shared) -> ApiResult<()> {
    let Some(first) = app.settings().first_skill.clone() else {
        return Ok(());
    };
    let answered = {
        let mut conn = app.db.acquire().await?;
        if has_parts(&mut conn, &first).await? {
            return Ok(());
        }
        kelve_store::teach::first_added(&mut conn).await?
    };
    let Some(into) = answered.map(|d| d.skill).filter(|s| *s != first) else {
        return Ok(());
    };
    if !WorkKind::of(&into).is_some_and(first_skill::has_tasks) {
        return Ok(());
    }
    tracing::info!(from = %first, to = %into, "the first skill follows the first answer");
    chose(app, &into).await
}

/// The most debriefs looked through for work kelve can score, when none of
/// the recent work fitted.
const MOST_LOOKED: i64 = 20;

/// Work handed over since, in a language with a verified benchmark, when
/// none of the recent work was: it's the first question's, and its kind the
/// first skill. Work in any other language leaves the first run as it is.
async fn handed_over_since(app: &Shared) -> ApiResult<Option<Kept>> {
    let mut conn = app.db.acquire().await?;
    for d in kelve_store::debriefs::latest(&mut conn, MOST_LOOKED).await? {
        let Some(h) = d.handover else { continue };
        let Some(handed) = kelve_store::handovers::get(&mut conn, h).await? else {
            continue;
        };
        let files = kelve_store::handovers::files(&mut conn, h).await?;
        let kind = kelve_core::skills::work::dominant(
            files.iter().filter(|f| f.skip.is_none()).map(|f| {
                (
                    f.path.as_str(),
                    u32::try_from(f.added + f.removed).unwrap_or(0),
                )
            }),
        );
        let Some(kind) = kind.filter(|k| first_skill::has_tasks(*k)) else {
            continue;
        };
        let title = [d.title.trim(), handed.title.trim()]
            .into_iter()
            .find(|t| !t.is_empty())
            .unwrap_or("your work")
            .to_string();
        return Ok(Some(Kept {
            debrief: Some(d.id),
            skill: Some(kind.name().to_string()),
            title,
            project: std::path::Path::new(&handed.root)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            at: handed.at,
            commits: usize::from(!handed.uncommitted),
            passed_over: None,
            none: None,
        }));
    }
    Ok(None)
}

/// Someone's first run, as kelve chose it, until it's over: their first
/// question answered. When none of their recent work fitted, it waits for
/// work handed over in a language kelve can score, whose question becomes
/// the first.
pub async fn view(app: &Shared) -> ApiResult<Option<FirstRunView>> {
    let Some(mut k) = app.settings().first_run.clone() else {
        return Ok(None);
    };
    if k.debrief.is_none()
        && let Some(found) = handed_over_since(app).await?
    {
        let skill = found.skill.clone();
        let since = Utc::now().timestamp_millis();
        app.update_settings(|s| {
            if s.first_skill.is_none() {
                s.first_skill = skill;
                s.first_since = since;
            }
            s.first_run = Some(found.clone());
            Ok(())
        })
        .await?;
        k = found;
    }
    let now = Utc::now().timestamp_millis();
    let answered = answered(app, &k).await?;
    // Let go, the first question is done with too: home stops offering it.
    let let_go = match k.debrief {
        Some(d) => {
            let mut conn = app.db.acquire().await?;
            kelve_store::questions::met(&mut conn, &[d])
                .await?
                .iter()
                .any(|m| m.skipped > 0)
        }
        None => false,
    };
    // The skill its question goes into, as that question's page says it:
    // asking it makes the first skill agree with it (`teach::handed_over`).
    let asked = match k.debrief.filter(|_| !answered) {
        Some(d) => crate::teach::handed_over(app, d)
            .await?
            .question
            .filter(|q| q.first_skill)
            .map(|q| q.skill.title),
        None => None,
    };
    let first = app
        .settings()
        .first_skill
        .clone()
        .or_else(|| k.skill.clone());
    Ok(Some(FirstRunView {
        debrief: k.debrief,
        skill: asked.or_else(|| {
            first
                .as_deref()
                .and_then(WorkKind::of)
                .map(|w| w.label().to_string())
        }),
        work: k.debrief.map(|_| work_said(app, &k, now)),
        none: k.none.as_deref().map(none_said),
        answered: answered || let_go,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kelve_engine::git::Which;
    use std::path::PathBuf;

    fn work(title: &str, kind: Option<WorkKind>, language: Option<&str>, at: i64) -> Found {
        Found {
            root: PathBuf::from(format!("/w/{title}")),
            project: "kelve".into(),
            which: Which::Commit(title.into()),
            title: title.into(),
            files: 3,
            at,
            commits: 1,
            kind,
            language: language.map(str::to_string),
        }
    }

    #[test]
    fn the_first_question_is_on_the_latest_work_kelve_can_score() {
        let rust = work("walk", Some(WorkKind::Rust), Some("Rust"), 10);
        let k = choose(std::slice::from_ref(&rust));
        assert_eq!(k.skill.as_deref(), Some("rust"));
        assert_eq!(k.passed_over, None, "the latest commit goes straight in");

        let nix = work("flake", Some(WorkKind::Config), None, 20);
        let k = choose(&[nix, rust.clone()]);
        assert_eq!(k.skill.as_deref(), Some("rust"));
        assert_eq!(k.title, "walk");
        assert_eq!(k.passed_over, Some((1, None)), "the latest was passed over");

        let lua = work("lua", Some(WorkKind::Config), Some("Lua"), 30);
        let sh = work("sh", Some(WorkKind::Shell), Some("shell"), 20);
        let go = work("go", Some(WorkKind::Go), Some("Go"), 10);
        let k = choose(&[lua, sh, go]);
        assert_eq!(k.skill, None);
        assert_eq!(
            k.none,
            Some(vec![
                "Lua".to_string(),
                "shell".to_string(),
                "Go".to_string()
            ])
        );
    }

    #[test]
    fn with_none_that_fits_kelve_says_so_plainly() {
        let n = none_said(&["Nix".into(), "Lua".into(), "shell".into()]);
        assert_eq!(n.title, "Hand over some Rust, Python or TypeScript");
        assert_eq!(
            n.lines[0],
            "kelve earns your agent verified scores in Rust, Python and TypeScript. Your recent work is in Nix, Lua and shell, so there’s nothing yet to start from."
        );
        assert_eq!(
            n.lines[1],
            "Next time your agent hands over work in one of those three, kelve asks its first question."
        );
        assert!(none_said(&[]).lines[0].contains("no recent work"));
    }
}
