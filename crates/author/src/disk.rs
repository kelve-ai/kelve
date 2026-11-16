//! `content/` as it is on disk: finding it, reading every file, and finding
//! the line a JSON pointer points at, so an editor can jump to it.

use kelve_core::task::{Content, ContentError, Task, in_file, pointer_lines, read_file};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The content folder and every file in it, by its path within it.
#[derive(Debug)]
pub struct Disk {
    pub root: PathBuf,
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Disk {
    /// Finds `content/`: the folder given, or the nearest one above the
    /// working folder, or the one this tool was built beside.
    pub fn find(given: Option<&Path>) -> Result<PathBuf, String> {
        if let Some(p) = given {
            return if p.join("sandbox.json").is_file() {
                Ok(p.to_path_buf())
            } else {
                Err(format!(
                    "{} has no sandbox.json. Give --content the content/ folder of kelve's repository.",
                    p.display()
                ))
            };
        }
        if let Ok(mut here) = std::env::current_dir() {
            loop {
                let c = here.join("content");
                if c.join("sandbox.json").is_file() {
                    return Ok(c);
                }
                if !here.pop() {
                    break;
                }
            }
        }
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        if built.join("sandbox.json").is_file() {
            return Ok(built);
        }
        Err("There's no content/ folder here or above. Run kelve-author inside kelve's repository, or give --content.".to_string())
    }

    /// Reads every file under the content folder.
    pub fn read(root: PathBuf) -> Result<Disk, String> {
        let mut files = BTreeMap::new();
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            let entries = std::fs::read_dir(&dir)
                .map_err(|e| format!("Couldn't read {}: {e}.", dir.display()))?;
            for entry in entries {
                let path = entry
                    .map_err(|e| format!("Couldn't read {}: {e}.", dir.display()))?
                    .path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let rel = path
                    .strip_prefix(&root)
                    .map_err(|_| format!("{} is outside content/.", path.display()))?
                    .to_string_lossy()
                    .replace('\\', "/");
                if rel.ends_with(".DS_Store") {
                    continue;
                }
                let bytes = std::fs::read(&path)
                    .map_err(|e| format!("Couldn't read {}: {e}.", path.display()))?;
                files.insert(rel, bytes);
            }
        }
        Ok(Disk { root, files })
    }

    /// The content, read as kelve reads it.
    pub fn content(&self) -> Result<Content, ContentError> {
        Content::from_files(self.files.iter().map(|(p, b)| (p.as_str(), b.as_slice())))
    }

    /// A file's text, if it's there.
    pub fn text(&self, file: &str) -> Option<&str> {
        self.files
            .get(file)
            .and_then(|b| std::str::from_utf8(b).ok())
    }

    /// A path within content/ as people see it: from the repository.
    pub fn shown(&self, file: &str) -> String {
        format!("content/{file}")
    }

    /// A task as its file has it, by the file's path within content/.
    pub fn task(&self, file: &str) -> Option<Task> {
        let parts: Vec<&str> = file.strip_prefix("tasks/")?.split('/').collect();
        let (name, folder) = parts.split_last()?;
        let folder: Vec<String> = folder.iter().map(|f| f.to_string()).collect();
        let f = read_file(self.text(file)?).file?;
        Some(f.task(name.trim_end_matches(".json"), name, &folder))
    }

    /// Where a problem kelve found in a task, by the task's own shape, is
    /// in its file (`core::task::in_file`); anywhere else, where it is.
    pub fn in_file(&self, file: &str, pointer: &str) -> String {
        match self.task(file) {
            Some(t) => in_file(pointer, &t),
            None => pointer.to_string(),
        }
    }

    /// The line a pointer points at in a JSON file, if it can be found.
    pub fn line(&self, file: &str, pointer: &str) -> Option<u32> {
        if !file.ends_with(".json") {
            return None;
        }
        let lines = pointer_lines(self.text(file)?);
        // The pointer itself, or the nearest of its parents that's there.
        let mut p = pointer.to_string();
        loop {
            if let Some(n) = lines.get(&p) {
                return Some(*n);
            }
            let i = p.rfind('/')?;
            p.truncate(i);
        }
    }
}
