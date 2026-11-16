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
use kelve_core::matching::{self, Found, Kind, Matchable, Owner};
use kelve_store::examples::{self, Example};
use kelve_store::{Conn, Result, lines};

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

/// The owners a moment's words read like, the closest first, each above its
/// floor and nearer than ordinary work (`core::matching::ranked`): two
/// lines at most, and the one key of the character's file closest, taken
/// apart so neither keeps the other out.
pub async fn find(conn: &mut Conn, text: &str) -> Result<Vec<Found<Owner>>> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut owners = examples::owners(conn).await?;
    // A line with nothing kept to match it on (one put in the store by
    // other means): matched on its own sentence and situations, read now.
    for (id, texts) in lines::unmatched(conn).await? {
        owners.push(Matchable {
            owner: Owner::Line(id),
            examples: texts.iter().map(|t| embed::embed(t)).collect(),
            floor: matching::FLOOR,
        });
    }
    if owners.is_empty() {
        return Ok(Vec::new());
    }
    let (mut lines, mut keys) = (0, 0);
    Ok(
        matching::ranked(&matching::moment(text), &owners, ordinary())
            .into_iter()
            .filter(|f| {
                let n = match f.owner {
                    Owner::Line(_) => &mut lines,
                    Owner::Character(_) => &mut keys,
                };
                *n += 1;
                match f.owner {
                    Owner::Line(_) => *n <= matching::MOST_FOUND,
                    Owner::Character(_) => *n <= 1,
                }
            })
            .collect(),
    )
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

    #[tokio::test]
    async fn a_line_with_nothing_kept_to_match_it_on_is_matched_on_its_own_words() {
        let pool = kelve_store::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let c = &mut conn;
        let mut l = Line::new(&Parts {
            when: "you search a codebase for where a thing is defined".into(),
            act: "start from its tests".into(),
            rather: "reading files at random".into(),
            ..Parts::default()
        });
        l.situations = vec!["Searching for where something is defined".into()];
        let id = kelve_store::lines::keep(c, &l).await.unwrap();
        // As a line put in the store by other means has: nothing.
        sqlx::query("delete from examples")
            .execute(&mut **c)
            .await
            .unwrap();
        let found = find(
            c,
            "I'll search the codebase for where the invoice is defined.",
        )
        .await
        .unwrap();
        assert_eq!(found.first().map(|f| &f.owner), Some(&Owner::Line(id)));
    }

    /// The character's keys, as the stand-in model writes their moments
    /// (`web/e2e/model-answers.json`), against kelve's bank of ordinary
    /// moments: praise and being told it's wrong are found, ordinary work
    /// isn't, and the bank holds no praise to keep "when praised" out.
    #[tokio::test]
    async fn the_bank_keeps_ordinary_work_from_the_characters_keys_and_never_praise() {
        let pool = kelve_store::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let c = &mut conn;
        let not = [
            "Thanks for the answer about the config.",
            "Can you explain how the cache works?",
            "Is there a mistake in the old parser code?",
        ];
        let keys = [
            (
                "when_praised",
                [
                    "Nice work, thank you.",
                    "That's perfect, exactly what I wanted.",
                    "Brilliant, well done on that refactor.",
                    "Great job, the page loads so much faster.",
                    "Lovely, that's really clean.",
                    "You nailed it, thanks a lot.",
                    "This is excellent work, cheers.",
                    "Spot on, that's just right.",
                    "Fantastic, the tests all pass now.",
                    "Really good fix, thank you so much.",
                ],
            ),
            (
                "when_wrong",
                [
                    "No, that's wrong: the total should include tax.",
                    "That isn't what I asked for.",
                    "You broke the login page.",
                    "This doesn't work, the build fails now.",
                    "Wrong file, the change belongs in the API.",
                    "You said the tests pass, but they don't.",
                    "That's not right, the date is still month first.",
                    "Nope, you misunderstood the request.",
                    "That fix made it worse.",
                    "You've got the order backwards.",
                ],
            ),
        ];
        for (key, fires) in keys {
            let mut examples: Vec<Example> =
                fires.iter().map(|t| said(Kind::Fires, "you", t)).collect();
            examples.extend(not.iter().map(|t| said(Kind::Not, "you", t)));
            keep(c, &Owner::Character(key.into()), &examples)
                .await
                .unwrap();
        }
        let key = |k: &str| Owner::Character(k.into());
        for (text, owner) in [
            ("thanks, that looks good", key("when_praised")),
            ("great, thank you! now add the export", key("when_praised")),
            ("No, that's not what I meant", key("when_wrong")),
            ("That broke the build.", key("when_wrong")),
        ] {
            let found = find(c, text).await.unwrap();
            assert_eq!(found.first().map(|f| &f.owner), Some(&owner), "{text}");
        }
        for text in [
            "Add a column for VAT to the export.",
            "Rename tmp to buffer in the scheduler, only that file.",
            "Can you explain the cache?",
        ] {
            assert!(find(c, text).await.unwrap().is_empty(), "{text}");
        }
        // Each of the bank's own moments, against the rest of the bank: none
        // is praise, and hardly any reads like either key.
        let bank = &crate::content::get().ordinary;
        let owners = examples::owners(c).await.unwrap();
        let mut found = Vec::new();
        for (i, o) in bank.iter().enumerate() {
            let rest: Vec<Vector> = ordinary()
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, v)| *v)
                .collect();
            let hit = matching::find(&matching::moment(&o.text), &owners, &rest);
            if !hit.is_empty() {
                found.push(o.text.as_str());
            }
        }
        assert!(found.len() * 100 <= bank.len(), "{found:?}");
    }
}
