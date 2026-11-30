//! One connection to SkyeLab as the client `skyelab-cli`: the client pick, the handshake, and tool calls with their
//! errors mapped to exit codes.

use super::{Dirs, Fail, classify, exit};
use crate::mcp::bridge::{self, Refusal};
use crate::mcp::server::MAX_LINE;
use crate::mcp::transport::Conn;
use serde_json::{Value, json};
use skyelab_core::outside_clients as clients;
use skyelab_core::{AccountsConfig, AppSettings};
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::path::Path;

/// One connection to SkyeLab, initialized as the client `skyelab-cli`.
pub(super) struct Session {
    reader: BufReader<Conn>,
    writer: Conn,
    next: i64,
    dirs: Dirs,
    id: String,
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
        let settings =
            AppSettings::load(&dirs.settings).map_err(|e| Fail(exit::FAILED, format!("{e:#}")))?;
        let folder_account = match account {
            Some(_) => None,
            None => AccountsConfig::load(&dirs.accounts)
                .map_err(|e| Fail(exit::FAILED, format!("{e:#}")))?
                .resolve(cwd)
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
        let writer = conn
            .try_clone()
            .map_err(|e| Fail(exit::FAILED, format!("connecting to SkyeLab: {e}")))?;
        let mut s = Session {
            reader: BufReader::new(conn),
            writer,
            next: 0,
            dirs: dirs.clone(),
            id: client.id.clone(),
        };
        s.request(
            "initialize",
            json!({"protocolVersion": crate::mcp::server::PROTOCOL_VERSIONS[0], "capabilities": {},
                   "clientInfo": {"name": "skyelab-cli", "version": env!("CARGO_PKG_VERSION")}}),
        )?;
        Ok(s)
    }

    /// One JSON-RPC request and its answer. A connection that ends first is probed with a fresh handshake (never the
    /// request again) to say why: SkyeLab quit, or this connection was revoked.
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
        if n == 0 || !line.ends_with(b"\n") {
            return Err(if n as u64 > MAX_LINE {
                Fail(
                    exit::FAILED,
                    format!("SkyeLab sent an answer over {MAX_LINE} bytes"),
                )
            } else {
                self.closed()
            });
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

    /// A tool's JSON answer, or its error mapped to an exit code.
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

    /// Why the connection ended.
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

    /// The project whose folder holds `dir`: the deepest, comparing canonical paths by whole components.
    pub(super) fn project_at(&mut self, dir: &Path) -> Result<i64, Fail> {
        let dir = std::fs::canonicalize(dir).map_err(|e| {
            Fail::usage(format!(
                "{} can't be opened ({e}); pass --project",
                dir.display()
            ))
        })?;
        let projects = self.call("list_projects", json!({}))?;
        projects
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                let root = std::fs::canonicalize(p["path"].as_str()?).ok()?;
                Some((p["id"].as_i64()?, root))
            })
            .filter(|(_, root)| dir.starts_with(root))
            .max_by_key(|(_, root)| root.components().count())
            .map(|(id, _)| id)
            .ok_or_else(|| {
                Fail(
                    exit::REFUSED,
                    format!(
                        "{} isn't in a project this connection's account can use (it is unbound, another account's, or \
                         not added to SkyeLab); pass --project <id> (skyelab project list)",
                        dir.display()
                    ),
                )
            })
    }
}
