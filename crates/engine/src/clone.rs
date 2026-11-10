//! Copies by cloning, for a check's runs: a folder made again elsewhere,
//! copy-on-write where the disk can (APFS clones a whole tree in one call;
//! on Linux, btrfs and XFS reflink each file), so a run's copy, its warm
//! build and its caches cost next to nothing in time or space. Where the
//! disk can't, a plain copy. Nothing is run.

use std::io;
use std::path::Path;

/// How a folder was made again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    /// Copy-on-write: no data copied.
    Cloned,
    /// Some or all of it copied plainly, as the disk can't clone.
    Copied,
}

/// Makes the folder `from` again at `to`, which mustn't exist yet: cloned
/// where the disk can, else copied. Links are kept as links, and files keep
/// their permissions.
pub fn tree(from: &Path, to: &Path) -> io::Result<Made> {
    if to.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} is there already", to.display()),
        ));
    }
    if whole(from, to) {
        return Ok(Made::Cloned);
    }
    let mut cloned = true;
    each(from, to, &mut cloned, true)?;
    Ok(if cloned { Made::Cloned } else { Made::Copied })
}

/// Clones the folder `from` to `to` only where the disk can: false, with
/// nothing left at `to`, where it can't. For a cache too big to copy.
pub fn tree_if_cloning(from: &Path, to: &Path) -> io::Result<bool> {
    if to.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} is there already", to.display()),
        ));
    }
    if whole(from, to) {
        return Ok(true);
    }
    let mut cloned = true;
    match each(from, to, &mut cloned, false) {
        Ok(()) if cloned => Ok(true),
        Ok(()) | Err(_) => {
            let _ = std::fs::remove_dir_all(to);
            Ok(false)
        }
    }
}

/// The whole tree in one call, where the system clones folders (macOS).
fn whole(from: &Path, to: &Path) -> bool {
    if !cfg!(target_os = "macos") || !from.is_dir() {
        return false;
    }
    match reflink_copy::reflink(from, to) {
        Ok(()) => true,
        Err(_) => {
            // Never half a clone.
            let _ = std::fs::remove_dir_all(to);
            false
        }
    }
}

/// File by file: each cloned, or, when `copy` allows and the disk can't
/// clone it, copied, which clears `cloned`. Without `copy`, stops at the
/// first file the disk can't clone.
fn each(from: &Path, to: &Path, cloned: &mut bool, copy: bool) -> io::Result<()> {
    std::fs::create_dir(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type()?;
        if kind.is_dir() {
            each(&src, &dst, cloned, copy)?;
        } else if kind.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(&src)?, &dst)?;
        } else if kind.is_file() {
            if reflink_copy::reflink(&src, &dst).is_err() {
                if !copy {
                    *cloned = false;
                    return Ok(());
                }
                let _ = std::fs::remove_file(&dst);
                std::fs::copy(&src, &dst)?;
                *cloned = false;
            } else if let Ok(meta) = std::fs::metadata(&src) {
                let _ = std::fs::set_permissions(&dst, meta.permissions());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::tests::folder;

    #[test]
    fn a_folder_is_made_again_whole_and_its_own() {
        let from = folder(&[
            ("src/lib.rs", "pub fn a() {}\n"),
            ("target/debug/deps/a.rlib", "built\n"),
            ("run.sh", "#!/bin/sh\n"),
        ]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(from.join("run.sh"), std::fs::Permissions::from_mode(0o755))
                .unwrap();
            std::os::unix::fs::symlink("src/lib.rs", from.join("link")).unwrap();
        }
        let to = from.with_extension("clone");
        let made = tree(&from, &to).unwrap();
        // On APFS, and on btrfs and XFS, a clone; elsewhere a copy.
        if cfg!(target_os = "macos") {
            assert_eq!(made, Made::Cloned);
        }
        assert_eq!(
            std::fs::read_to_string(to.join("target/debug/deps/a.rlib")).unwrap(),
            "built\n"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(to.join("run.sh"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o755);
            assert_eq!(
                std::fs::read_link(to.join("link")).unwrap(),
                Path::new("src/lib.rs")
            );
        }
        // A change in the clone never reaches what it was made from.
        std::fs::write(to.join("src/lib.rs"), "changed\n").unwrap();
        assert_eq!(
            std::fs::read_to_string(from.join("src/lib.rs")).unwrap(),
            "pub fn a() {}\n"
        );
        // Never over a folder that's there.
        assert!(tree(&from, &to).is_err());
        assert!(tree_if_cloning(&from, &to).is_err());
        // Only where the disk clones: then it's all there; else nothing is.
        let maybe = from.with_extension("maybe");
        if tree_if_cloning(&from, &maybe).unwrap() {
            assert!(maybe.join("src/lib.rs").is_file());
        } else {
            assert!(!maybe.exists());
        }
        // A file by file walk, as on Linux, makes the same tree.
        let walked = from.with_extension("walked");
        let mut cloned = true;
        each(&from, &walked, &mut cloned, true).unwrap();
        assert_eq!(
            std::fs::read_to_string(walked.join("src/lib.rs")).unwrap(),
            "pub fn a() {}\n"
        );
        for d in [&from, &to, &maybe, &walked] {
            std::fs::remove_dir_all(d).ok();
        }
    }
}
