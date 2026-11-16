//! kelve's engine: reading the person's agent's own transcript of a
//! session, where the agent keeps one kelve can read (`transcript`), and
//! the scripts a project names, for reading the commands that run them
//! (`scripts`). It runs nothing from what it reads. Every secret is
//! stripped as it's read.

pub mod scripts;
pub mod transcript;

#[cfg(test)]
pub(crate) mod tests {
    #![allow(clippy::expect_used)]
    use std::path::PathBuf;

    /// A fresh folder holding these files, for a test.
    pub fn folder(files: &[(&str, &str)]) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("kelve-engine-{}", uuid::Uuid::now_v7().simple()));
        for (rel, text) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
            std::fs::write(path, text).expect("written");
        }
        std::fs::create_dir_all(&root).expect("made");
        std::fs::canonicalize(root).expect("a real path")
    }
}
