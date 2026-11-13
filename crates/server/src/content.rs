//! The sandbox's content, built into kelve (`build.rs`): areas, tasks and
//! episodes, read once from the files built in, never from disk.

use std::sync::LazyLock;

use kelve_core::task::Content;

mod built {
    include!(concat!(env!("OUT_DIR"), "/content.rs"));
}

/// The content, read once. Content that doesn't read is a fault in this
/// build, which `cargo test` catches: kelve logs it and goes on with none.
pub fn get() -> &'static Content {
    static CONTENT: LazyLock<Content> = LazyLock::new(|| {
        Content::from_files(built::FILES.iter().copied()).unwrap_or_else(|e| {
            tracing::error!(error = %e, "kelve's content didn't read");
            Content::default()
        })
    });
    &CONTENT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_content_is_built_in_and_sound() {
        let c = get();
        assert!(c.task("a-late-fee").is_some());
        assert!(c.episode("the-same-table").is_some());
        assert!(
            !c.task("a-late-fee")
                .map_or("", |t| t.standard.as_str())
                .is_empty()
        );
        assert_eq!(c.problems(), Vec::<String>::new());
        assert!(!built::FILES.iter().any(|(p, _)| p.starts_with("tests/")));
    }
}
