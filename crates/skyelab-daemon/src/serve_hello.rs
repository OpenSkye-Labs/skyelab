//! Hello on a connection, and the pushed streams it may then get.

use skyelab_protocol::{
    ErrorCode, Hello, MachineResources, Reply, RpcError, ServerMessage, ShellChange, ThreadEvent,
    negotiate,
};
use tokio::sync::{broadcast, watch};

use super::Step;
use crate::Shared;
use crate::access::{self, Verdict, Who};

/// Hello's device-key check, then the version.
pub(super) fn hello_checked(
    id: skyelab_protocol::RequestId,
    protocol: skyelab_protocol::Version,
    tunnel: bool,
    device_key: Option<&str>,
    shared: &Shared,
    who: &Who,
    events: &mut Option<broadcast::Receiver<ThreadEvent>>,
) -> Step {
    let error = move |code, message: &str| ServerMessage::Error {
        id: Some(id),
        error: RpcError::new(code, message),
    };
    match access::check(&shared.access, &shared.peers, who, device_key) {
        Verdict::Approved => hello(id, protocol, tunnel, shared, events),
        Verdict::NotApproved => {
            eprintln!("skyelab-daemon: {:?} isn't approved yet", who.device);
            Step::SendAndClose(error(
                ErrorCode::NotApproved,
                "this device isn't approved here yet: allow it in Settings → Sharing & access there",
            ))
        }
        Verdict::Denied => Step::SendAndClose(error(
            ErrorCode::Denied,
            "this device was turned down on this machine",
        )),
    }
}

fn hello(
    id: skyelab_protocol::RequestId,
    protocol: skyelab_protocol::Version,
    tunnel: bool,
    shared: &Shared,
    events: &mut Option<broadcast::Receiver<ThreadEvent>>,
) -> Step {
    match negotiate(protocol) {
        Ok(protocol) => {
            // A tunnel gets no pushed events: its next frame must be the `open_tunnel` reply. A receiver whose
            // sender is gone never yields one.
            *events = Some(match tunnel {
                true => broadcast::channel(1).1,
                false => shared.events.subscribe(),
            });
            Step::Send(ServerMessage::Response {
                id,
                result: Reply::Hello(Hello {
                    protocol,
                    capabilities: vec!["events".into()],
                    node_id: Some(shared.node_id.clone()),
                }),
            })
        }
        Err(error) => Step::SendAndClose(ServerMessage::Error {
            id: Some(id),
            error,
        }),
    }
}

/// The next pushed event; `None` if this connection fell behind and missed some. Pends forever before hello.
pub(super) async fn next_event(
    events: &mut Option<broadcast::Receiver<ThreadEvent>>,
) -> Option<ThreadEvent> {
    if let Some(rx) = events {
        match rx.recv().await {
            Ok(event) => return Some(event),
            Err(broadcast::error::RecvError::Lagged(_)) => return None,
            Err(broadcast::error::RecvError::Closed) => {}
        }
    }
    std::future::pending().await
}

/// The next shell change; `None` once the stream ended (this connection fell behind). Pends forever before
/// `subscribe_shell` was answered.
pub(super) async fn next_change(
    shell: &mut Option<(u64, flume::Receiver<ShellChange>)>,
) -> Option<ShellChange> {
    match shell {
        Some((_, rx)) => rx.recv_async().await.ok(),
        None => std::future::pending().await,
    }
}

/// The resources after their next change; `None` once their source is gone. Pends forever before
/// `subscribe_resources` was answered.
pub(super) async fn next_resources(
    rx: &mut Option<watch::Receiver<MachineResources>>,
) -> Option<MachineResources> {
    match rx {
        Some(rx) => match rx.changed().await {
            Ok(()) => Some(rx.borrow_and_update().clone()),
            Err(_) => None,
        },
        None => std::future::pending().await,
    }
}
