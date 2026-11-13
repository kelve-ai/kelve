//! `content/` as it is on disk: finding it, reading every file, and finding
//! the line a JSON pointer points at, so an editor can jump to it.

use kelve_core::task::{Content, ContentError};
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
            return if p.join("areas.json").is_file() {
                Ok(p.to_path_buf())
            } else {
                Err(format!(
                    "{} has no areas.json. Give --content the content/ folder of kelve's repository.",
                    p.display()
                ))
            };
        }
        if let Ok(mut here) = std::env::current_dir() {
            loop {
                let c = here.join("content");
                if c.join("areas.json").is_file() {
                    return Ok(c);
                }
                if !here.pop() {
                    break;
                }
            }
        }
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        if built.join("areas.json").is_file() {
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

/// Every value in a JSON text, by its JSON pointer, and the line it starts
/// on (from 1). Text that isn't JSON gives what was read before it.
pub fn pointer_lines(text: &str) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    let mut s = Scan {
        b: text.as_bytes(),
        i: 0,
        line: 1,
    };
    s.value(String::new(), &mut out, 0);
    out
}

struct Scan<'a> {
    b: &'a [u8],
    i: usize,
    line: u32,
}

impl Scan<'_> {
    fn space(&mut self) {
        while let Some(&c) = self.b.get(self.i) {
            match c {
                b'\n' => {
                    self.line += 1;
                    self.i += 1;
                }
                b' ' | b'\t' | b'\r' => self.i += 1,
                _ => break,
            }
        }
    }

    fn string(&mut self) -> String {
        // At the opening quote.
        self.i += 1;
        let start = self.i;
        while let Some(&c) = self.b.get(self.i) {
            match c {
                b'\\' => self.i += 2,
                b'"' => break,
                b'\n' => {
                    self.line += 1;
                    self.i += 1;
                }
                _ => self.i += 1,
            }
        }
        let raw = &self.b[start..self.i.min(self.b.len())];
        self.i += 1;
        serde_json::from_slice::<String>(&[b"\"", raw, b"\""].concat())
            .unwrap_or_else(|_| String::from_utf8_lossy(raw).into_owned())
    }

    fn value(&mut self, at: String, out: &mut BTreeMap<String, u32>, depth: u32) {
        self.space();
        if depth > 256 {
            return;
        }
        out.entry(at.clone()).or_insert(self.line);
        match self.b.get(self.i) {
            Some(b'{') => {
                self.i += 1;
                loop {
                    self.space();
                    match self.b.get(self.i) {
                        Some(b'"') => {
                            let line = self.line;
                            let key = self.string();
                            let here = format!("{at}/{}", kelve_core::task::pointer_key(&key));
                            out.insert(here.clone(), line);
                            self.space();
                            if self.b.get(self.i) == Some(&b':') {
                                self.i += 1;
                            }
                            self.value(here, out, depth + 1);
                            // The key's line, not its value's.
                            self.space();
                            if self.b.get(self.i) == Some(&b',') {
                                self.i += 1;
                            }
                        }
                        Some(b'}') => {
                            self.i += 1;
                            return;
                        }
                        _ => return,
                    }
                }
            }
            Some(b'[') => {
                self.i += 1;
                let mut n = 0;
                loop {
                    self.space();
                    match self.b.get(self.i) {
                        Some(b']') => {
                            self.i += 1;
                            return;
                        }
                        Some(_) => {
                            self.value(format!("{at}/{n}"), out, depth + 1);
                            n += 1;
                            self.space();
                            if self.b.get(self.i) == Some(&b',') {
                                self.i += 1;
                            }
                        }
                        None => return,
                    }
                }
            }
            Some(b'"') => {
                self.string();
            }
            Some(_) => {
                while let Some(&c) = self.b.get(self.i) {
                    if matches!(c, b',' | b'}' | b']' | b' ' | b'\n' | b'\t' | b'\r') {
                        break;
                    }
                    self.i += 1;
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pointer_finds_its_line() {
        let text = "{\n  \"a\": [\n    1,\n    {\n      \"b/c\": \"x\\\"\\ny\"\n    }\n  ],\n  \"d\": true\n}\n";
        let lines = pointer_lines(text);
        assert_eq!(lines[""], 1);
        assert_eq!(lines["/a"], 2);
        assert_eq!(lines["/a/0"], 3);
        assert_eq!(lines["/a/1"], 4);
        assert_eq!(lines["/a/1/b~1c"], 5);
        assert_eq!(lines["/d"], 8);
    }

    #[test]
    fn text_that_isnt_json_reads_without_panicking() {
        for t in ["", "{", "[", "{\"a\":", "\"", "[1,", "}", "{\"a\" 1}", "\\"] {
            let _ = pointer_lines(t);
        }
    }
}
