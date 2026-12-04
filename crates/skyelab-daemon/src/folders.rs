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

/// What another device may reach (1.11): `home`, each project's folder and each bound folder, canonicalized; those
/// that don't exist are dropped and the disk root never counts. A binding counts by its confirmed folder, never where
/// a moved link points now (a stale one isn't a root).
pub(crate) fn roots(
    home: Option<PathBuf>,
    projects: impl Iterator<Item = PathBuf>,
    accounts: &skyelab_core::AccountsConfig,
) -> Vec<PathBuf> {
    let bound = accounts
        .bindings
        .iter()
        .filter(|b| !b.is_stale())
        .filter_map(|b| b.resolved().map(Path::to_owned));
    home.into_iter()
        .chain(projects)
        .chain(bound)
        .filter_map(|f| real_dir(&f))
        .filter(|f| f.parent().is_some())
        .collect()
}

/// `path` resolved (links followed) and the root it is in. A path that doesn't resolve is `NotFound` only when its
/// nearest existing folder is inside a root: outside them, existing and missing answer alike, so nothing there can
/// be probed.
fn resolve<'a>(path: &Path, roots: &'a [PathBuf]) -> Result<(PathBuf, &'a Path), RpcError> {
    match real_dir(path) {
        Some(dir) => {
            let root = root_of(roots, &dir).ok_or_else(outside)?;
            Ok((dir, root))
        }
        None => {
            let near = path.ancestors().skip(1).find_map(real_dir);
            match near.and_then(|n| root_of(roots, &n)) {
                Some(_) => Err(missing()),
                None => Err(outside()),
            }
        }
    }
}

/// A hidden folder (`.ssh`, `.claude-work`) on the way down from `root` to `dir`.
fn hidden_below(root: &Path, dir: &Path) -> bool {
    dir.strip_prefix(root)
        .is_ok_and(|rest| rest.iter().any(|c| c.to_string_lossy().starts_with('.')))
}

fn hidden() -> RpcError {
    RpcError::new(
        ErrorCode::NotPermitted,
        "another device can't open a hidden folder here",
    )
}

/// The folders a typed path lists here: `~/code/ap` lists `~/code`'s subfolders matching `ap`. Hidden names show
/// only once typed (`~/.`), as on the local page, but nothing inside a hidden folder is listed.
pub(crate) fn browse(
    path: &str,
    home: Option<&Path>,
    roots: &[PathBuf],
) -> Result<FolderListing, RpcError> {
    let path = checked(path)?;
    let b = paths::parse(path, home).ok_or_else(|| bad("type a path that starts with ~ or /"))?;
    let (dir, root) = resolve(&b.dir, roots)?;
    if hidden_below(root, &dir) {
        return Err(hidden());
    }
    let reachable = |p: &Path| {
        real_dir(p).filter(|r| root_of(roots, r).is_some_and(|root| !hidden_below(root, r)))
    };
    let typed = paths::typed_path(path, home).and_then(|t| reachable(&t));
    let b = paths::Browse { dir, ..b };
    let folders = paths::list(&b, MAX_FOLDERS)
        .into_iter()
        .filter_map(|f| {
            let real = real_dir(&f.path).filter(|r| root_of(roots, r).is_some())?;
            // A worktree's `.git` may point anywhere: its branch is read only from inside a root.
            let git_inside = paths::git_dir(&real)
                .and_then(|g| std::fs::canonicalize(g).ok())
                .is_some_and(|g| root_of(roots, &g).is_some());
            Some(FolderEntry {
                complete: paths::complete(&b, &f.name),
                path: real.display().to_string(),
                git: f.git.is_some() && git_inside,
                branch: f.git.flatten().filter(|_| git_inside),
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
/// root, not home itself (that would put every unbound folder there on one account), and with no hidden folder on
/// the way down from its root.
pub(crate) fn project_dir(
    path: &str,
    home: Option<&Path>,
    roots: &[PathBuf],
) -> Result<PathBuf, RpcError> {
    let path = checked(path)?;
    let typed =
        paths::typed_path(path, home).ok_or_else(|| bad("type a path that starts with ~ or /"))?;
    let (dir, root) = resolve(&typed, roots)?;
    if home.and_then(real_dir).is_some_and(|h| h == dir) {
        return Err(RpcError::new(
            ErrorCode::NotPermitted,
            "another device can't add the home folder itself: pick a folder in it",
        ));
    }
    if hidden_below(root, &dir) {
        return Err(hidden());
    }
    Ok(dir)
}

/// The local account id `published` names, as this machine's resources publish ids (1.9): an email-shaped id goes
/// out keyed and maps back here. A raw email-shaped id never came from them, so it is refused.
pub(crate) fn local_account(
    config: &skyelab_core::AccountsConfig,
    secret: Option<&str>,
    published: &str,
) -> Result<String, RpcError> {
    use skyelab_core::published_id::{account_by_published_id, is_private};
    let found = secret.and_then(|s| account_by_published_id(&config.accounts, published, s));
    match found {
        Some(a) => Ok(a.id.clone()),
        None if is_private(published) => Err(bad("there is no such account on this machine")),
        // Unknown ids are refused by the app's binding rule, against accounts.toml as it writes it.
        None => Ok(published.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::local_account;
    use skyelab_core::published_id::published_id;
    use skyelab_core::{Account, AccountsConfig, Provider};

    fn account(id: &str) -> Account {
        Account {
            id: id.into(),
            label: id.into(),
            provider: Provider::Claude,
            config_dir: "/c".into(),
            gh_config_dir: None,
            ssh_agent: false,
        }
    }

    #[test]
    fn a_published_id_maps_back_and_a_raw_email_is_refused() {
        let secret = "secret-one-secret-one-secret-one";
        let config = AccountsConfig {
            accounts: vec![account("work"), account("me@example.com")],
            ..AccountsConfig::default()
        };
        let keyed = published_id("me@example.com", secret);
        assert_eq!(
            local_account(&config, Some(secret), &keyed).expect("maps"),
            "me@example.com"
        );
        assert_eq!(
            local_account(&config, Some(secret), "work").expect("plain"),
            "work"
        );
        assert!(local_account(&config, Some(secret), "me@example.com").is_err());
        // No secret: nothing keyed was published, so the keyed id names nothing here (the app refuses it).
        assert_eq!(local_account(&config, None, &keyed).expect("passes"), keyed);
    }
}
