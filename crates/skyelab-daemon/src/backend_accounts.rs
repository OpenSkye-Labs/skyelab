//! This machine's accounts.toml as listings read it, and a project row as clients see it.

use std::path::Path;

use skyelab_core::AccountsConfig;
use skyelab_protocol::Project;

/// Read on each listing, so a label edited in Settings shows on the next one. A file that doesn't load gives
/// no labels, never stale ones.
pub(super) fn accounts(path: Option<&Path>) -> AccountsConfig {
    let Some(path) = path else {
        return AccountsConfig::default();
    };
    AccountsConfig::load(path).unwrap_or_else(|e| {
        eprintln!("skyelab-daemon: no account labels: {e:#}");
        AccountsConfig::default()
    })
}

/// `provider`: the kind of account the folder resolves to here (1.10), so a client lists that provider's models.
pub(super) fn wire_project(p: skyelab_store::Project, accounts: &AccountsConfig) -> Project {
    let provider = accounts
        .resolve(&p.path)
        .map(|a| a.provider.label().to_lowercase());
    Project {
        provider,
        id: p.id,
        name: p.name,
        // The store only accepts UTF-8 paths, so this is lossless.
        path: p.path.to_string_lossy().into_owned(),
        created_at: p.created_at,
    }
}
