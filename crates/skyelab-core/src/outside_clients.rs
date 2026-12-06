//! Apps outside SkyeLab (Claude Code in a terminal, Codex, another editor) that may drive threads through
//! `skyelab mcp`. The user makes each client in SkyeLab for one account, then approves its first connection.
//! `settings.toml` keeps a client's SHA-256 token hash; the token itself is a private file in SkyeLab's data dir
//! that only the bridge reads, so it never lands in another app's config, a command line or shell history.

use crate::{Account, AccountsConfig, Provider};
use anyhow::{Context as _, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Clients kept at once.
pub const MAX_CLIENTS: usize = 32;
/// Longest client name shown, in chars.
pub const MAX_NAME: usize = 64;
const PREFIX: &str = "skyc_";
/// A token file is `skyc_` and 64 hex chars; anything much bigger isn't one.
const MAX_TOKEN_FILE: u64 = 256;

/// Which app a client is for: it picks the snippet the Connect dialog shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    #[default]
    ClaudeCode,
    Codex,
    Other,
    /// The `skyelab` command-line client in a terminal or script.
    Cli,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::ClaudeCode, Kind::Codex, Kind::Other, Kind::Cli];

    pub fn label(self) -> &'static str {
        match self {
            Kind::ClaudeCode => "Claude Code",
            Kind::Codex => "Codex",
            Kind::Other => "Other",
            Kind::Cli => "Terminal (skyelab CLI)",
        }
    }

    /// Whether a client for this app may use an account of `provider`: Claude Code and Codex drive their own
    /// provider's accounts (#72); another app may use any.
    pub fn accepts(self, provider: Provider) -> bool {
        match self {
            Kind::ClaudeCode => provider == Provider::Claude,
            Kind::Codex => provider == Provider::Codex,
            Kind::Other | Kind::Cli => true,
        }
    }
}

/// One app the user connected.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OutsideClient {
    /// `skyc_` and 16 hex chars: what the other app's config names. Not a secret.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// The one account it may act as; never edited, only deleted with the client.
    pub account: String,
    /// SHA-256 of its token, hex.
    pub token_hash: String,
    /// The user allowed its first connection.
    pub approved: bool,
    pub created_ms: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OutsideSettings {
    pub clients: Vec<OutsideClient>,
}

impl OutsideSettings {
    pub fn find(&self, id: &str) -> Option<&OutsideClient> {
        self.clients.iter().find(|c| c.id == id)
    }

    /// Adds `client`; refused past [`MAX_CLIENTS`] (the user removes one first).
    pub fn add(&mut self, client: OutsideClient) -> Result<()> {
        if self.clients.len() >= MAX_CLIENTS {
            bail!("SkyeLab keeps at most {MAX_CLIENTS} connected apps; revoke one first");
        }
        self.clients.push(client);
        Ok(())
    }

    /// Allows a waiting client. False if there is none.
    pub fn approve(&mut self, id: &str) -> bool {
        self.clients
            .iter_mut()
            .find(|c| c.id == id)
            .map(|c| c.approved = true)
            .is_some()
    }

    /// Removes a client (revoke or deny).
    pub fn remove(&mut self, id: &str) -> Option<OutsideClient> {
        let at = self.clients.iter().position(|c| c.id == id)?;
        Some(self.clients.remove(at))
    }

    /// Removes clients whose account is gone, so an account made again under the same id never inherits them.
    pub fn prune(&mut self, accounts: &[Account]) -> Vec<OutsideClient> {
        let (keep, gone) = std::mem::take(&mut self.clients)
            .into_iter()
            .partition(|c| accounts.iter().any(|a| a.id == c.account));
        self.clients = keep;
        gone
    }
}

/// Where SkyeLab keeps its private data: `<local data dir>/<APP_DIR>`.
pub fn data_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join(crate::instance::APP_DIR))
}

/// Where running SkyeLabs keep their MCP run dirs (`<pid>/`), under [`data_dir`].
pub fn runs_root(data: &Path) -> PathBuf {
    data.join("run")
}

pub fn token_path(data: &Path, id: &str) -> PathBuf {
    data.join("outside").join(format!("{id}.token"))
}

fn random_hex(bytes: usize) -> Result<String> {
    use ring::rand::SecureRandom as _;
    let mut buf = vec![0u8; bytes];
    ring::rand::SystemRandom::new()
        .fill(&mut buf)
        .map_err(|_| anyhow::anyhow!("no system randomness"))?;
    Ok(hex(&buf))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether `id` has a client id's shape (it names a file, so nothing else may pass).
pub fn valid_id(id: &str) -> bool {
    id.strip_prefix(PREFIX)
        .is_some_and(|h| h.len() == 16 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// SHA-256 of `token`, hex.
pub fn hash(token: &str) -> String {
    hex(ring::digest::digest(&ring::digest::SHA256, token.as_bytes()).as_ref())
}

/// Equal-time comparison of two hex strings.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// What the app answers to the bridge's `nonce`: HMAC-SHA256 keyed by the token hash, hex. Only a server that keeps
/// that hash (the user's own SkyeLab) can make it, so the bridge sends the token to nobody else.
pub fn proof(token_hash: &str, nonce: &str) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, token_hash.as_bytes());
    hex(ring::hmac::sign(&key, nonce.as_bytes()).as_ref())
}

/// A fresh nonce for the bridge's hello.
pub fn nonce() -> Result<String> {
    random_hex(32)
}

/// A new client for `account`, and its token written to its private file under `data`.
pub fn make(
    data: &Path,
    name: &str,
    kind: Kind,
    account: &str,
    now_ms: i64,
) -> Result<OutsideClient> {
    let id = format!("{PREFIX}{}", random_hex(8)?);
    let token = format!("{PREFIX}{}", random_hex(32)?);
    write_token(&token_path(data, &id), &token)?;
    Ok(OutsideClient {
        id,
        name: clean_name(name),
        kind,
        account: account.to_owned(),
        token_hash: hash(&token),
        approved: false,
        created_ms: now_ms,
    })
}

/// A name shown in the app: cleaned of control and bidi characters, at most [`MAX_NAME`] chars.
pub fn clean_name(name: &str) -> String {
    crate::delegation_remote::clean_title(name)
        .chars()
        .take(MAX_NAME)
        .collect()
}

fn write_token(path: &Path, token: &str) -> Result<()> {
    use std::io::Write as _;
    let dir = path.parent().context("a token path has a parent")?;
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
        .create(dir)
        .with_context(|| format!("creating {}", dir.display()))?;
    #[cfg(unix)]
    std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))
        .with_context(|| format!("making {} private", dir.display()))?;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let mut file = opts
        .open(path)
        .with_context(|| format!("creating {}", path.display()))?;
    file.write_all(token.as_bytes())
        .with_context(|| format!("writing {}", path.display()))
}

/// The token in `path`: a regular file (never a link), at most a few hundred bytes.
pub fn read_token(path: &Path) -> Result<String> {
    let meta =
        std::fs::symlink_metadata(path).with_context(|| format!("reading {}", path.display()))?;
    if !meta.is_file() || meta.len() > MAX_TOKEN_FILE {
        bail!("{} is not a SkyeLab token file", path.display());
    }
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let token = text.trim();
    if !token.starts_with(PREFIX) {
        bail!("{} is not a SkyeLab token file", path.display());
    }
    Ok(token.to_owned())
}

/// Deletes a client's token file; a missing one is fine.
pub fn remove_token(data: &Path, id: &str) {
    if valid_id(id) {
        let _ = std::fs::remove_file(token_path(data, id));
    }
}

/// The account a new client for `kind` would use: one that exists and whose provider `kind` accepts.
pub fn check_account<'a>(
    config: &'a AccountsConfig,
    kind: Kind,
    account: &str,
) -> Result<&'a Account, String> {
    let Some(a) = config.accounts.iter().find(|a| a.id == account) else {
        return Err(format!("there is no account '{account}'"));
    };
    if !kind.accepts(a.provider) {
        return Err(format!(
            "{} can't use {}: it is a {} account",
            kind.label(),
            a.label,
            a.provider.label()
        ));
    }
    Ok(a)
}

/// The account a thread an outside client of `account` starts in `dir` runs under: the folder's own binding, and
/// only when that is the client's account. Never a default.
pub fn check_target<'a>(
    config: &'a AccountsConfig,
    account: &str,
    dir: &Path,
) -> Result<&'a Account, String> {
    let Some(target) = config.default_for(dir) else {
        return Err(
            "that project's folder isn't bound to an account; SkyeLab never picks one, so nothing was started".into(),
        );
    };
    if target.id != account {
        return Err(format!(
            "that project runs under another account than '{account}', the one this app was connected for"
        ));
    }
    Ok(target)
}

/// The MCP server name for an account's connection: `skyelab-<account>`, with anything outside `[A-Za-z0-9_-]` made
/// `-`, so it is one safe word in a shell and a plain Codex config key.
pub fn server_name(account: &str) -> String {
    let safe: String = account
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("skyelab-{safe}")
}

/// `word` as one shell word: as is when it needs no quoting, else quoted (single quotes for a POSIX shell, double
/// quotes on Windows, where a path can't hold `"`).
pub fn shell_word(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-:\\".contains(c));
    if plain {
        word.to_owned()
    } else if cfg!(windows) {
        format!("\"{word}\"")
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

/// The config the Connect dialog shows: only the client id, never a secret.
pub fn snippet(kind: Kind, server: &str, bin: &str, id: &str) -> String {
    let (server_word, bin_word) = (shell_word(server), shell_word(bin));
    match kind {
        Kind::ClaudeCode => {
            format!("claude mcp add -s user {server_word} -- {bin_word} mcp --client {id}")
        }
        Kind::Codex => format!("codex mcp add {server_word} -- {bin_word} mcp --client {id}"),
        // A CLI client's id works with the bridge too; the Connect dialog shows [`cli_snippet`] for it.
        Kind::Other | Kind::Cli => serde_json::json!({
            "mcpServers": { server: { "type": "stdio", "command": bin, "args": ["mcp", "--client", id] } }
        })
        .to_string(),
    }
}

/// The first command the Connect dialog shows for a CLI client: it holds no secret and no client id (the CLI finds
/// its client by account).
pub fn cli_snippet(bin: &str, account: &str) -> String {
    format!(
        "{} project list --account {}",
        shell_word(bin),
        shell_word(account)
    )
}

/// The CLI client the `skyelab` CLI acts as: `account` (its `--account`) picks that account's newest; without it,
/// the current folder's bound account (`folder_account`) picks; only in an unbound folder does the one CLI client
/// there is serve. Never another kind's client, never an id that isn't one, never a guess between accounts.
pub fn cli_client<'a>(
    settings: &'a OutsideSettings,
    account: Option<&str>,
    folder_account: Option<&str>,
) -> Result<&'a OutsideClient, String> {
    let cli = || {
        settings
            .clients
            .iter()
            .filter(|c| c.kind == Kind::Cli && valid_id(&c.id))
    };
    let newest = |acct: &str| {
        cli()
            .filter(|c| c.account == acct)
            .max_by_key(|c| c.created_ms)
    };
    let missing = |acct: &str| {
        format!(
            "No skyelab CLI connection for account '{acct}': it was revoked or denied in SkyeLab, or never made. \
             Make one in SkyeLab: Settings → Connected apps → Connect an app → Terminal (skyelab CLI)."
        )
    };
    if let Some(acct) = account.or(folder_account) {
        return newest(acct).ok_or_else(|| missing(acct));
    }
    let mut accounts: Vec<&str> = cli().map(|c| c.account.as_str()).collect();
    accounts.sort_unstable();
    accounts.dedup();
    match accounts.as_slice() {
        [one] => newest(one).ok_or_else(|| missing(one)),
        [] => Err("No skyelab CLI connection yet. Make one in SkyeLab: Settings → Connected apps → Connect an app \
             → Terminal (skyelab CLI)."
            .into()),
        many => Err(format!(
            "This folder isn't bound to an account and there are CLI connections for {}; pass --account <id>.",
            many.join(", ")
        )),
    }
}

#[cfg(test)]
#[path = "outside_clients_test.rs"]
mod tests;
