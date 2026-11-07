//! What the person knows already, kept as `marks.md` in kelve's own folder:
//! which ideas aren't new to them, from "I know this" in a debrief, for their
//! agent as it explains one or looks into a decision. Theirs alone: it goes
//! only to their own agent, never into the project or anywhere else.

use std::path::PathBuf;

use kelve_core::spec;

use crate::error::{ApiError, ApiResult};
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

/// Keeps the ideas the person knows, each name with single spaces, on a line
/// of its own.
pub fn save(app: &Shared, known: Vec<String>) -> ApiResult<Vec<String>> {
    let known: Vec<String> = known
        .into_iter()
        .map(|n| n.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|n| !n.is_empty())
        .collect();
    let file = path(app);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(ApiError::internal)?;
    }
    std::fs::write(&file, spec::write(&known)).map_err(ApiError::internal)?;
    Ok(known)
}
