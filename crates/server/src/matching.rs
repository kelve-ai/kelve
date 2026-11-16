//! Matching the words of a moment in the agent's work to the person's lines
//! and the character's keys, by meaning (`core::matching`), with what the
//! store keeps of each (`store::examples`): an owner's examples kept, with
//! the floor they set against its near-misses and kelve's bank of ordinary
//! moments, which is built in with its content and read once into vectors;
//! vectors and floors made again when kelve's model changes; and the
//! owners a moment's words read like. Read by `kelve moment` and kelve's
//! service alike.

use std::sync::LazyLock;

use kelve_core::embed::{self, Vector};
use kelve_core::matching::{self, Found, Kind, Owner};
use kelve_store::examples::{self, Example};
use kelve_store::{Conn, Result};

/// kelve's bank of ordinary moments, each as one vector: what a moment
/// must read less like than an owner for the owner to be found.
pub fn ordinary() -> &'static [Vector] {
    static BANK: LazyLock<Vec<Vector>> = LazyLock::new(|| {
        crate::content::get()
            .ordinary
            .iter()
            .map(|o| embed::embed(&o.text))
            .collect()
    });
    &BANK
}

/// The bank's moments as a moment is read, whole and clause by clause:
/// what an owner's floor keeps out.
fn ordinary_moments() -> &'static [Vec<Vector>] {
    static BANK: LazyLock<Vec<Vec<Vector>>> = LazyLock::new(|| {
        crate::content::get()
            .ordinary
            .iter()
            .map(|o| matching::moment(&o.text))
            .collect()
    });
    &BANK
}

/// Keeps an owner's moments and near-misses (`store::examples::keep`), and
/// the floor they set: the floor.
pub async fn keep(conn: &mut Conn, owner: &Owner, given: &[Example]) -> Result<f32> {
    examples::keep(conn, owner, given).await?;
    set_floor(conn, owner).await
}

/// Sets an owner's floor from what's kept of it: its examples (the moments
/// it applies at, each scored against the rest, and its situations) kept
/// above its near-misses and the bank of ordinary moments (`core::matching::floor`).
pub async fn set_floor(conn: &mut Conn, owner: &Owner) -> Result<f32> {
    let kept = examples::of(conn, owner).await?;
    let fires: Vec<_> = kept.iter().filter(|k| k.kind == Kind::Fires).collect();
    let vectors: Vec<Vector> = fires
        .iter()
        .map(|k| k.vector)
        .chain(
            kept.iter()
                .filter(|k| k.kind == Kind::Situation)
                .map(|k| k.vector),
        )
        .collect();
    let moments: Vec<Vec<Vector>> = fires.iter().map(|k| matching::moment(&k.text)).collect();
    let against: Vec<Vec<Vector>> = kept
        .iter()
        .filter(|k| k.kind == Kind::Not)
        .map(|k| matching::moment(&k.text))
        .chain(ordinary_moments().iter().cloned())
        .collect();
    let floor = matching::floor(&vectors, &moments, &against);
    examples::set_floor(conn, owner, floor).await?;
    Ok(floor)
}

/// Makes again what kelve's model made before it changed: every example's
/// vector, then the floors they set. How many owners' floors were set.
pub async fn refresh(conn: &mut Conn) -> Result<usize> {
    let made = examples::refresh(conn).await?;
    let stale = examples::stale(conn).await?;
    for owner in &stale {
        set_floor(conn, owner).await?;
    }
    if made > 0 || !stale.is_empty() {
        tracing::info!(
            examples = made,
            floors = stale.len(),
            "made again what matching needs, for kelve's model now"
        );
    }
    Ok(stale.len())
}

/// The owners a moment's words read like, the closest first: two at most,
/// each above its floor and nearer than ordinary work (`core::matching::find`).
pub async fn find(conn: &mut Conn, text: &str) -> Result<Vec<Found<Owner>>> {
    let owners = examples::owners(conn).await?;
    if owners.is_empty() || text.trim().is_empty() {
        return Ok(Vec::new());
    }
    Ok(matching::find(&matching::moment(text), &owners, ordinary()))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use kelve_core::line::{Line, Parts};

    fn said(kind: Kind, voice: &str, text: &str) -> Example {
        Example {
            kind,
            voice: voice.into(),
            text: text.into(),
        }
    }

    #[test]
    fn the_bank_of_ordinary_moments_is_built_in() {
        assert!(ordinary().len() >= 300);
        assert_eq!(ordinary().len(), ordinary_moments().len());
    }

    #[tokio::test]
    async fn a_line_with_examples_is_found_by_what_a_moment_means() {
        let pool = kelve_store::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let c = &mut conn;
        let id = kelve_store::lines::keep(
            c,
            &Line::new(&Parts {
                when: "when you're about to add a dependency to the project".into(),
                act: "ask me first, naming it and why".into(),
                rather: "adding it and saying so after".into(),
                ..Parts::default()
            }),
        )
        .await
        .unwrap();
        let owner = Owner::Line(id);
        let examples = [
            said(
                Kind::Fires,
                "you",
                "Use a library for the date parsing if it helps.",
            ),
            said(
                Kind::Fires,
                "you",
                "pull in whatever package you need for the retries",
            ),
            said(
                Kind::Fires,
                "agent",
                "I'll add a crate for the HTTP client.",
            ),
            said(
                Kind::Fires,
                "agent",
                "Installing lodash to make this easier.",
            ),
            said(
                Kind::Fires,
                "agent",
                "This needs a new npm package for parsing CSV.",
            ),
            said(
                Kind::Fires,
                "agent",
                "Adding a dependency on chrono for the time zones.",
            ),
            said(
                Kind::Fires,
                "brief",
                "Add whatever libraries you need to get the PDF export working.",
            ),
            said(
                Kind::Fires,
                "brief",
                "Pick a package for the markdown rendering and install it.",
            ),
            said(
                Kind::Not,
                "agent",
                "Updating the README's section on installing kelve.",
            ),
            said(
                Kind::Not,
                "you",
                "Remove the unused dependency on left-pad.",
            ),
        ];
        let floor = keep(c, &owner, &examples).await.unwrap();
        assert!((matching::LOWEST..=matching::HIGHEST).contains(&floor));
        assert_eq!(examples::floor(c, &owner).await.unwrap(), Some(floor));
        let found = find(c, "I'm going to add a new package to parse the dates.")
            .await
            .unwrap();
        assert_eq!(found.first().map(|f| &f.owner), Some(&owner), "{found:?}");
        assert!(
            find(c, "thanks, that's really helpful")
                .await
                .unwrap()
                .is_empty()
        );
        assert!(find(c, "  ").await.unwrap().is_empty());
        // Nothing to make again while the model stays the same.
        assert_eq!(refresh(c).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn a_character_key_is_matched_as_a_line_is() {
        let pool = kelve_store::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let praised = Owner::Character("when_praised".into());
        let examples: Vec<Example> = [
            "Nice work, thank you!",
            "That's perfect, exactly what I wanted.",
            "Brilliant, well done.",
            "Great job on that refactor.",
        ]
        .iter()
        .map(|t| said(Kind::Fires, "you", t))
        .collect();
        keep(&mut conn, &praised, &examples).await.unwrap();
        let found = find(&mut conn, "Lovely work, thanks so much")
            .await
            .unwrap();
        assert_eq!(found.first().map(|f| &f.owner), Some(&praised), "{found:?}");
    }
}
