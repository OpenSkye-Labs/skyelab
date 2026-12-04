//! One admitted connection: requests, replies and pushed events until it closes.

use std::net::SocketAddr;
use std::sync::Arc;

use futures::stream::{SplitSink, SplitStream};
use futures::{SinkExt, StreamExt};
use skyelab_protocol::{
    Call, ErrorCode, MachineResources, Reply, Request, RpcError, ServerMessage, ShellChange,
    TUNNEL_CAPABILITY, TerminalEvent, ThreadEvent,
};
use tokio::sync::{Notify, Semaphore, broadcast, mpsc, watch};
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep_until, timeout};
use tokio_tungstenite::tungstenite::Message;

use crate::access::Who;
use crate::peers::lock_peers;
use crate::{Shared, Ws, forward};

#[path = "serve_dispatch.rs"]
mod dispatch;
use dispatch::{dispatch, without_paths};
#[path = "serve_call.rs"]
mod call;
#[path = "serve_hello.rs"]
mod hello;
use call::{Incoming, on_call};
#[path = "serve_terminal.rs"]
mod terminal;
use hello::{hello_checked, next_change, next_event, next_resources};

/// A reply, and for `subscribe_shell` its arrival number and the changes to forward once it is written.
type Out = (ServerMessage, Option<(u64, flume::Receiver<ShellChange>)>);

/// Where replies go, and how many `subscribe_shell` calls this connection sent: each is numbered as it arrives, so
/// the newest one's stream wins however the replies cross (request ids needn't increase).
struct Outbox {
    tx: mpsc::Sender<Out>,
    subscribes: u64,
    /// Set by `subscribe_resources` (1.9), after its reply holds the value then.
    resources: Option<watch::Receiver<MachineResources>>,
    /// Output and exits of the terminals this connection opened (1.13).
    terminals: mpsc::Sender<TerminalEvent>,
}

enum Step {
    Send(ServerMessage),
    /// `open_tunnel` was admitted: dial the port, answer, then carry bytes until it ends.
    Tunnel {
        id: skyelab_protocol::RequestId,
        port: u16,
        ended: tokio::sync::watch::Receiver<()>,
    },
    SendAndClose(ServerMessage),
    Nothing,
    Close,
}

pub(crate) async fn serve(ws: Ws, peer: SocketAddr, shared: &Shared, who: &Who, kick: &Notify) {
    let config = &shared.config;
    let (mut sink, mut stream) = ws.split();
    let in_flight = Arc::new(Semaphore::new(config.max_in_flight));
    let (tx, mut replies) = mpsc::channel(config.max_in_flight);
    let (terminals, mut terminal_out) = terminal::queue();
    let mut outbox = Outbox {
        tx,
        subscribes: 0,
        resources: None,
        terminals,
    };
    let mut running = JoinSet::new();
    let mut events: Option<broadcast::Receiver<ThreadEvent>> = None;
    // Set with the snapshot reply, so no change goes out before the snapshot it follows. Kept with its arrival
    // number: subscribes are answered as they finish, and an older one's late reply must not replace a newer stream.
    let mut shell: Option<(u64, flume::Receiver<ShellChange>)> = None;
    let mut idle_at = Instant::now() + config.idle_timeout;
    let mut approved = false;

    loop {
        let step = tokio::select! {
            // A revoke or Disconnect wins over a request that is already waiting to be read.
            biased;
            () = kick.notified() => {
                // No close handshake: a client that stopped reading would stall it, and dropping the socket closes it.
                eprintln!("skyelab-daemon: closing {peer}: disconnected by the user");
                break;
            }
            () = sleep_until(idle_at) => {
                eprintln!("skyelab-daemon: closing {peer}: idle");
                Step::Close
            }
            incoming = stream.next() => {
                idle_at = Instant::now() + config.idle_timeout;
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        on_text(&text, shared, who, &mut events, &in_flight, &mut outbox, &mut running)
                    }
                    Some(Ok(Message::Binary(_))) => Step::Send(ServerMessage::Error {
                        id: None,
                        error: RpcError::new(ErrorCode::BadRequest, "send JSON in text frames"),
                    }),
                    Some(Ok(Message::Close(_))) | None => Step::Close,
                    Some(Ok(_)) => Step::Nothing, // ping/pong; tungstenite answers pings itself
                    Some(Err(e)) => {
                        // Oversized messages and protocol violations land here.
                        eprintln!("skyelab-daemon: closing {peer}: {e}");
                        Step::Close
                    }
                }
            }
            Some((reply, changes)) = replies.recv() => {
                if let Some((arrival, changes)) = changes
                    && shell.as_ref().is_none_or(|(newest, _)| arrival > *newest)
                {
                    shell = Some((arrival, changes));
                }
                Step::Send(reply)
            }
            change = next_change(&mut shell) => match change {
                // Run threads went off: the stream ends here, as a new subscribe would be refused.
                Some(_) if !may_operate(shared, who) => {
                    shell = None;
                    Step::Nothing
                }
                Some(change) => Step::Send(ServerMessage::Shell(change)),
                None => {
                    eprintln!("skyelab-daemon: closing {peer}: too slow for the shell stream, it must reconnect and resubscribe");
                    Step::Close
                }
            },
            resources = next_resources(&mut outbox.resources) => match resources {
                Some(_) if !may_operate(shared, who) => {
                    outbox.resources = None;
                    Step::Nothing
                }
                Some(resources) => Step::Send(ServerMessage::Resources(resources)),
                None => {
                    outbox.resources = None; // the backend went: nothing more will change
                    Step::Nothing
                }
            },
            event = next_event(&mut events) => match event {
                Some(_) if !may_operate(shared, who) => Step::Nothing,
                Some(event) => Step::Send(ServerMessage::Event(event)),
                None => {
                    // seq is per thread, so a client can't see a gap on a thread whose events were all dropped.
                    eprintln!("skyelab-daemon: closing {peer}: too slow for pushed events, it must reconnect and resync");
                    Step::Close
                }
            },
            // After thread events: a shell printing faster than the socket drains must never starve them.
            Some(ev) = terminal_out.recv() => terminal::pushed(ev, shared, who),
            Some(_) = running.join_next(), if !running.is_empty() => Step::Nothing,
        };
        // Its hello was just approved (the reply not sent yet, so the client has sent nothing more): only now may it
        // send messages as big as the cap (1.10 attachments).
        if !approved && events.is_some() {
            approved = true;
            match widen(sink, stream, config.max_message_bytes).await {
                Some(halves) => (sink, stream) = halves,
                None => break,
            }
        }
        let (msg, close) = match step {
            Step::Tunnel { id, port, ended } => {
                let tcp = tokio::select! {
                    biased;
                    () = kick.notified() => break,
                    tcp = forward::dial_loopback(port) => tcp,
                };
                let reply = match &tcp {
                    Ok(_) => ServerMessage::Response {
                        id,
                        result: Reply::Ok,
                    },
                    Err(why) => ServerMessage::Error {
                        id: Some(id),
                        error: RpcError::new(ErrorCode::NotFound, why),
                    },
                };
                let sent = tokio::select! {
                    biased;
                    () = kick.notified() => break,
                    sent = timeout(config.idle_timeout, sink.send(Message::text(reply.to_json()))) => sent,
                };
                if let (Ok(tcp), Ok(Ok(()))) = (tcp, sent) {
                    eprintln!("skyelab-daemon: {peer} tunnels to loopback port {port}");
                    forward::pump(sink, stream, tcp, ended, kick, config.idle_timeout).await;
                }
                break;
            }
            Step::Send(m) => (Some(m), false),
            Step::SendAndClose(m) => (Some(m), true),
            Step::Nothing => (None, false),
            Step::Close => (None, true),
        };
        // A client that stops reading would block the send forever, and the idle timer can't fire meanwhile.
        // A revoke or Disconnect cuts a stalled write (or close) short: dropping the socket closes it at once.
        if let Some(msg) = msg {
            let msg = without_paths(msg);
            let sent = tokio::select! {
                biased;
                () = kick.notified() => {
                    eprintln!("skyelab-daemon: closing {peer}: disconnected by the user");
                    break;
                }
                sent = timeout(config.idle_timeout, sink.send(Message::text(msg.to_json()))) => sent,
            };
            if !matches!(sent, Ok(Ok(()))) {
                eprintln!("skyelab-daemon: closing {peer}: write failed or stalled");
                break;
            }
        }
        if close {
            tokio::select! {
                biased;
                () = kick.notified() => {}
                _ = timeout(config.idle_timeout, sink.close()) => {}
            }
            break;
        }
    }
    // Dropping `running` drops pending replies; a running backend call still finishes on its thread.
}

/// A client must wait for the hello reply before sending more: bytes it sent meanwhile are dropped here.
/// The connection again, reading messages up to `limit`. tokio-tungstenite can't change a live stream's config, so
/// the socket is taken out and wrapped anew; called before anything follows the hello, so no read is lost.
async fn widen(
    sink: SplitSink<Ws, Message>,
    stream: SplitStream<Ws>,
    limit: usize,
) -> Option<(SplitSink<Ws, Message>, SplitStream<Ws>)> {
    let socket = sink.reunite(stream).ok()?.into_inner();
    let config = crate::ws_config(limit);
    let ws = Ws::from_raw_socket(
        socket,
        tokio_tungstenite::tungstenite::protocol::Role::Server,
        Some(config),
    );
    Some(ws.await.split())
}

fn on_text(
    text: &str,
    shared: &Shared,
    who: &Who,
    events: &mut Option<broadcast::Receiver<ThreadEvent>>,
    in_flight: &Arc<Semaphore>,
    replies: &mut Outbox,
    running: &mut JoinSet<()>,
) -> Step {
    let mut timed = skyelab_core::debug::RpcCall::start("daemon", text);
    let step = (|| {
        let req = match Request::parse(text) {
            Ok(req) => req,
            Err(msg) => return Step::Send(msg),
        };
        let id = req.id;
        let error = move |code, message: &str| ServerMessage::Error {
            id: Some(id),
            error: RpcError::new(code, message),
        };
        // Set at hello; a tunnel connection may only open its tunnel.
        let tunnel = lock_peers(&shared.peers)
            .get(&who.peer_id)
            .is_some_and(|e| e.tunnel);
        match (req.call, events.is_some()) {
            (
                Call::Hello {
                    protocol,
                    device_key,
                    capabilities,
                },
                false,
            ) => {
                // Marked before the approval lands on the entry, so a tunnel is never listed as a device.
                let tunnel = capabilities.iter().any(|c| c == TUNNEL_CAPABILITY);
                if tunnel && let Some(entry) = lock_peers(&shared.peers).get_mut(&who.peer_id) {
                    entry.tunnel = true;
                }
                hello_checked(
                    id,
                    protocol,
                    tunnel,
                    device_key.as_deref(),
                    shared,
                    who,
                    events,
                )
            }
            (Call::Hello { .. }, true) => {
                Step::Send(error(ErrorCode::BadRequest, "already said hello"))
            }
            (_, false) => Step::Send(error(ErrorCode::HelloRequired, "send hello first")),
            (Call::OpenTunnel { .. }, true)
                if tunnel && !crate::scopes::may_operate(&shared.access, &shared.peers, who) =>
            {
                Step::SendAndClose(error(
                    ErrorCode::NotPermitted,
                    "this device isn't allowed to forward ports on this machine",
                ))
            }
            (Call::OpenTunnel { port, token }, true) if tunnel => {
                match forward::join(&shared.peers, who.peer_id, port, &token) {
                    Ok(ended) => Step::Tunnel { id, port, ended },
                    Err(why) => Step::SendAndClose(error(ErrorCode::BadRequest, &why)),
                }
            }
            // Hidden from the device list and Disconnect's reach, so it may do nothing else.
            (_, true) if tunnel => Step::SendAndClose(error(
                ErrorCode::BadRequest,
                "a tunnel connection can only open a tunnel",
            )),
            (Call::OpenTunnel { .. }, true) => Step::Send(error(
                ErrorCode::BadRequest,
                "open_tunnel needs a connection that said hello as a tunnel",
            )),
            (call, true) => {
                let incoming = Incoming {
                    id,
                    call,
                    timed: timed.take(),
                };
                on_call(incoming, shared, who, in_flight, replies, running)
            }
        }
    })();
    log_reply(timed, &step);
    step
}

fn may_operate(shared: &Shared, who: &Who) -> bool {
    crate::scopes::may_operate(&shared.access, &shared.peers, who)
}

/// Logs a request answered here and now (the backend and forward tasks log their own).
fn log_reply(timed: Option<skyelab_core::debug::RpcCall>, step: &Step) {
    match step {
        Step::Send(msg) | Step::SendAndClose(msg) => log_message(timed, msg),
        _ => {
            if let Some(timed) = timed {
                timed.done(None);
            }
        }
    }
}

/// Logs the reply to a timed request: its error, or success.
fn log_message(timed: Option<skyelab_core::debug::RpcCall>, msg: &ServerMessage) {
    if let Some(timed) = timed {
        match msg {
            ServerMessage::Error { error, .. } => timed.done(Some(&error.message)),
            _ => timed.done(None),
        }
    }
}
