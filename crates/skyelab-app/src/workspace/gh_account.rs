//! The GitHub login that acts for a thread or page: the account the caller showed, checked against the folder.

use super::worktree::resolves_to;
use anyhow::bail;
use skyelab_core::AccountsConfig;
use std::path::{Path, PathBuf};

/// `account`'s gh config dir, read from `config` (accounts.toml as saved now): `account` must still be allowed in
/// `dir`, and signed in to GitHub.
pub(super) fn account_gh_dir(
    config: &AccountsConfig,
    dir: &Path,
    account: &str,
) -> anyhow::Result<PathBuf> {
    resolves_to(config, dir, account)?;
    let gh_dir = config.account_github_dir(account)?;
    if !skyelab_git::gh_logged_in(&gh_dir) {
        bail!(
            "{} Sign in under Settings, Source control.",
            skyelab_core::GITHUB_SIGNED_OUT
        );
    }
    Ok(gh_dir)
}
