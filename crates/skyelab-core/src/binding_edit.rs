//! Undoing a removed binding, and the notes Settings shows on redundant and broad bindings.

use super::{AccountsConfig, Binding, canonical, check_bound_path};
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};

/// Something worth saying about a binding in the list. Notes never block: a parent bound on purpose is supported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingNote {
    /// `under` already binds this folder to the same account, so this binding changes nothing.
    Redundant { under: PathBuf },
    /// It decides the account of listed `projects` other than its own folder, or binds the home folder.
    Broad { home: bool, projects: Vec<PathBuf> },
}

impl AccountsConfig {
    /// Undo of a removal: puts `binding` back as it was (its confirmed snapshot too, so a stale one stays stale)
    /// at index `at`, or last. Refused when its account is gone, its path was bound again, or another binding now
    /// claims the folder it points at or pointed at.
    pub fn restore_binding(&mut self, at: usize, binding: Binding) -> Result<()> {
        if !self.accounts.iter().any(|a| a.id == binding.account) {
            bail!("unknown account '{}'", binding.account);
        }
        check_bound_path(&binding.path)?;
        if self.bindings.iter().any(|b| b.path == binding.path) {
            bail!(
                "{} is already bound again; remove that binding first",
                binding.path.display()
            );
        }
        for root in binding
            .current_root()
            .as_deref()
            .into_iter()
            .chain(binding.resolved())
        {
            self.check_unclaimed(root, None)?;
        }
        let at = at.min(self.bindings.len());
        self.bindings.insert(at, binding);
        Ok(())
    }

    /// Notes for the bindings list, in binding order (a binding can have both). `projects` are the listed project
    /// folders; `home` is the user's home folder. Stale bindings get none: they show as stale instead.
    pub fn binding_notes(
        &self,
        projects: &[PathBuf],
        home: Option<&Path>,
    ) -> Vec<(PathBuf, BindingNote)> {
        let home = home.and_then(canonical);
        let mut notes = Vec::new();
        for b in self.bindings.iter().filter(|b| !b.is_stale()) {
            let Some(root) = b.current_root() else {
                continue;
            };
            let up = root.parent().and_then(|p| self.binding_for(p));
            if let Some(up) = up.filter(|up| up.account == b.account && up.path != b.path) {
                let under = up.path.clone();
                notes.push((b.path.clone(), BindingNote::Redundant { under }));
            }
            let covered: Vec<PathBuf> = projects
                .iter()
                .filter(|p| canonical(p).is_some_and(|c| c != root))
                .filter(|p| self.binding_for(p).is_some_and(|x| x.path == b.path))
                .cloned()
                .collect();
            let is_home = home.as_deref() == Some(root.as_path());
            if is_home || !covered.is_empty() {
                let note = BindingNote::Broad {
                    home: is_home,
                    projects: covered,
                };
                notes.push((b.path.clone(), note));
            }
        }
        notes
    }
}

/// Folders an import must never suggest an account for: inside a temp root, home or above it, a filesystem or volume
/// root, or above another listed folder. One bound there would run every unbound folder under it on that account.
/// Paths are resolved once here, so checking many folders reads the disk once per folder.
pub struct SuggestionGuard {
    home: Option<PathBuf>,
    listed: Vec<PathBuf>,
    temp: Vec<PathBuf>,
}

/// Folders that hold mounted volumes: a folder right inside one is a volume root.
// shortcut: a fixed list misses custom mount points and Windows UNC share roots; read the mount table if one shows up.
const MOUNT_PARENTS: [&str; 4] = ["/Volumes", "/mnt", "/media", "/run/media"];

impl SuggestionGuard {
    /// `listed` are every folder the import shows; `temp` is [`temp_roots`] (tests pass their own).
    pub fn new(home: &Path, listed: &[PathBuf], temp: &[PathBuf]) -> Self {
        Self {
            home: canonical(home),
            listed: listed.iter().filter_map(|p| canonical(p)).collect(),
            temp: temp.iter().filter_map(|p| canonical(p)).collect(),
        }
    }

    pub fn blocks(&self, folder: &Path) -> bool {
        // A folder that can't be resolved (a broken link) is a question for the user, never a pick.
        let Some(f) = canonical(folder) else {
            return true;
        };
        let mounts = MOUNT_PARENTS.map(Path::new);
        let volume = f.parent().is_none()
            || mounts.contains(&f.as_path())
            || f.parent().is_some_and(|p| mounts.contains(&p))
            || f.parent()
                .and_then(Path::parent)
                .is_some_and(|p| p == Path::new("/media") || p == Path::new("/run/media"));
        volume
            || self.home.as_ref().is_none_or(|h| h.starts_with(&f))
            || self.temp.iter().any(|t| f.starts_with(t))
            || self.listed.iter().any(|l| *l != f && l.starts_with(&f))
    }
}

/// The OS temp dir and, on Unix, the system temp folders; [`SuggestionGuard`] resolves each (`/tmp` →
/// `/private/tmp` on macOS).
pub fn temp_roots() -> Vec<PathBuf> {
    let mut roots = vec![std::env::temp_dir()];
    if cfg!(unix) {
        roots.extend(
            [
                "/tmp",
                "/private/tmp",
                "/var/tmp",
                "/private/var/tmp",
                "/var/folders",
                "/private/var/folders",
            ]
            .map(PathBuf::from),
        );
    }
    roots
}

#[cfg(test)]
#[path = "suggest_guard_test.rs"]
mod suggest_guard_test;
