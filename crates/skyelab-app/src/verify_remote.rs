//! Debug builds only: the live-check hooks for two instances on one Mac (docs/live-checks.md). The connecting one
//! dials listed names at loopback daemons (`SKYELAB_VERIFY_REMOTE_HOSTS`) and trusts their CA
//! (`SKYELAB_VERIFY_REMOTE_CA`); the sharing one listens on `SKYELAB_VERIFY_DAEMON_PORT` and may pose as an older
//! protocol (`SKYELAB_VERIFY_PROTOCOL_MINOR`). Declared under `cfg(debug_assertions)`, so a release build has none.

use anyhow::{Context as _, Result};

/// Reads one variable; `std::env::var_os` in the app, a map in tests.
pub type Var<'a> = &'a dyn Fn(&str) -> Option<std::ffi::OsString>;

fn text(var: Var, name: &str) -> Result<Option<String>> {
    var(name)
        .map(|v| {
            v.into_string()
                .map_err(|_| anyhow::anyhow!("{name} isn't UTF-8"))
        })
        .transpose()
}

/// The client hook, if set. Read once at startup (the CA file too), so a window opened later can't fail on it.
pub fn client(var: Var) -> Result<Option<skyelab_client::VerifyRemote>> {
    let hosts = text(var, "SKYELAB_VERIFY_REMOTE_HOSTS")?;
    let ca = var("SKYELAB_VERIFY_REMOTE_CA")
        .map(|path| std::fs::read(&path).with_context(|| format!("reading {}", path.display())))
        .transpose()
        .context("SKYELAB_VERIFY_REMOTE_CA")?;
    skyelab_client::VerifyRemote::parse(hosts.as_deref(), ca.as_deref())
        .map_err(anyhow::Error::msg)
        .context("SKYELAB_VERIFY_REMOTE_HOSTS / SKYELAB_VERIFY_REMOTE_CA")
}

/// `std::env::var_os` as a [`Var`].
pub fn env(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name)
}

/// `config` on the hook's port, if set, after posing as the hook's protocol minor, if set.
pub fn daemon(mut config: skyelab_daemon::Config, var: Var) -> Result<skyelab_daemon::Config> {
    if let Some(port) = text(var, "SKYELAB_VERIFY_DAEMON_PORT")? {
        config.port = match port.trim().parse::<u16>() {
            Ok(p) if p != 0 => p,
            _ => anyhow::bail!("SKYELAB_VERIFY_DAEMON_PORT={port:?} isn't a port (1-65535)"),
        };
    }
    if let Some(minor) = text(var, "SKYELAB_VERIFY_PROTOCOL_MINOR")? {
        let minor = minor
            .trim()
            .parse::<u32>()
            .with_context(|| format!("SKYELAB_VERIFY_PROTOCOL_MINOR={minor:?} isn't a number"))?;
        skyelab_daemon::pose_protocol_minor(minor).context("SKYELAB_VERIFY_PROTOCOL_MINOR")?;
    }
    Ok(config)
}

/// A bad hook value stops the app before any window opens: a live check must never run on a silently ignored one.
pub fn or_exit<T>(result: Result<T>) -> T {
    result.unwrap_or_else(|e| {
        eprintln!("SkyeLab: refusing to start: {e:#}");
        std::process::exit(2)
    })
}

#[cfg(test)]
#[path = "verify_remote_test.rs"]
mod verify_remote_test;
