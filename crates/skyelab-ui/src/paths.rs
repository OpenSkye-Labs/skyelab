//! How a path reads in a row: relative to the thread's folder, or with `~` for home.

use std::path::Path;

/// A file a tool touches as a row shows it: relative to the thread's folder `root` when inside it, `/`-separated,
/// else [`short_path`]. Names compare one by one: macOS's `/private/tmp` counts as `/tmp`, and on Windows either slash,
/// a `\\?\` prefix and any letter case match. A path with `..` is never shown relative: it may climb out.
pub fn folder_path(path: &str, root: Option<&Path>, home: Option<&Path>) -> String {
    let root = root.map(Path::to_string_lossy);
    folder_path_on(path, root.as_deref(), home, cfg!(windows))
}

/// [`folder_path`] by Windows (`windows`) or Unix path rules, so both are tested on every OS.
pub(crate) fn folder_path_on(
    path: &str,
    root: Option<&str>,
    home: Option<&Path>,
    windows: bool,
) -> String {
    let same = |a: &String, b: &String| {
        if windows {
            a.eq_ignore_ascii_case(b)
        } else {
            a == b
        }
    };
    let rest = path_names(path, windows)
        .filter(|names| !names.iter().any(|n| n == ".."))
        .and_then(|names| {
            let root = path_names(root?, windows)?;
            let inside =
                names.len() > root.len() && names.iter().zip(&root).all(|(a, b)| same(a, b));
            inside.then(|| names[root.len()..].join("/"))
        });
    rest.unwrap_or_else(|| short_path(Path::new(path), home))
}

/// An absolute path's names, its root first (`/`, `C:`, `\\server\share`), with `.` and macOS's leading `private`
/// dropped; `None` for a relative one. Windows: either slash, and no `\\?\` or `\\?\UNC\` prefix.
fn path_names(path: &str, windows: bool) -> Option<Vec<String>> {
    let sep = if windows { '\\' } else { '/' };
    let path = if windows {
        let p = path.replace('/', "\\");
        match (p.strip_prefix(r"\\?\UNC\"), p.strip_prefix(r"\\?\")) {
            (Some(unc), _) => format!(r"\\{unc}"),
            (None, Some(local)) => local.to_owned(),
            (None, None) => p,
        }
    } else {
        path.to_owned()
    };
    let (root, rest) = if let Some(unc) = path.strip_prefix(r"\\").filter(|_| windows) {
        let mut parts = unc.splitn(3, '\\');
        let (server, share) = (parts.next()?, parts.next()?);
        (
            format!(r"\\{server}\{share}"),
            parts.next().unwrap_or_default(),
        )
    } else if windows && path.as_bytes().get(1) == Some(&b':') {
        // `C:x` (no slash after the drive) is relative to that drive's current folder.
        let rest = path[2..].strip_prefix('\\')?;
        (path[..2].to_ascii_uppercase(), rest)
    } else {
        (sep.to_string(), path.strip_prefix(sep)?)
    };
    let mut names: Vec<String> = rest
        .split(sep)
        .filter(|n| !n.is_empty() && *n != ".")
        .map(str::to_owned)
        .collect();
    if root.len() == 1 && names.first().is_some_and(|n| n == "private") {
        names.remove(0);
    }
    Some(std::iter::once(root).chain(names).collect())
}

/// `path` with the home folder written `~`, for display only.
pub fn short_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}
