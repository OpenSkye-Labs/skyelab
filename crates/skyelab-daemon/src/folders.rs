//! `browse_folder` and the path check of `add_project` (1.11): the same parsing and listing as the local Add project
//! page (`skyelab_core::add_project`), on this machine's disk, bounded. Another device stays inside this machine's
//! roots (home, its projects' folders, its bound folders) and out of hidden and denied folders, all compared with
//! links followed, so a link pointing out (`~/escape -> /etc`, `~/x -> ~/.ssh`) is neither listed nor added.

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

/// What another device may reach (1.11): `roots` are home, each project's folder and each bound folder; `denied` are
/// folders it never reaches inside them, whose contents would let it act as this machine's owner.
pub(crate) struct Reach {
    roots: Vec<PathBuf>,
    denied: Vec<PathBuf>,
    home: Option<PathBuf>,
}

/// `p` with links followed as far as it exists: its nearest existing ancestor canonicalized, the missing rest
/// joined back (an account dir before its first login, under a linked parent, still matches).
fn real_or_as_is(p: PathBuf) -> PathBuf {
    p.ancestors()
        .find_map(|a| {
            let real = std::fs::canonicalize(a).ok()?;
            let rest = p.strip_prefix(a).ok()?;
            Some(match rest.as_os_str().is_empty() {
                true => real,
                false => real.join(rest),
            })
        })
        .unwrap_or_else(|| p.clone())
}

/// `path` is `base` or inside it. Case-insensitive where the file system usually is (macOS, Windows), so a folder
/// that doesn't exist yet can't be reached by another spelling of it.
fn under(path: &Path, base: &Path) -> bool {
    if !cfg!(any(target_os = "macos", windows)) {
        return path.starts_with(base);
    }
    let lower = |p: &Path| -> Vec<String> {
        p.components()
            .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
            .collect()
    };
    lower(path).starts_with(&lower(base))
}

impl Reach {
    /// Roots that don't exist are dropped and the disk root never counts. A binding counts by its confirmed folder,
    /// never where a moved link points now (a stale one isn't a root). Denied: SkyeLab's own config, data and cache
    /// dirs (release and debug), every account's config and gh dirs, and the platform app-data trees in home.
    pub(crate) fn new(
        home: Option<PathBuf>,
        projects: impl Iterator<Item = PathBuf>,
        accounts: &skyelab_core::AccountsConfig,
    ) -> Self {
        // Home with links followed first: everything denied under it is compared that way.
        let home = home.map(real_or_as_is);
        let bound = accounts
            .bindings
            .iter()
            .filter(|b| !b.is_stale())
            .filter_map(|b| b.resolved().map(Path::to_owned));
        let roots = home
            .iter()
            .cloned()
            .chain(projects)
            .chain(bound)
            .filter_map(|f| real_dir(&f))
            .filter(|f| f.parent().is_some())
            .collect();
        let app_data = home
            .iter()
            .flat_map(|h| ["Library", "AppData", ".config", ".local", ".cache"].map(|t| h.join(t)));
        let skyelab = [
            dirs::config_dir(),
            dirs::data_dir(),
            dirs::data_local_dir(),
            dirs::cache_dir(),
        ]
        .into_iter()
        .flatten()
        .flat_map(|base| ["skyelab", "skyelab-dev"].map(|app| base.join(app)));
        let account_dirs = accounts
            .accounts
            .iter()
            .flat_map(|a| std::iter::once(a.config_dir.clone()).chain(a.gh_config_dir.clone()));
        let denied = app_data
            .chain(skyelab)
            .chain(account_dirs)
            .map(real_or_as_is)
            .collect();
        Self {
            roots,
            denied,
            home: home.filter(|h| h.is_dir()),
        }
    }

    /// The root `dir` (links followed) is in, if any.
    fn root_of(&self, dir: &Path) -> Option<&Path> {
        root_of(&self.roots, dir)
    }

    /// Inside a hidden folder below `root`, or inside a denied folder.
    fn private(&self, root: &Path, dir: &Path) -> bool {
        hidden_below(root, dir) || self.denied.iter().any(|d| under(dir, d))
    }

    /// A git dir that may be read: inside a root, not denied, and with no hidden folder on the way down from the root
    /// except `.git` itself (`~/x/.git/worktrees/w` is fine, `~/x/.git/.private` and `~/.repo/.git` are not).
    fn git_reachable(&self, gitdir: &Path) -> bool {
        let Some(root) = self.root_of(gitdir) else {
            return false;
        };
        let hidden = gitdir.strip_prefix(root).is_ok_and(|rest| {
            rest.iter()
                .any(|c| c != ".git" && c.to_string_lossy().starts_with('.'))
        });
        !hidden && !self.denied.iter().any(|d| under(gitdir, d))
    }

    /// Inside a root, and not private.
    fn reachable(&self, dir: &Path) -> bool {
        self.root_of(dir)
            .is_some_and(|root| !self.private(root, dir))
    }

    /// May be added as a project: reachable, not home, and not holding a denied folder (adding it would reach that).
    fn addable(&self, dir: &Path) -> Result<(), RpcError> {
        if self.home.as_deref() == Some(dir) {
            return Err(RpcError::new(
                ErrorCode::NotPermitted,
                "another device can't add the home folder itself: pick a folder in it",
            ));
        }
        if self.denied.iter().any(|d| under(d, dir)) {
            return Err(private());
        }
        Ok(())
    }

    /// `path` resolved (links followed). Outside the roots it is `NotPermitted`, and so is anything in a hidden or
    /// denied folder, whether it exists or not, so nothing there can be probed. A missing folder that would be
    /// reachable is `NotFound`.
    fn resolve(&self, path: &Path) -> Result<PathBuf, RpcError> {
        let (dir, found) = match real_dir(path) {
            Some(dir) => (dir, true),
            // In the roots' form: the existing part canonicalized (`\\?\C:\` on Windows, real case on macOS).
            None => (real_or_as_is(follow(path)), false),
        };
        let root = self.root_of(&dir).ok_or_else(outside)?;
        if self.private(root, &dir) {
            return Err(private());
        }
        found.then_some(dir).ok_or_else(missing)
    }
}

impl Reach {
    /// A thread's or project's folder (1.12), links followed: reachable as `browse_folder` would reach it, or the
    /// thread's own SkyeLab worktree (`own_worktree`): `<project>/.skyelab/worktrees/<name>` (hidden in its project), or
    /// in this machine's data dir. Nothing else is read.
    pub(crate) fn folder(&self, path: &Path, own_worktree: bool) -> Result<PathBuf, RpcError> {
        let dir = real_dir(path).ok_or_else(missing)?;
        let own = |dir: &Path| is_worktree(dir) || self.project_worktree(dir);
        if own_worktree && own(&dir) && !self.denied.iter().any(|d| d.starts_with(&dir)) {
            return Ok(dir);
        }
        match self.root_of(&dir) {
            None => Err(outside()),
            Some(root) if self.private(root, &dir) => Err(private()),
            Some(_) => Ok(dir),
        }
    }

    /// `<folder>/.skyelab/worktrees/<name>` of a reachable folder: where the app makes a thread's worktree.
    fn project_worktree(&self, dir: &Path) -> bool {
        let project = dir
            .parent()
            .and_then(|w| up(w, "worktrees"))
            .and_then(|s| up(s, ".skyelab"));
        project.is_some_and(|p| self.reachable(p))
    }

    /// `full` (links followed) below a checked `folder` is off limits: a hidden part on the way, or inside a denied
    /// folder that `folder` itself isn't in.
    pub(crate) fn private_below(&self, folder: &Path, full: &Path) -> bool {
        hidden_below(folder, full)
            || (self.denied.iter()).any(|d| full.starts_with(d) && !folder.starts_with(d))
    }
}

/// `p`'s parent when `p` is named `name`.
fn up<'a>(p: &'a Path, name: &str) -> Option<&'a Path> {
    (p.file_name()? == name).then(|| p.parent()).flatten()
}

/// Inside SkyeLab's worktrees folder (`skyelab_git`'s, release or debug), where a thread's own worktree lives.
fn is_worktree(dir: &Path) -> bool {
    let Some(data) = dirs::data_dir() else {
        return false;
    };
    ["skyelab", "skyelab-dev"]
        .map(|app| real_or_as_is(data.join(app).join("worktrees")))
        .iter()
        .any(|w| dir.starts_with(w) && dir != w)
}

/// `path` with every link on it followed, even one whose target is missing (`canonicalize` gives up there), so a
/// dangling link into a hidden or denied folder counts as being there. The missing rest stays as typed. At most 40
/// links, as the OS allows.
fn follow(path: &Path) -> PathBuf {
    use std::collections::VecDeque;
    let parts = |p: &Path| -> VecDeque<std::ffi::OsString> {
        p.components().map(|c| c.as_os_str().to_owned()).collect()
    };
    let mut todo = parts(path);
    let (mut cur, mut hops) = (PathBuf::new(), 0);
    while let Some(part) = todo.pop_front() {
        if part == ".." {
            cur.pop();
            continue;
        }
        let next = cur.join(&part);
        match std::fs::read_link(&next) {
            Ok(target) if hops < 40 => {
                hops += 1;
                let mut again = parts(&cur.join(target)); // an absolute target replaces `cur`
                again.extend(todo.drain(..));
                todo = again;
                cur = PathBuf::new();
            }
            _ => cur = next,
        }
    }
    cur
}

/// The branch `gitdir`'s HEAD names, read from that already checked folder and nowhere else: `None` when HEAD is
/// detached, unreadable, or not a regular file. A symlinked HEAD (legacy, rare) isn't followed: it could point into
/// a hidden repo. What is checked is the opened handle itself, so a link swapped in after a check can't be read.
fn head_branch(gitdir: &Path) -> Option<String> {
    use std::io::Read as _;
    let file = open_head(&gitdir.join("HEAD"))?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    file.take(64 * 1024).read_to_string(&mut text).ok()?;
    text.trim()
        .strip_prefix("ref: refs/heads/")
        .map(str::to_owned)
}

/// Opens `head` without following a link at its last component, and without blocking on a FIFO.
#[cfg(unix)]
pub(crate) fn open_head(head: &Path) -> Option<std::fs::File> {
    use rustix::fs::OFlags;
    use std::os::unix::fs::OpenOptionsExt as _;
    let flags = (OFlags::NOFOLLOW | OFlags::NONBLOCK).bits();
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(i32::try_from(flags).ok()?)
        .open(head)
        .ok()
}

/// No `O_NOFOLLOW` here: a link at HEAD is refused before opening.
#[cfg(not(unix))]
pub(crate) fn open_head(head: &Path) -> Option<std::fs::File> {
    std::fs::symlink_metadata(head)
        .ok()
        .filter(|m| m.is_file())?;
    std::fs::File::open(head).ok()
}

/// A hidden folder (`.ssh`, `.claude-work`) on the way down from `root` to `dir`.
fn hidden_below(root: &Path, dir: &Path) -> bool {
    dir.strip_prefix(root)
        .is_ok_and(|rest| rest.iter().any(|c| c.to_string_lossy().starts_with('.')))
}

pub(crate) fn private() -> RpcError {
    RpcError::new(
        ErrorCode::NotPermitted,
        "another device can't reach that folder here: it is hidden, or holds this machine's own settings or accounts",
    )
}

/// The folders a typed path lists here: `~/code/ap` lists `~/code`'s subfolders matching `ap`. Nothing hidden or
/// denied is ever listed or offered, whatever is typed and wherever a link points.
pub(crate) fn browse(
    path: &str,
    home: Option<&Path>,
    reach: &Reach,
) -> Result<FolderListing, RpcError> {
    let path = checked(path)?;
    let b = paths::parse(path, home).ok_or_else(|| bad("type a path that starts with ~ or /"))?;
    let dir = reach.resolve(&b.dir)?;
    let typed = paths::typed_path(path, home)
        .and_then(|t| real_dir(&t))
        .filter(|t| reach.reachable(t) && reach.addable(t).is_ok());
    let b = paths::Browse { dir, ..b };
    let folders = paths::list_without_git(&b, MAX_FOLDERS)
        .into_iter()
        .filter_map(|f| {
            let real = real_dir(&f.path).filter(|r| reach.reachable(r))?;
            // A worktree's `.git` may point anywhere: HEAD is read only once its git dir is checked.
            let git = paths::git_dir(&real)
                .and_then(|g| std::fs::canonicalize(g).ok())
                .filter(|g| reach.git_reachable(g))
                .map(|g| head_branch(&g));
            Some(FolderEntry {
                complete: paths::complete(&b, &f.name),
                path: real.display().to_string(),
                git: git.is_some(),
                branch: git.flatten(),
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

/// The folder `add_project` names: a path starting with `~` or `/` to an existing, reachable folder, links followed,
/// that isn't home and holds nothing denied.
pub(crate) fn project_dir(
    path: &str,
    home: Option<&Path>,
    reach: &Reach,
) -> Result<PathBuf, RpcError> {
    let path = checked(path)?;
    let typed =
        paths::typed_path(path, home).ok_or_else(|| bad("type a path that starts with ~ or /"))?;
    let dir = reach.resolve(&typed)?;
    reach.addable(&dir)?;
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
    use super::{Reach, follow, real_or_as_is};
    use skyelab_core::published_id::published_id;
    use skyelab_core::{Account, AccountsConfig, Provider};
    use skyelab_protocol::ErrorCode;
    use std::path::Path;

    fn reach(home: &Path) -> Reach {
        Reach::new(
            Some(home.to_owned()),
            std::iter::empty(),
            &AccountsConfig::default(),
        )
    }

    fn code(r: Result<std::path::PathBuf, skyelab_protocol::RpcError>) -> Option<ErrorCode> {
        r.err().map(|e| e.code)
    }

    /// A missing folder is compared in the same form as the roots: on Windows `canonicalize` gives `\\?\C:\...`, on
    /// macOS the real case of each name. A path rebuilt only from what was typed matched neither, and a missing
    /// folder inside home answered NotPermitted (outside) instead of NotFound.
    #[test]
    fn a_missing_folder_is_compared_in_the_roots_form() {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        std::fs::create_dir_all(home.join("projects")).expect("mkdir");
        let reach = reach(&home);
        let canonical = std::fs::canonicalize(&home).expect("canon");
        assert!(real_or_as_is(follow(&home.join("nope"))).starts_with(&canonical));
        assert_eq!(
            code(reach.resolve(&home.join("nope"))),
            Some(ErrorCode::NotFound)
        );
        assert_eq!(code(reach.resolve(&home.join("projects"))), None);
        // The same home spelled in other case. Only where every folder on its path ignores case, so the spelling
        // resolves back to home: then a missing folder in it is found as missing, not outside.
        let shouted = std::path::PathBuf::from(canonical.display().to_string().to_uppercase());
        if std::fs::canonicalize(&shouted).ok().as_ref() == Some(&canonical) {
            assert_eq!(
                code(reach.resolve(&shouted.join("NOPE"))),
                Some(ErrorCode::NotFound),
                "CASE"
            );
        }
    }

    /// A home that itself sits under an `AppData` folder (Windows temp dirs do) stays reachable: the deny list's
    /// app-data trees are the ones in that home, not above it.
    #[test]
    fn a_home_under_an_appdata_folder_is_still_reachable() {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("AppData/Local/Temp/x/home");
        std::fs::create_dir_all(home.join("projects")).expect("mkdir");
        std::fs::create_dir_all(home.join("AppData")).expect("mkdir");
        let reach = reach(&home);
        assert_eq!(code(reach.resolve(&home.join("projects"))), None);
        assert_eq!(
            code(reach.resolve(&home.join("nope"))),
            Some(ErrorCode::NotFound)
        );
        assert_eq!(
            code(reach.resolve(&home.join("AppData"))),
            Some(ErrorCode::NotPermitted)
        );
        assert_eq!(
            code(reach.resolve(&home.join("AppData/missing"))),
            Some(ErrorCode::NotPermitted)
        );
    }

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
