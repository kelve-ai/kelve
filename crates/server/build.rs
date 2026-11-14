//! Builds `content/` into kelve: every area and task file and the
//! character's, listed
//! here and included by `server::content`, so kelve reads its content from
//! itself and never from disk. Its own tests (`content/tests/`) stay out.

use std::path::{Path, PathBuf};

fn files(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for path in entries {
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if rel == "tests" || rel.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            files(&path, root, out);
        } else if rel.ends_with(".json") || rel.ends_with(".flow") {
            out.push((rel, path));
        }
    }
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let root = manifest.join("../../content");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut found = Vec::new();
    files(&root, &root, &mut found);
    let mut code = String::from(
        "/// Every file in `content/`, by its path there.\npub static FILES: &[(&str, &[u8])] = &[\n",
    );
    for (rel, path) in &found {
        let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
        code.push_str(&format!(
            "    ({rel:?}, include_bytes!({:?})),\n",
            abs.display().to_string()
        ));
    }
    code.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default()).join("content.rs");
    if let Err(e) = std::fs::write(&out, code) {
        panic!("couldn't write {}: {e}", out.display());
    }
}
