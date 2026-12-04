//! Terminals another device opens here (1.13). Each lives on its connection's peer entry, so the connection ending
//! (closed, idle, revoked or disconnected) drops it, and dropping a `RawPty` kills its shell's process group. A device
//! has at most [`MAX_TERMINALS_PER_DEVICE`] across its connections. Input and output are never logged.

use std::sync::Arc;

use skyelab_protocol::{
    Call, ErrorCode, MAX_TERMINALS_PER_DEVICE, Reply, RpcError, ServerMessage, TerminalEvent,
    terminal_input,
};
use skyelab_terminal::{PtyEvent, RawPty};
use tokio::sync::{Semaphore, mpsc};
use tokio::task::JoinSet;

use super::{Outbox, Step};
use crate::Shared;
use crate::access::Who;
use crate::peers::{Peers, TermSlot, lock_peers};

/// Output chunks queued for one connection before its terminals' readers wait: a client that reads slowly slows
/// its shells instead of growing this machine's memory.
pub(super) const QUEUED_OUTPUT: usize = 64;

/// The largest grid a client may ask for, so a resize can't make a shell's programs allocate without bound.
const MAX_CELLS: u16 = 1000;

/// The calls [`on_call`] serves.
pub(super) fn is_terminal(call: &Call) -> bool {
    matches!(
        call,
        Call::TerminalOpen { .. }
            | Call::TerminalWrite { .. }
            | Call::TerminalResize { .. }
            | Call::TerminalClose { .. }
    )
}

/// A terminal call ([`is_terminal`]), its scope already checked.
pub(super) fn on_call(
    id: skyelab_protocol::RequestId,
    call: Call,
    shared: &Shared,
    who: &Who,
    in_flight: &Arc<Semaphore>,
    outbox: &Outbox,
    running: &mut JoinSet<()>,
) -> Step {
    let done = |result: Result<(), RpcError>| {
        Step::Send(match result {
            Ok(()) => ServerMessage::Response {
                id,
                result: Reply::Ok,
            },
            Err(error) => ServerMessage::Error {
                id: Some(id),
                error,
            },
        })
    };
    let peers = &shared.peers;
    match call {
        Call::TerminalWrite { terminal_id, data } => done(
            terminal_input(&data)
                .map_err(|why| RpcError::new(ErrorCode::BadRequest, why))
                .and_then(|bytes| {
                    with_pty(peers, who.peer_id, terminal_id, |pty| {
                        pty.write(bytes).map_err(|_| {
                            RpcError::new(
                                ErrorCode::TooManyRequests,
                                "the terminal isn't reading its input",
                            )
                        })
                    })
                }),
        ),
        Call::TerminalResize {
            terminal_id,
            cols,
            rows,
        } => done(with_pty(peers, who.peer_id, terminal_id, |pty| {
            pty.resize(cols.clamp(1, MAX_CELLS), rows.clamp(1, MAX_CELLS));
            Ok(())
        })),
        Call::TerminalClose { terminal_id } => {
            // Its reader still sends `exited` once the shell is gone.
            let mut map = lock_peers(peers);
            let terminals = map.get_mut(&who.peer_id).map(|e| &mut e.terminals);
            done(match terminals {
                Some(t) => match t.get_mut(&terminal_id) {
                    Some(TermSlot::Open(_)) => {
                        t.remove(&terminal_id);
                        Ok(())
                    }
                    // Still opening: its open ends the shell and frees the slot, so the cap holds meanwhile.
                    Some(slot @ TermSlot::Opening) => {
                        *slot = TermSlot::Closing;
                        Ok(())
                    }
                    Some(TermSlot::Closing) | None => Err(no_terminal()),
                },
                None => Err(no_terminal()),
            })
        }
        Call::TerminalOpen {
            terminal_id,
            project_id,
            thread_id,
            script_id,
            cols,
            rows,
        } => {
            if let Err(e) = reserve(shared, who.peer_id, terminal_id) {
                return done(Err(e));
            }
            let Ok(permit) = in_flight.clone().try_acquire_owned() else {
                unreserve(peers, who.peer_id, terminal_id);
                return done(Err(RpcError::new(
                    ErrorCode::TooManyRequests,
                    "too many requests in flight",
                )));
            };
            let (backend, peers, peer) = (shared.backend.clone(), peers.clone(), who.peer_id);
            let (replies, output, gate) = (
                outbox.tx.clone(),
                outbox.terminals.clone(),
                who.gate.clone(),
            );
            running.spawn(async move {
                let held = peers.clone();
                let open = move || {
                    let spec =
                        gate.run(|| backend.terminal_spec(project_id, thread_id, script_id))?;
                    // Cut off, closed, or its scope gone (which clears the slot) while the folder was read.
                    let opening = |held: &Peers| {
                        let map = lock_peers(held);
                        let slot = map.get(&peer).and_then(|e| e.terminals.get(&terminal_id));
                        !gate.cancelled() && matches!(slot, Some(TermSlot::Opening))
                    };
                    if !opening(&held) {
                        return Err(gone());
                    }
                    let mut options = spec.options;
                    (options.cols, options.lines) =
                        (cols.clamp(1, MAX_CELLS), rows.clamp(1, MAX_CELLS));
                    let pty = RawPty::spawn(options, move |ev| {
                        let ev = match ev {
                            PtyEvent::Output(bytes) => TerminalEvent::output(terminal_id, &bytes),
                            PtyEvent::Exited => TerminalEvent::Exited { terminal_id },
                        };
                        // Gone once the connection ended: its shells are being killed.
                        let _ = output.blocking_send(ev);
                    })
                    .map_err(|e| {
                        eprintln!("skyelab-daemon: a terminal didn't start: {e:#}");
                        RpcError::new(ErrorCode::Internal, "the terminal didn't start here")
                    })?;
                    // Checked again now it runs: anything else drops `pty` here, which ends the shell.
                    let mut map = lock_peers(&held);
                    let entry = map.get_mut(&peer).filter(|_| !gate.cancelled());
                    match entry.and_then(|e| e.terminals.get_mut(&terminal_id)) {
                        Some(slot @ TermSlot::Opening) => {
                            // The script is typed only into a shell that has its slot.
                            if let Some(typed) = spec.typed {
                                let _ = pty.write(typed.into_bytes());
                            }
                            *slot = TermSlot::Open(pty);
                            Ok(())
                        }
                        _ => Err(gone()),
                    }
                };
                let result = match tokio::task::spawn_blocking(open).await {
                    Ok(r) => r,
                    Err(_) => Err(RpcError::new(ErrorCode::Internal, "request failed")),
                };
                if result.is_err() {
                    unreserve(&peers, peer, terminal_id);
                }
                let reply = match result {
                    Ok(()) => ServerMessage::Response {
                        id,
                        result: Reply::Ok,
                    },
                    Err(error) => ServerMessage::Error {
                        id: Some(id),
                        error,
                    },
                };
                let _ = replies.send((reply, None)).await;
                drop(permit);
            });
            Step::Nothing
        }
        _ => done(Err(RpcError::new(
            ErrorCode::BadRequest,
            "not a terminal call",
        ))),
    }
}

fn gone() -> RpcError {
    RpcError::new(
        ErrorCode::NotFound,
        "that terminal was closed, or this device was cut off",
    )
}

fn no_terminal() -> RpcError {
    RpcError::new(ErrorCode::NotFound, "no such terminal on this connection")
}

/// Runs `f` on an open terminal of this connection.
fn with_pty(
    peers: &Peers,
    peer: u64,
    terminal_id: u64,
    f: impl FnOnce(&mut RawPty) -> Result<(), RpcError>,
) -> Result<(), RpcError> {
    let mut map = lock_peers(peers);
    match map
        .get_mut(&peer)
        .and_then(|e| e.terminals.get_mut(&terminal_id))
    {
        Some(TermSlot::Open(pty)) => f(pty),
        _ => Err(no_terminal()),
    }
}

/// Holds `terminal_id` while it opens, counted against the device's cap: two opens at once can't both pass it. The
/// Terminal scope is read again under the same locks `access::set_scopes` takes (access, then peers), so a scope
/// turned off just before can't let a reservation in that its clear then misses.
fn reserve(shared: &Shared, peer: u64, terminal_id: u64) -> Result<(), RpcError> {
    let access = crate::access::lock(&shared.access);
    let mut map = lock_peers(&shared.peers);
    let Some(approval) = map.get(&peer).and_then(|e| e.approval.clone()) else {
        return Err(RpcError::new(
            ErrorCode::NotApproved,
            "this device was cut off",
        ));
    };
    if !access
        .scopes_of(&approval)
        .contains(&skyelab_core::DeviceScope::Terminal)
    {
        return Err(RpcError::new(
            ErrorCode::NotPermitted,
            "this device isn't allowed to open terminals on this machine any more",
        ));
    }
    drop(access);
    let open: usize = map
        .values()
        .filter(|e| e.approval.as_ref() == Some(&approval))
        .map(|e| e.terminals.len())
        .sum();
    if open >= MAX_TERMINALS_PER_DEVICE {
        return Err(RpcError::new(
            ErrorCode::TooManyRequests,
            format!(
                "this device has {MAX_TERMINALS_PER_DEVICE} terminals open on this machine: close one first"
            ),
        ));
    }
    let entry = map.get_mut(&peer).ok_or_else(no_terminal)?;
    if entry.terminals.contains_key(&terminal_id) {
        return Err(RpcError::new(
            ErrorCode::BadRequest,
            "that terminal id is already open on this connection",
        ));
    }
    entry.terminals.insert(terminal_id, TermSlot::Opening);
    Ok(())
}

/// Frees a slot whose open failed; an open shell's slot is never this one's to free.
fn unreserve(peers: &Peers, peer: u64, terminal_id: u64) {
    if let Some(e) = lock_peers(peers).get_mut(&peer)
        && !matches!(e.terminals.get(&terminal_id), Some(TermSlot::Open(_)))
    {
        e.terminals.remove(&terminal_id);
    }
}

/// A terminal event to push: dropped, with every terminal of this connection, once its scope is off; an exit also
/// lets go of its pty.
pub(super) fn pushed(ev: TerminalEvent, shared: &Shared, who: &Who) -> Step {
    let allowed = crate::scopes::refusal(
        &shared.access,
        &shared.peers,
        who,
        skyelab_core::DeviceScope::Terminal,
    )
    .is_none();
    let mut map = lock_peers(&shared.peers);
    let Some(entry) = map.get_mut(&who.peer_id) else {
        return Step::Nothing;
    };
    let exited = matches!(ev, TerminalEvent::Exited { .. });
    if !allowed {
        // Terminal went off in Settings: its shells end now (`access::set_scopes` already ended them), and only
        // their ends go out, so the device's panes say so rather than freeze.
        entry.terminals.clear();
        if !exited {
            return Step::Nothing;
        }
    }
    if let TerminalEvent::Exited { terminal_id } = &ev
        && matches!(entry.terminals.get(terminal_id), Some(TermSlot::Open(_)))
    {
        // An end that beats its open's insert leaves the reservation: the open then sees the shell is gone.
        entry.terminals.remove(terminal_id);
    }
    Step::Send(ServerMessage::Terminal(ev))
}

/// A connection's output queue.
pub(super) fn queue() -> (mpsc::Sender<TerminalEvent>, mpsc::Receiver<TerminalEvent>) {
    mpsc::channel(QUEUED_OUTPUT)
}
