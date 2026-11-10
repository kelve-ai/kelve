//! What the person knows already, kept as `marks.md` in kelve's own folder:
//! which ideas aren't new to them, from "I know this" in a debrief of the
//! loop before round two, for their agent as it explains one or looks into a
//! decision. Nothing marks one now. Theirs alone: it goes only to their own
//! agent, never into the project or anywhere else.

use std::path::PathBuf;

use kelve_core::spec;

use crate::state::Shared;

/// The file's name, in kelve's own folder.
const FILE: &str = "marks.md";

/// Where it's kept.
pub fn path(app: &Shared) -> PathBuf {
    app.config.data.join(FILE)
}

/// The ideas the person knows, by name: none, with nothing kept yet.
pub fn read(app: &Shared) -> Vec<String> {
    std::fs::read_to_string(path(app))
        .map(|text| spec::parse(&text))
        .unwrap_or_default()
}
