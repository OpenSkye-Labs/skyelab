//! The app's side of an outside connection (`skyelab mcp`): the handshake, the per-client and total caps, and the
//! JSON-RPC loop against [`Host::call_outside`].
//!
//! Handshake, one line each: the bridge sends `outside <client id> <nonce>`; the app answers `proof <hmac>` (keyed
//! by the client's token hash) or `unknown`; the bridge, having checked the proof, sends the token; the app answers
//! `ok`, `waiting`, `busy` or `unknown`, and closes on anything but the first two.

use super::server::{Inner, MAX_LINE, PROTOCOL_VERSIONS, read_line, read_token, rpc_error};
use super::transport::Conn;
use super::{Host, OutsideState, outside};
use serde_json::{Value, json};
use skyelab_core::outside_clients as clients;
use std::io::{BufReader, Write as _};

/// Live outside connections one client may hold.
pub(super) const MAX_PER_CLIENT: usize = 4;
/// Live outside connections in all.
pub(super) const MAX_TOTAL: usize = 16;

pub(super) const WAITING: &str = "Waiting for your approval in SkyeLab: a window there asks whether to allow this \
    app (or open Settings → Connected apps). Nothing was done; call again once it is allowed.";
pub(super) const GONE: &str = "SkyeLab no longer knows this app: its connection was revoked or denied in \
    SkyeLab. Nothing was done. To connect it again, make a new connection in SkyeLab: Settings → Connected apps.";

/// Parses `outside <id> <nonce>`.
fn hello(line: &str) -> Option<(&str, &str)> {
    let mut parts = line.trim_end().strip_prefix("outside ")?.split(' ');
    let (id, nonce) = (parts.next()?, parts.next()?);
    let nonce_ok = nonce.len() == 64 && nonce.bytes().all(|b| b.is_ascii_hexdigit());
    (parts.next().is_none() && clients::valid_id(id) && nonce_ok).then_some((id, nonce))
}

/// Serves one outside connection whose first line was `first`.
pub(super) fn serve(
    first: &str,
    mut reader: BufReader<Conn>,
    mut writer: Conn,
    inner: &Inner,
    host: &dyn Host,
) {
    let Some((id, nonce)) = hello(first) else {
        return;
    };
    let say = |w: &mut Conn, line: &str| writeln!(w, "{line}").and_then(|()| w.flush()).is_ok();
    let Some(hash) = host.outside_hash(id) else {
        say(&mut writer, "unknown");
        return;
    };
    if !say(
        &mut writer,
        &format!("proof {}", clients::proof(&hash, nonce)),
    ) {
        return;
    }
    let token_ok =
        read_token(&mut reader).is_some_and(|t| clients::same(&clients::hash(t.trim_end()), &hash));
    if !token_ok {
        say(&mut writer, "unknown");
        return;
    }
    let state = host.outside_state(id);
    if state == OutsideState::Gone {
        say(&mut writer, "unknown");
        return;
    }
    let Some(conn_id) = inner.add_outside(id, &writer) else {
        say(&mut writer, "busy");
        return;
    };
    let status = if state == OutsideState::Allowed {
        "ok"
    } else {
        "waiting"
    };
    if say(&mut writer, status) {
        let _ = reader.get_ref().set_read_timeout(None);
        serve_calls(id, conn_id, reader, writer, inner, host);
    }
    inner.remove_outside(conn_id);
}

fn serve_calls(
    id: &str,
    conn_id: u64,
    mut reader: BufReader<Conn>,
    mut writer: Conn,
    inner: &Inner,
    host: &dyn Host,
) {
    let live = || inner.has_outside(conn_id) && host.outside_state(id) != OutsideState::Gone;
    let asked = std::cell::Cell::new(false);
    while let Some(line) = read_line(&mut reader, MAX_LINE) {
        if !live() {
            return; // revoked: the bridge answers from here on
        }
        if line.trim().is_empty() {
            continue;
        }
        let granted = || live() && host.outside_state(id) == OutsideState::Allowed;
        let Some(answer) = respond(host, id, &line, &granted, &asked) else {
            continue;
        };
        if !live() {
            return;
        }
        if writeln!(writer, "{answer}")
            .and_then(|()| writer.flush())
            .is_err()
        {
            return;
        }
    }
}

/// `asked`: this connection already raised its approval prompt (one hello per connection, not one per call).
fn respond(
    host: &dyn Host,
    id: &str,
    line: &str,
    granted: &dyn Fn() -> bool,
    asked: &std::cell::Cell<bool>,
) -> Option<Value> {
    let Ok(msg) = serde_json::from_str::<Value>(line) else {
        return Some(rpc_error(Value::Null, -32700, "parse error"));
    };
    let Some(method) = msg.get("method").and_then(Value::as_str) else {
        return Some(rpc_error(Value::Null, -32600, "invalid request"));
    };
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let hello = |info: &Value| {
        if !asked.replace(true) {
            host.outside_hello(id, info);
        }
    };
    if method == "initialize" && host.outside_state(id) == OutsideState::Waiting {
        hello(&params["clientInfo"]);
    }
    let msg_id = msg.get("id")?.clone();
    let result = match method {
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or_default();
            let version = PROTOCOL_VERSIONS
                .iter()
                .find(|v| **v == asked)
                .unwrap_or(&PROTOCOL_VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "skyelab", "version": env!("CARGO_PKG_VERSION")},
                "instructions": outside::INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": outside::list()}),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let logged: String = name.chars().take(64).collect();
            let _span = tracing::info_span!("mcp.tool", tool = %logged, outside = true).entered();
            let started = std::time::Instant::now();
            let answer = match host.outside_state(id) {
                OutsideState::Allowed => outside::parse(name, &params["arguments"])
                    .and_then(|tool| host.call_outside(id, tool, granted)),
                OutsideState::Waiting => {
                    hello(&Value::Null);
                    Err(WAITING.to_owned())
                }
                OutsideState::Gone => Err(GONE.to_owned()),
            };
            // The tool's name, time and outcome only: its input and answer can hold prompts and thread text.
            skyelab_core::debug::record(|| {
                let entry = skyelab_core::debug::Entry::new(skyelab_core::debug::Kind::Mcp, logged)
                    .ms(started.elapsed());
                match &answer {
                    Ok(_) => entry,
                    Err(_) => entry.failed("the tool returned an error"),
                }
            });
            match answer {
                Ok(v) => {
                    json!({"content": [{"type": "text", "text": v.to_string()}], "isError": false})
                }
                Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
            }
        }
        _ => return Some(rpc_error(msg_id, -32601, "method not found")),
    };
    Some(json!({"jsonrpc": "2.0", "id": msg_id, "result": result}))
}

#[cfg(test)]
mod tests {
    #[test]
    fn hello_lines_are_strict() {
        let nonce = "a".repeat(64);
        let good = format!("outside skyc_0123456789abcdef {nonce}\n");
        assert_eq!(
            super::hello(&good),
            Some(("skyc_0123456789abcdef", nonce.as_str()))
        );
        for bad in [
            format!("outside skyc_0123 {nonce}"),
            "outside skyc_0123456789abcdef short".to_owned(),
            format!("outside skyc_0123456789abcdef {nonce} extra"),
            format!("inside skyc_0123456789abcdef {nonce}"),
        ] {
            assert!(super::hello(&bad).is_none(), "{bad}");
        }
    }
}
