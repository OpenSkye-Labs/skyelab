//! What Settings lists from the accounts file: bindings gone stale and the account menus' choices.

use super::AccountChoice;
use skyelab_core::AccountsConfig;
use std::path::PathBuf;

pub(super) fn stale_bindings(config: &AccountsConfig) -> Vec<(PathBuf, Option<PathBuf>)> {
    config
        .bindings
        .iter()
        .filter(|b| b.is_stale())
        .map(|b| (b.path.clone(), b.current_root()))
        .collect()
}

pub(super) fn account_ids(config: &AccountsConfig) -> Vec<AccountChoice> {
    let name = |a: &skyelab_core::Account| {
        if a.label.is_empty() {
            a.id.clone()
        } else {
            a.label.clone()
        }
    };
    config
        .accounts
        .iter()
        .map(|a| {
            // Two accounts with one label would read the same: the id tells them apart.
            let shared = config
                .accounts
                .iter()
                .filter(|b| name(b) == name(a))
                .count()
                > 1;
            AccountChoice {
                id: a.id.clone().into(),
                label: if shared {
                    format!("{} ({})", name(a), a.id)
                } else {
                    name(a)
                }
                .into(),
            }
        })
        .collect()
}
