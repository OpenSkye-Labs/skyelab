//! `browse_folder` and the path check of `add_project` (1.11): the same parsing, listing and hidden-folder rule as
//! the local Add project page (`skyelab_core::add_project`), on this machine's disk, bounded. Another device stays
//! inside this machine's roots: its home, its projects' folders and its bound folders, compared with links followed,
//! so a link pointing out (`~/escape -> /etc`) is neither listed nor added.

use std::path::{Component, Path, PathBuf};

use skyelab_core::add_project as paths;
use skyelab_protocol::{
    ErrorCode, FolderEntry, FolderListing, MAX_BROWSE_PATH, MAX_FOLDERS, RpcError,
};

fn bad(message: &str) -> RpcError {
    RpcError::new(ErrorCode::BadRequest, message)
}

fn missing() -> RpcError {
    RpcError::new(ErrorCode::NotFound, "no such folder on this machine")
}

fn outside() -> RpcError {
    RpcError::new(
        ErrorCode::NotPermitted,
        "that folder is outside what other devices may reach here: its home, its projects and its bound folders",
    )
}

/// The typed text, if it may be read as a path at all. `..` is refused as the local binding check does.
fn checked(path: &str) -> Result<&str, RpcError> {
    if path.len() > MAX_BROWSE_PATH || path.contains('\0') {
        return Err(bad("that path is too long"));
    }
    let path = path.trim();
    if Path::new(path)
        .components()
        .any(|c| c == Component::ParentDir)
    {
        return Err(bad("a path can't contain `..`"));
    }
    Ok(path)
}

/// `path`'s folder with links followed, if it is one.
fn real_dir(path: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(path).ok().filter(|d| d.is_dir())
}

/// The root `dir` (links followed) is in, if any.
fn root_of<'a>(roots: &'a [PathBuf], dir: &Path) -> Option<&'a Path> {
    roots
        .iter()
        .filter(|r| dir.starts_with(r))
        .max_by_key(|r| r.components().count())
        .map(PathBuf::as_path)
}

/// Each of `folders` canonicalized; those that don't exist are dropped. The disk root never counts.
pub(crate) fn roots(folders: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    folders
        .into_iter()
        .filter_map(|f| real_dir(&f))
        .filter(|f| f.parent().is_some())
        .collect()
}

/// The folders a typed path lists here: `~/code/ap` lists `~/code`'s subfolders matching `ap`.
pub(crate) fn browse(
    path: &str,
    home: Option<&Path>,
    roots: &[PathBuf],
) -> Result<FolderListing, RpcError> {
    let path = checked(path)?;
    let b = paths::parse(path, home).ok_or_else(|| bad("type a path that starts with ~ or /"))?;
    let dir = real_dir(&b.dir).ok_or_else(missing)?;
    root_of(roots, &dir).ok_or_else(outside)?;
    let typed = paths::typed_path(path, home)
        .and_then(|t| real_dir(&t))
        .filter(|t| root_of(roots, t).is_some());
    let b = paths::Browse { dir, ..b };
    let folders = paths::list(&b, MAX_FOLDERS)
        .into_iter()
        .filter_map(|f| {
            let real = real_dir(&f.path).filter(|r| root_of(roots, r).is_some())?;
            Some(FolderEntry {
                complete: paths::complete(&b, &f.name),
                path: real.display().to_string(),
                git: f.git.is_some(),
                branch: f.git.flatten(),
                name: f.name,
            })
        })
        .collect();
    Ok(FolderListing {
        dir: b.dir.display().to_string(),
        typed: typed.map(|t| t.display().to_string()),
        folders,
    })
}

/// The folder `add_project` names: a path starting with `~` or `/` to an existing folder, links followed, inside a
/// root and with no hidden folder (`.ssh`, `.config`) on the way down from it.
pub(crate) fn project_dir(
    path: &str,
    home: Option<&Path>,
    roots: &[PathBuf],
) -> Result<PathBuf, RpcError> {
    let path = checked(path)?;
    let typed =
        paths::typed_path(path, home).ok_or_else(|| bad("type a path that starts with ~ or /"))?;
    let dir = real_dir(&typed).ok_or_else(missing)?;
    let root = root_of(roots, &dir).ok_or_else(outside)?;
    let hidden = dir
        .strip_prefix(root)
        .is_ok_and(|rest| rest.iter().any(|c| c.to_string_lossy().starts_with('.')));
    if hidden {
        return Err(RpcError::new(
            ErrorCode::NotPermitted,
            "another device can't add a hidden folder here",
        ));
    }
    Ok(dir)
}
