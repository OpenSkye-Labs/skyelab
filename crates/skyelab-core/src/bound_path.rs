//! How a bound folder's path is checked and resolved.

use anyhow::{Context as _, Result, bail};
use std::path::{Path, PathBuf};

/// Resolves symlinks in the part of `p` that exists and re-appends the rest, so a folder
/// that doesn't exist yet compares like one that does. `None` when `..` follows a missing
/// folder, or when an entry exists but can't be resolved (a broken symlink): that is not "missing".
pub(crate) fn canonical(p: &Path) -> Option<PathBuf> {
    let mut missing = Vec::new();
    let mut cur = p;
    let rejoin = |base: PathBuf, missing: &[&std::ffi::OsStr]| {
        missing.iter().rev().fold(base, |acc, name| acc.join(name))
    };
    loop {
        if let Ok(real) = std::fs::canonicalize(cur) {
            return Some(rejoin(real, &missing));
        }
        // Some Windows volumes can't canonicalize a real folder, so only a link counts as broken.
        if std::fs::symlink_metadata(cur).is_ok_and(|m| m.file_type().is_symlink()) {
            return None;
        }
        let Some(name) = cur.file_name() else {
            // A root that can't be canonicalized (an unplugged Windows drive) is kept as written.
            let root = cur.is_absolute() && !cur.ends_with("..");
            return root.then(|| rejoin(cur.to_path_buf(), &missing));
        };
        missing.push(name);
        cur = cur.parent()?;
    }
}

/// The canonical folder a binding covers. An empty path is a prefix of every folder, and a
/// relative one resolves against the app's cwd, so both are refused.
pub(crate) fn binding_root(p: &Path) -> Result<PathBuf> {
    check_bound_path(p)?;
    canonical(p).with_context(|| format!("can't resolve {}", p.display()))
}

pub(crate) fn check_bound_path(p: &Path) -> Result<()> {
    if !p.is_absolute() || p.components().any(|c| c == std::path::Component::ParentDir) {
        bail!(
            "bound folder must be an absolute path without '..', got '{}'",
            p.display()
        );
    }
    Ok(())
}
