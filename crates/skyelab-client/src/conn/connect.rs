//! Connecting: resolve, refuse non-tailnet addresses, dial, TLS, WebSocket handshake, hello. A handshake the
//! server hangs up on before sending a byte is a refusal by its gate.

use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use skyelab_protocol::{Call, ErrorCode, Hello, Reply, Request, ServerMessage, Version};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

use super::{End, Io, Ws, lost, lost_as};
use crate::{DisconnectKind, Error, Options, guard};

/// Resolve, refuse non-tailnet addresses, dial the checked addresses, TLS, handshake, hello.
#[derive(Clone)]
pub(super) struct Target {
    pub(super) host: String,
    pub(super) options: Options,
    /// `options.device_key`, already loaded.
    pub(super) device_key: Option<String>,
    pub(super) tls: Arc<ClientConfig>,
    pub(super) allow_loopback: bool,
    pub(super) plaintext: bool,
    pub(super) resolve_to: Option<std::net::IpAddr>,
    pub(super) protocol: Version,
    /// Say hello as a tunnel connection (1.5).
    pub(super) tunnel: bool,
}

pub(super) async fn connect(cx: Target) -> Result<(Ws, Hello), End> {
    let port = cx.options.port;
    // The live-check hook: a listed name dials its own loopback address and port, never DNS.
    #[cfg(debug_assertions)]
    let hooked = cx
        .options
        .verify_remote
        .as_ref()
        .and_then(|v| v.addr(&cx.host));
    #[cfg(not(debug_assertions))]
    let hooked: Option<SocketAddr> = None;
    let addrs = match (hooked, cx.resolve_to) {
        (Some(addr), _) => guard::allowed(&cx.host, [addr], true),
        (None, Some(ip)) => {
            guard::allowed(&cx.host, [SocketAddr::new(ip, port)], cx.allow_loopback)
        }
        (None, None) => guard::resolve(&cx.host, port, cx.allow_loopback).await,
    }
    .map_err(lost)?;
    // Each address gets a share of the budget, so a black-holed first one can't starve the rest.
    let per_addr = cx.options.connect_timeout / addrs.len().max(1) as u32;
    let stream = dial(&addrs, per_addr).await.map_err(lost)?;
    // Who is really at that address, from this machine's own Tailscale, before a byte goes to it.
    let verified = match &cx.options.verify_peer {
        None => None,
        Some(verifier) => {
            let peer = stream
                .peer_addr()
                .map_err(|e| lost(format!("can't read the peer address: {e}")))?;
            // tailscaled knows its peers by plain IPv4, not the IPv4-mapped form a v6 socket may report.
            let peer = std::net::SocketAddr::new(peer.ip().to_canonical(), peer.port());
            let verify = verifier.clone();
            let id = tokio::task::spawn_blocking(move || (verify.0)(peer))
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r)
                .map_err(|why| lost_as(DisconnectKind::NotYourDevice, why))?;
            Some(id)
        }
    };
    let heard = Arc::new(AtomicBool::new(false));
    let stream = Heard {
        inner: stream,
        heard: heard.clone(),
    };
    // A handshake that fails before the server sent a byte: it hung up on us without a word, which is what the
    // daemon's gate does to a device it doesn't admit.
    let silent = || {
        if heard.load(Ordering::Relaxed) {
            DisconnectKind::Other
        } else {
            DisconnectKind::Refused
        }
    };
    let limit = cx.options.max_message_bytes;
    let config = WebSocketConfig::default()
        .max_message_size(Some(limit))
        .max_frame_size(Some(limit));
    let host = &cx.host;
    let (stream, scheme): (Box<dyn Io>, _) = if cx.plaintext {
        (Box::new(stream), "ws")
    } else {
        // Connect checked the host is a DNS name, so this can't fail; refuse rather than skip TLS if it ever does.
        let name = ServerName::try_from(host.clone())
            .map_err(|e| lost(format!("{host} isn't a DNS name: {e}")))?;
        let tls = tokio_rustls::TlsConnector::from(cx.tls.clone())
            .connect(name, stream)
            .await
            .map_err(|e| {
                let kind = if is_certificate_error(&e) {
                    DisconnectKind::Certificate
                } else {
                    silent()
                };
                lost_as(kind, format!("TLS with {host} failed: {e}"))
            })?;
        (Box::new(tls), "wss")
    };
    // The URL only names the Host header; the socket is already connected to a checked address.
    let (mut ws, _) = tokio_tungstenite::client_async_with_config(
        format!("{scheme}://{host}:{port}/"),
        stream,
        Some(config),
    )
    .await
    .map_err(|e| lost_as(silent(), format!("WebSocket handshake failed: {e}")))?;

    let hello = Request {
        id: 0,
        call: Call::Hello {
            protocol: cx.protocol,
            capabilities: match cx.tunnel {
                true => vec![skyelab_protocol::TUNNEL_CAPABILITY.into()],
                false => vec![],
            },
            device_key: cx.device_key.clone(),
        },
    };
    send_json(&mut ws, &hello).await.map_err(lost)?;
    loop {
        let text = match ws.next().await {
            Some(Ok(Message::Text(text))) => text,
            Some(Ok(Message::Close(_))) | None => return Err(lost("closed during hello")),
            Some(Ok(Message::Binary(_))) => return Err(lost("binary frame during hello")),
            Some(Ok(_)) => continue,
            Some(Err(e)) => return Err(lost(format!("hello failed: {e}"))),
        };
        return match serde_json::from_str::<ServerMessage>(&text) {
            // Identity first: another node can't make the client stop for good by claiming another version.
            Ok(ServerMessage::Response {
                id: 0,
                result: Reply::Hello(h),
            }) => match adopt_verified_id(h, verified) {
                Ok(h) if h.protocol.major == cx.protocol.major => Ok((ws, h)),
                Ok(h) => Err(End::Fatal(Error::UnsupportedVersion(format!(
                    "the environment answered with protocol {}.{}",
                    h.protocol.major, h.protocol.minor
                )))),
                Err(end) => Err(end),
            },
            Ok(ServerMessage::Error { id: Some(0), error })
                if error.code == ErrorCode::UnsupportedVersion =>
            {
                Err(End::Fatal(Error::UnsupportedVersion(error.message)))
            }
            Ok(ServerMessage::Error { id: Some(0), error })
                if error.code == ErrorCode::NotApproved =>
            {
                // The code is worked out here from our own key, so it is this device's whatever the server says.
                let why = match cx.device_key.as_deref() {
                    Some(key) => format!(
                        "{host} hasn't approved this device yet: allow it in Settings → Sharing & access there (code {})",
                        crate::device_key::code(key)
                    ),
                    None => format!("this app has no device key, so {host} can't approve it"),
                };
                Err(lost_as(DisconnectKind::NotApproved, why))
            }
            Ok(ServerMessage::Error { id: Some(0), error }) if error.code == ErrorCode::Denied => {
                Err(lost_as(
                    DisconnectKind::Denied,
                    format!("{host} turned this device down"),
                ))
            }
            Ok(other) => Err(lost(format!("unexpected answer to hello: {other:?}"))),
            Err(e) => Err(lost(format!("malformed answer to hello: {e}"))),
        };
    }
}

/// With a verified id, the hello must name the same node (or none), and the caller sees the verified one.
fn adopt_verified_id(mut hello: Hello, verified: Option<String>) -> Result<Hello, End> {
    let Some(verified) = verified else {
        return Ok(hello);
    };
    match hello.node_id.as_deref() {
        Some(said) if said != verified => Err(lost_as(
            DisconnectKind::IdentityMismatch,
            // The server's words, so quoted and cut short.
            format!(
                "it says it is node {:?}, your Tailscale says {verified:?}",
                said.chars().take(64).collect::<String>()
            ),
        )),
        _ => {
            hello.node_id = Some(verified);
            Ok(hello)
        }
    }
}

/// rustls reports a certificate it rejected as `InvalidData` wrapping `InvalidCertificate`.
fn is_certificate_error(e: &std::io::Error) -> bool {
    e.get_ref()
        .and_then(|inner| inner.downcast_ref::<rustls::Error>())
        .is_some_and(|e| matches!(e, rustls::Error::InvalidCertificate(_)))
}

/// The TCP stream, noting whether the server ever sent a byte.
struct Heard<S> {
    inner: S,
    heard: Arc<AtomicBool>,
}

impl<S: AsyncRead + Unpin> AsyncRead for Heard<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let poll = Pin::new(&mut self.inner).poll_read(cx, buf);
        if buf.filled().len() > before {
            self.heard.store(true, Ordering::Relaxed);
        }
        poll
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Heard<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

async fn dial(addrs: &[SocketAddr], per_addr: Duration) -> Result<TcpStream, String> {
    let mut errors = Vec::new();
    for addr in addrs {
        match timeout(per_addr, TcpStream::connect(addr)).await {
            Ok(Ok(stream)) => {
                let _ = stream.set_nodelay(true);
                return Ok(stream);
            }
            Ok(Err(e)) => errors.push(format!("{addr}: {e}")),
            Err(_) => errors.push(format!("{addr}: timed out")),
        }
    }
    Err(format!("can't connect: {}", errors.join("; ")))
}

async fn send_json(ws: &mut Ws, request: &Request) -> Result<(), String> {
    // Plain structs, strings and integers: serializing can't fail.
    let text = serde_json::to_string(request)
        .unwrap_or_else(|_| unreachable!("Request always serializes"));
    ws.send(Message::text(text))
        .await
        .map_err(|e| format!("send failed: {e}"))
}
