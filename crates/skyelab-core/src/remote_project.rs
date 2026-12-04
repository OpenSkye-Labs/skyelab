//! Which account a folder another device adds here runs on (protocol 1.11). The rules of the local Add project page,
//! minus what only someone at this machine may decide: there is no default account and no "leave unbound", an
//! unknown account is refused, and a folder that already runs on an account keeps it (a remote device never rebinds).

use std::path::Path;

use crate::AccountsConfig;

/// The local account id `published` names: an [`crate::Account::id`] as this machine's resources publish it.
// shortcut: exact ids only; R3's keyed-hash id for an email-shaped id maps back through its helper once it lands.
pub fn published_account<'a>(config: &'a AccountsConfig, published: &str) -> Option<&'a str> {
    config
        .accounts
        .iter()
        .find(|a| a.id == published)
        .map(|a| a.id.as_str())
}

/// The account `dir` will run on when another device adds it asking for `asked`, or why not. The text names no
/// path: it goes back to that device.
pub fn remote_binding(
    config: &AccountsConfig,
    dir: &Path,
    asked: Option<&str>,
) -> Result<String, &'static str> {
    let asked = match asked {
        Some(id) => {
            Some(published_account(config, id).ok_or("there is no such account on this machine")?)
        }
        None => None,
    };
    match (config.resolve(dir).map(|a| a.id.as_str()), asked) {
        (Some(bound), None) => Ok(bound.to_owned()),
        (Some(bound), Some(a)) if a == bound => Ok(bound.to_owned()),
        (Some(_), Some(_)) => Err(
            "that folder already runs on another account on this machine: change its binding there",
        ),
        (None, None) => Err("choose the account the folder runs on"),
        (None, Some(a)) => Ok(a.to_owned()),
    }
}

#[cfg(test)]
#[path = "remote_project_test.rs"]
mod tests;
