//! What a project terminal launches with beyond skyelab-terminal's inherited allowlist: the folder's account. Shared
//! by this machine's own terminals and the ones another device opens here (1.13), so both get the same env.

use anyhow::Context as _;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::{Account, AccountsConfig};

/// Env for a terminal in `dir`, on top of the inherited allowlist skyelab-terminal keeps: the bound account's dirs,
/// and git's https credentials from its gh only (none at all without one). A provider home the account doesn't
/// set, and every home plus `GH_CONFIG_DIR` in an unbound folder, is an empty private dir under `unbound`, one set
/// per account, so `claude`, `codex`, `cursor-agent` or `gh` there asks to log in instead of using the default account.
pub fn terminal_env(
    config: &AccountsConfig,
    dir: &Path,
    unbound: &Path,
) -> anyhow::Result<HashMap<String, String>> {
    terminal_env_as(config, dir, config.default_for(dir), unbound)
}

/// [`terminal_env`] under `account` (a thread's own) instead of the folder's default. Errors when
/// [`AccountsConfig::check_use`] refuses it in `dir`.
pub fn terminal_env_as(
    config: &AccountsConfig,
    dir: &Path,
    account: Option<&Account>,
    unbound: &Path,
) -> anyhow::Result<HashMap<String, String>> {
    let text = |p: &Path| {
        p.to_str()
            .map(str::to_owned)
            .with_context(|| format!("{} is not valid UTF-8", p.display()))
    };
    let bound = match account {
        Some(a) => {
            config.check_use(dir, a)?;
            a.launch_env()?
        }
        None => Vec::new(),
    };
    let mut env = HashMap::new();
    let mut homes = vec![
        ("CLAUDE_CONFIG_DIR", "claude"),
        ("CODEX_HOME", "codex"),
        ("CURSOR_CONFIG_DIR", "cursor"),
        ("GEMINI_HOME", "antigravity"),
    ];
    if account.is_none() {
        homes.push(("GH_CONFIG_DIR", "gh"));
    }
    // Per account, so a login made in one account's folder never answers in another's.
    let base = match account {
        Some(a) => unbound.join(format!("account-{}", hex(&a.id))),
        None => unbound.to_owned(),
    };
    for (var, sub) in homes {
        if !bound.iter().any(|(k, _)| *k == var) {
            let empty = base.join(sub);
            private_dir(&empty)?;
            env.insert(var.to_string(), text(&empty)?);
        }
    }
    for (k, v) in &bound {
        env.insert(k.to_string(), text(v)?);
    }
    let has_gh = account.is_some_and(|a| a.gh_config_dir.is_some());
    let scoped = crate::env::scoped_extra_headers(dir);
    // ssh stays on: a terminal is the user's own shell, and SSH_AUTH_SOCK passes to it.
    env.extend(crate::env::git_credential_env(has_gh, &scoped, true));
    Ok(env)
}

/// An account id as a file name: ids are free text.
fn hex(id: &str) -> String {
    id.bytes().map(|b| format!("{b:02x}")).collect()
}

/// Where unbound terminals' empty provider homes live: `<data dir>/skyelab/unbound`.
pub fn unbound_root() -> anyhow::Result<PathBuf> {
    Ok(dirs::data_dir()
        .context("no platform data dir for the unbound terminal homes")?
        .join(crate::instance::APP_DIR)
        .join("unbound"))
}

fn private_dir(dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    // A link here could point a terminal at another account's real config dir.
    if std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink()) {
        anyhow::bail!("{} is a symlink, not a private dir", dir.display());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
            .with_context(|| format!("making {} private", dir.display()))?;
    }
    Ok(())
}

/// What a project script types into its shell. The leading space (as T3 types it) keeps it out of the history of
/// shells set to skip such lines (zsh `HIST_IGNORE_SPACE`, bash `HISTCONTROL=ignorespace`). One line only: a newline
/// or a control character would type more than the command shown.
pub fn typed_script(command: &str) -> anyhow::Result<String> {
    let command = command.trim();
    if command.is_empty() {
        anyhow::bail!("a script needs a command");
    }
    if command.chars().any(char::is_control) {
        anyhow::bail!(
            "a script runs one line: it can't hold a line break or another control character"
        );
    }
    Ok(format!(" {command}\r"))
}

#[cfg(test)]
mod typed_tests {
    use super::typed_script;

    #[test]
    fn a_script_is_trimmed_before_its_control_characters_are_checked() {
        // A stored trailing newline or tab is trimmed away, not a reason to refuse.
        assert_eq!(typed_script("npm test\n").unwrap(), " npm test\r");
        assert_eq!(typed_script("\tnpm test\t").unwrap(), " npm test\r");
        let blank = typed_script(" \n").unwrap_err().to_string();
        assert_eq!(blank, "a script needs a command");
        // A line break left inside would type a second command: refused, saying so.
        let two = typed_script("a\nb").unwrap_err().to_string();
        assert!(two.contains("one line"), "{two}");
    }
}
