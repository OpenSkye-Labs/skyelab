//! The account id another machine sees (protocol 1.9's resources). An id that is an email address never leaves this
//! machine: it goes out as `acct-` and a keyed hash, keyed with a random secret kept here, so a peer can't test
//! guessed addresses against it. [`account_by_published_id`] maps it back for a later call that names it.

use std::path::Path;

use anyhow::{Context as _, Result};

use crate::Account;

/// The file under the data dir that holds the secret.
const SECRET_FILE: &str = "published-ids.key";

/// This machine's secret: read from `data`, or made (owner-only) on first use.
pub fn machine_secret(data: &Path) -> Result<String> {
    let path = data.join(SECRET_FILE);
    match std::fs::read_to_string(&path) {
        Ok(s) if s.trim().len() >= 32 => Ok(s.trim().to_owned()),
        _ => {
            std::fs::create_dir_all(data)
                .with_context(|| format!("creating {}", data.display()))?;
            let secret = crate::instance::token()?;
            crate::instance::write_private(&path, &secret)?;
            Ok(secret)
        }
    }
}

/// [`machine_secret`] under the data dir, or when it can't be read or made, a random one for this run (ids stay keyed,
/// only not stable across launches). `None` without system randomness: private ids then never go out.
pub fn secret_or_random(data: Option<&Path>) -> Option<String> {
    secret_from(
        data.and_then(|d| machine_secret(d).ok()),
        crate::instance::token,
    )
}

fn secret_from(loaded: Option<String>, random: impl FnOnce() -> Result<String>) -> Option<String> {
    loaded.or_else(|| random().ok())
}

/// `id` as it may go out, or `None` (leave it out) for a private id with no secret to key it.
pub fn publish(id: &str, secret: Option<&str>) -> Option<String> {
    match (is_private(id), secret) {
        (false, _) => Some(id.to_owned()),
        (true, Some(secret)) => Some(published_id(id, secret)),
        (true, None) => None,
    }
}

/// Whether `id` may go out as it is.
pub fn is_private(id: &str) -> bool {
    id.contains('@')
}

/// `id` as another machine sees it: itself, or for an email-shaped id `acct-` and 16 hex digits of its keyed hash.
pub fn published_id(id: &str, secret: &str) -> String {
    if !is_private(id) {
        return id.to_owned();
    }
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
    let tag = ring::hmac::sign(&key, id.as_bytes());
    let hex: String = tag.as_ref()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("acct-{hex}")
}

/// The account another machine named by its [`published_id`].
pub fn account_by_published_id<'a>(
    accounts: &'a [Account],
    published: &str,
    secret: &str,
) -> Option<&'a Account> {
    accounts
        .iter()
        .find(|a| published_id(&a.id, secret) == published)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: &str) -> Account {
        Account {
            id: id.into(),
            label: "x".into(),
            provider: crate::Provider::Claude,
            config_dir: "/c".into(),
            gh_config_dir: None,
            ssh_agent: false,
        }
    }

    #[test]
    fn an_email_id_goes_out_keyed_and_maps_back() {
        let id = "someone@example.com";
        let out = published_id(id, "secret-one-secret-one-secret-one");
        assert!(out.starts_with("acct-") && !out.contains('@'), "{out}");
        assert_eq!(out.len(), "acct-".len() + 16);
        assert_eq!(
            out,
            published_id(id, "secret-one-secret-one-secret-one"),
            "stable"
        );
        assert_ne!(
            out,
            published_id(id, "secret-two-secret-two-secret-two"),
            "keyed"
        );
        assert_eq!(
            published_id("work", "s"),
            "work",
            "a plain id goes out as it is"
        );
        let accounts = [account("work"), account(id)];
        let back = account_by_published_id(&accounts, &out, "secret-one-secret-one-secret-one");
        assert_eq!(back.map(|a| a.id.as_str()), Some(id));
        assert_eq!(
            account_by_published_id(&accounts, "work", "secret-one-secret-one-secret-one")
                .map(|a| a.id.as_str()),
            Some("work")
        );
    }

    #[test]
    fn without_randomness_private_ids_never_go_out() {
        let none = secret_from(None, || anyhow::bail!("no system randomness"));
        assert_eq!(none, None, "no fixed key in its place");
        assert_eq!(publish("someone@example.com", none.as_deref()), None);
        assert_eq!(publish("work", None).as_deref(), Some("work"));
        assert_eq!(
            secret_from(Some("kept".into()), || anyhow::bail!("unused")).as_deref(),
            Some("kept")
        );
    }

    #[test]
    fn the_secret_is_made_once_then_kept() {
        let dir = tempfile::tempdir().expect("dir");
        let one = machine_secret(dir.path()).expect("made");
        assert_eq!(machine_secret(dir.path()).expect("read"), one);
        assert!(one.len() >= 32, "{one}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(dir.path().join(SECRET_FILE))
                .expect("file")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "owner-only");
        }
    }
}
