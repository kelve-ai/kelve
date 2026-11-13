//! Outside's episodes (`content/episodes/`), and one played for the
//! person's agent as it is now (`core::outside`): the way it goes at each
//! fork from its lines, and with a character, its lines in its own voice,
//! from the `voice` job, kept for that character until it changes. With no
//! character it's flat, and says so.

use kelve_core::character::{Voiced, answers};
use kelve_core::outside::{self, From};
use kelve_core::views::{Echo, EpisodeRow, EpisodeView, EpisodesView, FilmLineView};
use kelve_store::{flows, lines, persona as store};
use serde_json::{Value, json};

use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// The episodes, made or only named, in order, and whether the agent has a
/// character yet.
pub async fn list(app: &Shared) -> ApiResult<EpisodesView> {
    let mut conn = app.db.acquire().await?;
    let p = store::get(&mut conn).await?;
    drop(conn);
    let content = crate::content::get();
    Ok(EpisodesView {
        name: p.name,
        episodes: content
            .listed_episodes
            .iter()
            .map(|e| EpisodeRow {
                id: e.id.clone(),
                title: e.title.clone(),
                coming: e.coming || content.episode(&e.id).is_none(),
            })
            .collect(),
        character: !answers(&p.character).is_empty(),
    })
}

/// An episode, played for the agent as it is now.
pub async fn one(app: &Shared, id: &str) -> ApiResult<EpisodeView> {
    let Some(e) = crate::content::get().episode(id) else {
        return Err(ApiError::not_found("That episode isn't out yet."));
    };
    let mut conn = app.db.acquire().await?;
    let p = store::get(&mut conn).await?;
    let live = lines::live(&mut conn).await?;
    let kept = flows::voice(&mut conn, id).await?;
    drop(conn);
    let answered = answers(&p.character);
    // Its voice, kept for the character as it is now, or written now.
    let voiced: Option<Voiced> = if answered.is_empty() {
        None
    } else {
        let cached = match kept {
            Some((lines, at)) if at == p.character_at => serde_json::from_value(lines).ok(),
            _ => None,
        };
        Some(match cached {
            Some(v) => v,
            None => crate::jobs::voice(app, id).await?,
        })
    };
    let ways = outside::ways(e, &live);
    let played = outside::play(e, &p.name, &answered, voiced.as_ref(), &ways);
    let film = played
        .into_iter()
        .map(|x| FilmLineView {
            say: x.say,
            show: x.show,
            echo: x.from.map(|f| match f {
                From::Line(id) => {
                    let l = live.iter().find(|l| l.id == id);
                    Echo::Line {
                        place: l
                            .map(|l| crate::persona::line_view(l).place)
                            .unwrap_or_default(),
                        said: l.and_then(|l| l.said.first().cloned()).unwrap_or_default(),
                    }
                }
                From::Character { prompt, answer } => Echo::Character { prompt, answer },
                From::Flat => Echo::Flat {
                    said: e.speaks.flat_end.replace("{name}", &p.name),
                },
            }),
        })
        .collect();
    let cast: serde_json::Map<String, Value> = e
        .cast
        .iter()
        .map(|(who, c)| (who.clone(), serde_json::to_value(c).unwrap_or(Value::Null)))
        .collect();
    Ok(EpisodeView {
        id: e.id.clone(),
        title: e.title.clone(),
        name: p.name,
        set: e.set.clone(),
        props: json!(e.props),
        cast: Value::Object(cast),
        lines: film,
        voiced: voiced.is_some(),
    })
}
