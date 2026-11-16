//! What's matched by meaning to the words of a moment in the agent's work
//! (`core::matching`): each owner's examples (a line's, or a key of the
//! character's file's), each kept with its vector from kelve's model and
//! that model's id, and each owner's floor. A vector is made as its example
//! is kept, and made again when kelve's model changes (`refresh`). Private:
//! nothing here leaves the person's computer.

use kelve_core::embed::{self, MODEL, Vector};
use kelve_core::matching::{FLOOR, Kind, Matchable, Owner};

use crate::{Conn, Result, now};

/// An example, as it's given to be kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Example {
    pub kind: Kind,
    /// Whose words a moment is in: `you`, `agent` or `brief`; '' for a
    /// situation.
    pub voice: String,
    pub text: String,
}

/// An example as it's kept, with its vector.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub kind: Kind,
    pub voice: String,
    pub text: String,
    pub vector: Vector,
}

/// Keeps an owner's examples of these kinds in place of those it had,
/// each with its vector.
async fn put(conn: &mut Conn, owner: &Owner, kinds: &[Kind], examples: &[Example]) -> Result<()> {
    for kind in kinds {
        sqlx::query("delete from examples where owner = ? and kind = ?")
            .bind(owner.name())
            .bind(kind.name())
            .execute(&mut *conn)
            .await?;
    }
    for e in examples.iter().filter(|e| kinds.contains(&e.kind)) {
        let text = e.text.trim();
        if text.is_empty() {
            continue;
        }
        sqlx::query(
            "insert into examples (owner, kind, voice, text, vector, model)
             values (?, ?, ?, ?, ?, ?)",
        )
        .bind(owner.name())
        .bind(e.kind.name())
        .bind(e.voice.trim())
        .bind(text)
        .bind(embed::to_bytes(&embed::embed(text)))
        .bind(MODEL)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Keeps the moments an owner applies at and its near-misses, in place of
/// those it had. Its situations stay. Its floor is set apart, from them
/// (`set_floor`).
pub async fn keep(conn: &mut Conn, owner: &Owner, examples: &[Example]) -> Result<()> {
    put(conn, owner, &[Kind::Fires, Kind::Not], examples).await
}

/// Keeps an owner's own words of when it applies (a line's situations and
/// its sentence), in place of those it had.
pub async fn situations(conn: &mut Conn, owner: &Owner, texts: &[&str]) -> Result<()> {
    let examples: Vec<Example> = texts
        .iter()
        .map(|t| Example {
            kind: Kind::Situation,
            voice: String::new(),
            text: (*t).to_string(),
        })
        .collect();
    put(conn, owner, &[Kind::Situation], &examples).await
}

/// An owner's examples, in the order they were kept.
pub async fn of(conn: &mut Conn, owner: &Owner) -> Result<Vec<Kept>> {
    let rows: Vec<(String, String, String, Vec<u8>)> = sqlx::query_as(
        "select kind, voice, text, vector from examples where owner = ? order by id",
    )
    .bind(owner.name())
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(kind, voice, text, vector)| {
            Some(Kept {
                kind: Kind::parse(&kind)?,
                voice,
                text,
                vector: embed::from_bytes(&vector)?,
            })
        })
        .collect())
}

/// Sets an owner's floor, by kelve's model now.
pub async fn set_floor(conn: &mut Conn, owner: &Owner, floor: f32) -> Result<()> {
    sqlx::query(
        "insert into floors (owner, floor, model, at) values (?, ?, ?, ?)
         on conflict (owner) do update set floor = excluded.floor, model = excluded.model,
           at = excluded.at",
    )
    .bind(owner.name())
    .bind(f64::from(floor))
    .bind(MODEL)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// An owner's floor, by kelve's model now: none when it hasn't one yet.
pub async fn floor(conn: &mut Conn, owner: &Owner) -> Result<Option<f32>> {
    let f: Option<f64> =
        sqlx::query_scalar("select floor from floors where owner = ? and model = ?")
            .bind(owner.name())
            .bind(MODEL)
            .fetch_optional(&mut *conn)
            .await?;
    Ok(f.map(|f| f as f32))
}

/// Makes again the vector of every example another model made, or none
/// did: how many. Their owners' floors are set again apart (`stale`).
pub async fn refresh(conn: &mut Conn) -> Result<usize> {
    let rows: Vec<(i64, String)> = sqlx::query_as("select id, text from examples where model != ?")
        .bind(MODEL)
        .fetch_all(&mut *conn)
        .await?;
    for (id, text) in &rows {
        sqlx::query("update examples set vector = ?, model = ? where id = ?")
            .bind(embed::to_bytes(&embed::embed(text)))
            .bind(MODEL)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(rows.len())
}

/// The owners with moments to match on but no floor by kelve's model now.
pub async fn stale(conn: &mut Conn) -> Result<Vec<Owner>> {
    let names: Vec<String> = sqlx::query_scalar(
        "select distinct e.owner from examples e
          where e.kind = 'fires'
            and not exists (select 1 from floors f where f.owner = e.owner and f.model = ?)
          order by e.owner",
    )
    .bind(MODEL)
    .fetch_all(&mut *conn)
    .await?;
    Ok(names.iter().filter_map(|n| Owner::parse(n)).collect())
}

/// Every owner to match a moment against, each with what it's matched on
/// (the moments it applies at and its situations, never its near-misses)
/// and its floor: the active lines and the character's keys. Only vectors
/// kelve's model now made; 0.40 where an owner has no floor by it.
pub async fn owners(conn: &mut Conn) -> Result<Vec<Matchable<Owner>>> {
    let rows: Vec<(String, Vec<u8>, Option<f64>)> = sqlx::query_as(
        "select e.owner, e.vector, f.floor from examples e
           left join floors f on f.owner = e.owner and f.model = e.model
          where e.kind != 'not' and e.model = ?1
            and (e.owner not like 'line/%'
                 or exists (select 1 from lines l
                             where l.state = 'active' and 'line/' || l.id = e.owner))
          order by e.owner, e.id",
    )
    .bind(MODEL)
    .fetch_all(&mut *conn)
    .await?;
    let mut out: Vec<Matchable<Owner>> = Vec::new();
    for (name, vector, floor) in rows {
        let (Some(owner), Some(vector)) = (Owner::parse(&name), embed::from_bytes(&vector)) else {
            continue;
        };
        match out.last_mut() {
            Some(last) if last.owner == owner => last.examples.push(vector),
            _ => out.push(Matchable {
                owner,
                examples: vec![vector],
                floor: floor.map_or(FLOOR, |f| f as f32),
            }),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn fires(text: &str) -> Example {
        Example {
            kind: Kind::Fires,
            voice: "you".into(),
            text: text.into(),
        }
    }

    #[tokio::test]
    async fn an_owners_examples_are_kept_with_their_vectors_and_replaced_whole() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let praised = Owner::Character("when_praised".into());
        let near = Example {
            kind: Kind::Not,
            voice: "agent".into(),
            text: "The praise module needs a test.".into(),
        };
        keep(
            &mut conn,
            &praised,
            &[fires("Nice work, thanks!"), near.clone(), fires("  ")],
        )
        .await
        .unwrap();
        situations(&mut conn, &praised, &["When the person praises the work"])
            .await
            .unwrap();
        let kept = of(&mut conn, &praised).await.unwrap();
        assert_eq!(kept.len(), 3);
        assert_eq!(kept[0].vector, embed::embed("Nice work, thanks!"));
        assert_eq!((kept[1].kind, kept[1].voice.as_str()), (Kind::Not, "agent"));
        // Kept again, the moments and near-misses go, the situations stay.
        keep(&mut conn, &praised, &[fires("Brilliant, that's it.")])
            .await
            .unwrap();
        let kinds: Vec<Kind> = of(&mut conn, &praised)
            .await
            .unwrap()
            .iter()
            .map(|k| k.kind)
            .collect();
        assert_eq!(kinds, [Kind::Situation, Kind::Fires]);
        // Matched on, with no floor yet: 0.40, and stale until it has one.
        let all = owners(&mut conn).await.unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].examples.len(), all[0].floor), (2, FLOOR));
        assert_eq!(
            stale(&mut conn).await.unwrap(),
            std::slice::from_ref(&praised)
        );
        set_floor(&mut conn, &praised, 0.47).await.unwrap();
        assert!(stale(&mut conn).await.unwrap().is_empty());
        assert_eq!(floor(&mut conn, &praised).await.unwrap(), Some(0.47));
        assert!((owners(&mut conn).await.unwrap()[0].floor - 0.47).abs() < 1e-6);
    }

    #[tokio::test]
    async fn another_models_vectors_are_made_again_and_its_floors_set_again() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let owner = Owner::Character("when_wrong".into());
        keep(&mut conn, &owner, &[fires("No, that's wrong.")])
            .await
            .unwrap();
        set_floor(&mut conn, &owner, 0.5).await.unwrap();
        sqlx::query("update examples set model = 'old', vector = x'00'")
            .execute(&mut *conn)
            .await
            .unwrap();
        sqlx::query("update floors set model = 'old'")
            .execute(&mut *conn)
            .await
            .unwrap();
        assert!(owners(&mut conn).await.unwrap().is_empty());
        assert_eq!(floor(&mut conn, &owner).await.unwrap(), None);
        assert_eq!(refresh(&mut conn).await.unwrap(), 1);
        assert_eq!(refresh(&mut conn).await.unwrap(), 0);
        let all = owners(&mut conn).await.unwrap();
        assert_eq!(all[0].examples[0], embed::embed("No, that's wrong."));
        assert_eq!(all[0].floor, FLOOR);
        assert_eq!(stale(&mut conn).await.unwrap(), [owner]);
    }

    #[tokio::test]
    async fn only_active_lines_are_matched() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let parts = kelve_core::line::Parts {
            when: "when the request could mean two things".into(),
            act: "ask which one they meant".into(),
            rather: "picking one".into(),
            ..Default::default()
        };
        let id = crate::lines::keep(&mut conn, &kelve_core::line::Line::new(&parts))
            .await
            .unwrap();
        let line = Owner::Line(id);
        // A line kept has its sentence to match on, at once.
        assert_eq!(of(&mut conn, &line).await.unwrap().len(), 1);
        keep(&mut conn, &line, &[fires("add search to the app")])
            .await
            .unwrap();
        assert_eq!(owners(&mut conn).await.unwrap()[0].examples.len(), 2);
        crate::lines::remove(&mut conn, id).await.unwrap();
        assert!(owners(&mut conn).await.unwrap().is_empty());
    }
}
