use super::{Dirs, Fail, classify, exit};
use crate::mcp::bridge::{self, Refusal};
use crate::mcp::server::MAX_LINE;
use crate::mcp::transport::Conn;
use serde_json::{Value, json};
use skyelab_core::outside_clients as clients;
use skyelab_core::{AccountsConfig, AppSettings};
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::path::Path;
use std::time::Duration;

/// The longest wait for one answer: past the longest `wait_thread` slice, so a stalled SkyeLab can't hold the CLI
/// beyond its `--timeout` for long.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(crate::mcp::outside::MAX_WAIT_S + 30);

pub(super) struct Session {
    reader: BufReader<Conn>,
    writer: Conn,
    next: i64,
    dirs: Dirs,
    id: String,
    account: String,
}

fn refused(r: &Refusal) -> Fail {
    let code = match r {
        Refusal::NotRunning => exit::NOT_RUNNING,
        Refusal::Gone | Refusal::NoToken => exit::NOT_CONNECTED,
        Refusal::Busy | Refusal::Impostor | Refusal::Nonce(_) => exit::FAILED,
    };
    let why = match r {
        // The bridge's text says to restart an MCP server; the CLI just runs again.
        Refusal::NotRunning => {
            "SkyeLab isn't running on this machine. Start SkyeLab, then run this again.".into()
        }
        other => other.message(),
    };
    Fail(code, why)
}

impl Session {
    pub(super) fn open(dirs: &Dirs, account: Option<&str>, cwd: &Path) -> Result<Session, Fail> {
        // Not the parse error itself: it quotes the bad line, which can be a client's token hash.
        let settings = AppSettings::load(&dirs.settings).map_err(|_| {
            Fail(
                exit::FAILED,
                format!("{} can't be read or doesn't parse", dirs.settings.display()),
            )
        })?;
        let folder_account = match account {
            Some(_) => None,
            None => AccountsConfig::load(&dirs.accounts)
                .map_err(|e| Fail(exit::FAILED, format!("{e:#}")))?
                .default_for(cwd)
                .map(|a| a.id.clone()),
        };
        let client = clients::cli_client(&settings.outside, account, folder_account.as_deref())
            .map_err(|why| {
                // Only a guess between accounts is a usage error; anything else is a missing connection.
                let code =
                    if account.is_none() && folder_account.is_none() && why.contains("--account") {
                        exit::USAGE
                    } else {
                        exit::NOT_CONNECTED
                    };
                Fail(code, why)
            })?;
        let conn = bridge::connect(&clients::runs_root(&dirs.data), &dirs.data, &client.id)
            .map_err(|r| refused(&r))?;
        let _ = conn.set_read_timeout(Some(ANSWER_TIMEOUT));
        let writer = conn
            .try_clone()
            .map_err(|e| Fail(exit::FAILED, format!("connecting to SkyeLab: {e}")))?;
        let mut s = Session {
            reader: BufReader::new(conn),
            writer,
            next: 0,
            dirs: dirs.clone(),
            id: client.id.clone(),
            account: client.account.clone(),
        };
        s.request(
            "initialize",
            json!({"protocolVersion": crate::mcp::server::PROTOCOL_VERSIONS[0], "capabilities": {},
                   "clientInfo": {"name": "skyelab-cli", "version": env!("CARGO_PKG_VERSION")}}),
        )?;
        Ok(s)
    }

    /// A connection that ends before the answer is probed with a fresh handshake, never the request again.
    fn request(&mut self, method: &str, params: Value) -> Result<Value, Fail> {
        self.next += 1;
        let msg = json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        if writeln!(self.writer, "{msg}")
            .and_then(|()| self.writer.flush())
            .is_err()
        {
            return Err(self.closed());
        }
        let mut line = Vec::new();
        let n = self
            .reader
            .by_ref()
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut line)
            .map_err(|_| self.closed())?;
        if n as u64 > MAX_LINE {
            return Err(Fail(
                exit::FAILED,
                format!("SkyeLab sent an answer over {MAX_LINE} bytes"),
            ));
        }
        if n == 0 || !line.ends_with(b"\n") {
            return Err(self.closed());
        }
        let answer: Value = serde_json::from_slice(&line).map_err(|_| {
            Fail(
                exit::FAILED,
                "SkyeLab sent an answer that isn't JSON".into(),
            )
        })?;
        if let Some(e) = answer.get("error") {
            return Err(Fail(
                exit::FAILED,
                e["message"]
                    .as_str()
                    .unwrap_or("SkyeLab refused the request")
                    .to_owned(),
            ));
        }
        Ok(answer["result"].clone())
    }

    pub(super) fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, Fail> {
        let result = self.request("tools/call", json!({"name": tool, "arguments": arguments}))?;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        if result["isError"] != false {
            return Err(Fail(classify(text), text.to_owned()));
        }
        serde_json::from_str(text).map_err(|_| {
            Fail(
                exit::FAILED,
                format!("{tool} answered with something that isn't JSON"),
            )
        })
    }

    fn closed(&self) -> Fail {
        match bridge::connect(
            &clients::runs_root(&self.dirs.data),
            &self.dirs.data,
            &self.id,
        ) {
            Ok(_) => Fail(
                exit::FAILED,
                "SkyeLab closed the connection; try again.".into(),
            ),
            Err(r) => refused(&r),
        }
    }

    /// The project whose folder holds `dir` (the deepest), only when `dir` itself is bound to this connection's
    /// account: a folder bound to another account inside one of its projects is never given that project.
    pub(super) fn project_at(&mut self, dir: &Path) -> Result<i64, Fail> {
        let dir = std::fs::canonicalize(dir).map_err(|e| {
            Fail::usage(format!(
                "{} can't be opened ({e}); pass --project",
                dir.display()
            ))
        })?;
        let config = AccountsConfig::load(&self.dirs.accounts).map_err(|_| {
            Fail(
                exit::FAILED,
                format!(
                    "{} can't be read or doesn't parse",
                    self.dirs.accounts.display()
                ),
            )
        })?;
        match config.default_for(&dir) {
            Some(a) if a.id == self.account => {}
            Some(a) => {
                return Err(Fail(
                    exit::REFUSED,
                    format!(
                        "{} is bound to account '{}', not '{}', the one this connection acts for; nothing was started",
                        dir.display(),
                        a.id,
                        self.account
                    ),
                ));
            }
            None => {
                return Err(Fail(
                    exit::REFUSED,
                    format!(
                        "{} isn't bound to an account; SkyeLab never picks one, so nothing was started",
                        dir.display()
                    ),
                ));
            }
        }
        let projects = self.call("list_projects", json!({}))?;
        let roots: Vec<(i64, std::path::PathBuf)> = projects
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                let root = std::fs::canonicalize(p["path"].as_str()?).ok()?;
                Some((p["id"].as_i64()?, root))
            })
            .collect();
        deepest(&dir, &roots).ok_or_else(|| {
                Fail(
                    exit::REFUSED,
                    format!(
                        "{} isn't in one of this account's projects in SkyeLab, or two of them share its folder; pass \
                         --project <id> (skyelab project list)",
                        dir.display()
                    ),
                )
            })
    }
}

/// The project whose root is the deepest folder holding `dir`, compared by whole components. Two projects whose roots
/// are the same folder (a link, a case difference) are a tie: `None`, never a pick.
fn deepest(dir: &Path, roots: &[(i64, std::path::PathBuf)]) -> Option<i64> {
    let holding: Vec<&(i64, std::path::PathBuf)> =
        roots.iter().filter(|(_, r)| dir.starts_with(r)).collect();
    let depth = holding.iter().map(|(_, r)| r.components().count()).max()?;
    match holding
        .iter()
        .filter(|(_, r)| r.components().count() == depth)
        .collect::<Vec<_>>()[..]
    {
        [(id, _)] => Some(*id),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    #[test]
    fn the_deepest_project_wins_and_a_tie_picks_none() {
        let roots = [
            (1, PathBuf::from("/a")),
            (2, PathBuf::from("/a/b")),
            (3, PathBuf::from("/a/bc")),
        ];
        assert_eq!(super::deepest(Path::new("/a/b/c"), &roots), Some(2));
        assert_eq!(super::deepest(Path::new("/a/bcd"), &roots), Some(1));
        assert_eq!(super::deepest(Path::new("/x"), &roots), None);
        let tie = [(1, PathBuf::from("/a")), (4, PathBuf::from("/a"))];
        assert_eq!(super::deepest(Path::new("/a/b"), &tie), None);
    }
}
