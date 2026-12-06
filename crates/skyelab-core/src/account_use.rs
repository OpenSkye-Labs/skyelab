//! Which account may run where: a folder's binding is its project's default, and a project can turn accounts off.

use crate::bound_path::{canonical, check_bound_path};
use crate::{Account, AccountsConfig, Binding};
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};

/// What the bindings say about one folder.
enum Place<'a> {
    Unbound,
    Bound {
        deepest: &'a Binding,
        off: Vec<&'a str>,
    },
    /// The folder or a binding over it can't be trusted: refuse every account.
    Unusable(String),
}

impl AccountsConfig {
    /// The project's default account for `dir`: the deepest binding's. `None` when no binding covers `dir`, or
    /// one that does can't be trusted (stale, tied, malformed); the caller asks or uses the user's pick.
    pub fn default_for(&self, dir: &Path) -> Option<&Account> {
        match self.place(dir) {
            // An outer binding may have turned the inner default off: then there is no usable default.
            Place::Bound { deepest, off } if !off.contains(&deepest.account.as_str()) => {
                self.accounts.iter().find(|a| a.id == deepest.account)
            }
            _ => None,
        }
    }

    /// Whether `account` may run in `dir` now: it is still the same login as in the config, `dir` can be checked,
    /// and no binding over `dir` turned it off. Every launch, resume and send goes through this.
    pub fn check_use(&self, dir: &Path, account: &Account) -> Result<()> {
        let Some(known) = self.accounts.iter().find(|a| a.id == account.id) else {
            bail!(
                "account '{}' is not in accounts.toml; nothing was started",
                account.id
            );
        };
        if !known.same_login(account) {
            bail!(
                "account '{}' changed since this launch was prepared (its config dir, gh login, provider or ssh \
                 setting); nothing was started",
                account.id
            );
        }
        match self.place(dir) {
            Place::Unusable(why) => bail!("{why}; nothing was started"),
            Place::Bound { off, .. } if off.contains(&account.id.as_str()) => bail!(
                "account '{}' is turned off for this project; nothing was started",
                account.id
            ),
            _ => Ok(()),
        }
    }

    /// The account a thread in `dir` runs under, checked with [`AccountsConfig::check_use`]: its own (`stored`, the
    /// id on its row or the one a delegation or outside start asked for), else for a new thread the project's
    /// default, else the first account allowed there.
    pub fn thread_account(&self, dir: &Path, stored: Option<&str>) -> Result<&Account> {
        let account = match stored {
            Some(id) => match self.accounts.iter().find(|a| a.id == id) {
                Some(a) => a,
                None => bail!("account '{id}' is not in accounts.toml any more"),
            },
            None => match self
                .default_for(dir)
                .or_else(|| self.allowed_accounts(dir).first().copied())
            {
                Some(a) => a,
                None => bail!(
                    "no account may run in {}; add one in Settings, Accounts",
                    dir.display()
                ),
            },
        };
        self.check_use(dir, account)?;
        Ok(account)
    }

    /// Account `id`'s `gh` config dir: its GitHub login. Errors when the account is unknown or has no GitHub identity:
    /// a push or PR never falls back to another login.
    pub fn account_github_dir(&self, id: &str) -> Result<std::path::PathBuf> {
        let Some(account) = self.accounts.iter().find(|a| a.id == id) else {
            bail!("account '{id}' is not in accounts.toml any more");
        };
        crate::check_account(account)?;
        match &account.gh_config_dir {
            Some(dir) => Ok(dir.clone()),
            None => bail!(
                "{} Sign in under Settings, Source control.",
                crate::GITHUB_SIGNED_OUT
            ),
        }
    }

    /// The accounts [`AccountsConfig::check_use`] allows in `dir`, in config order.
    pub fn allowed_accounts(&self, dir: &Path) -> Vec<&Account> {
        self.accounts
            .iter()
            .filter(|a| self.check_use(dir, a).is_ok())
            .collect()
    }

    /// A binding's off list names known accounts and not its own default.
    pub(crate) fn check_off_list(&self, b: &Binding) -> Result<()> {
        if b.disabled.contains(&b.account) {
            bail!(
                "{}: the default account '{}' can't also be turned off",
                b.path.display(),
                b.account
            );
        }
        if let Some(id) = b
            .disabled
            .iter()
            .find(|id| !self.accounts.iter().any(|a| &a.id == *id))
        {
            bail!("{}: turned-off account '{id}' is unknown", b.path.display());
        }
        Ok(())
    }

    fn place(&self, dir: &Path) -> Place<'_> {
        if !dir.is_absolute() {
            return Place::Unusable(format!("{} must be an absolute path", dir.display()));
        }
        let Some(dir) = canonical(dir) else {
            return Place::Unusable(format!("can't resolve {}", dir.display()));
        };
        let mut matching: Vec<(PathBuf, &Binding)> = Vec::new();
        for b in &self.bindings {
            if check_bound_path(&b.path).is_err() {
                return Place::Unusable(format!("binding {} is malformed", b.path.display()));
            }
            // Resolved once, so the match and the stale check can't see two different filesystems.
            let now = canonical(&b.path);
            let stale = b.resolved().is_none() || now.as_deref() != b.resolved();
            // A stale binding still covers where it points now and where it pointed when confirmed.
            let snapshot = b.resolved().filter(|_| stale).map(Path::to_path_buf);
            for root in now.into_iter().chain(snapshot) {
                if dir.starts_with(&root) {
                    if stale {
                        return Place::Unusable(format!(
                            "{} no longer resolves to the folder you confirmed; re-confirm it in Settings",
                            b.path.display()
                        ));
                    }
                    matching.push((root, b));
                }
            }
        }
        let Some(depth) = matching.iter().map(|(r, _)| r.components().count()).max() else {
            return Place::Unbound;
        };
        let mut deepest = matching
            .iter()
            .filter(|(r, _)| r.components().count() == depth);
        let Some((_, first)) = deepest.next() else {
            return Place::Unbound;
        };
        if deepest.any(|(_, b)| !std::ptr::eq(*b, *first)) {
            return Place::Unusable(format!("two bindings name {}", dir.display()));
        }
        let mut off: Vec<&str> = matching
            .iter()
            .flat_map(|(_, b)| b.disabled.iter().map(String::as_str))
            .collect();
        off.sort_unstable();
        off.dedup();
        Place::Bound {
            deepest: first,
            off,
        }
    }
}
