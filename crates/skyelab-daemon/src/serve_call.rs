//! A call after hello on a connection that isn't a tunnel: its scope, then where it runs.

use std::sync::Arc;

use skyelab_protocol::{Call, ErrorCode, Reply, RpcError, ServerMessage};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use super::{Outbox, Step, dispatch, log_message, log_reply};
use crate::access::Who;
use crate::{Shared, forward};

/// A request past hello, and its timing for the debug log (`None` while debug mode is off).
pub(super) struct Incoming {
    pub(super) id: skyelab_protocol::RequestId,
    pub(super) call: Call,
    pub(super) timed: Option<skyelab_core::debug::RpcCall>,
}

/// A call after hello on a connection that isn't a tunnel. Backend calls are timed for the debug log.
pub(super) fn on_call(
    Incoming {
        id,
        call,
        mut timed,
    }: Incoming,
    shared: &Shared,
    who: &Who,
    in_flight: &Arc<Semaphore>,
    replies: &mut Outbox,
    running: &mut JoinSet<()>,
) -> Step {
    let error = move |code, message: &str| ServerMessage::Error {
        id: Some(id),
        error: RpcError::new(code, message),
    };
    let step = (|| {
        let scope = crate::scopes::required(&call);
        if let Some(refused) = crate::scopes::refusal(&shared.access, &shared.peers, who, scope) {
            return Step::Send(ServerMessage::Error {
                id: Some(id),
                error: refused,
            });
        }
        if super::terminal::is_terminal(&call) {
            let incoming = Incoming {
                id,
                call,
                timed: timed.take(),
            };
            return super::terminal::on_call(incoming, shared, who, in_flight, replies, running);
        }
        match call {
            Call::ForwardPort { port } => {
                if let Some(why) = forward::refusal(port, &shared.own_ports) {
                    return Step::Send(error(ErrorCode::BadRequest, &why));
                }
                let Ok(permit) = in_flight.clone().try_acquire_owned() else {
                    return Step::Send(error(
                        ErrorCode::TooManyRequests,
                        "too many requests in flight",
                    ));
                };
                let (peers, replies, peer) =
                    (shared.peers.clone(), replies.tx.clone(), who.peer_id);
                let timed = timed.take();
                running.spawn(async move {
                    // Probe first, so the user hears at once that nothing listens there.
                    let reply = match forward::dial_loopback(port).await {
                        Err(why) => error(ErrorCode::NotFound, &why),
                        Ok(_probe) => match forward::allow(&peers, peer, port) {
                            Ok(token) => ServerMessage::Response {
                                id,
                                result: Reply::Forwarded { token },
                            },
                            Err(why) => error(ErrorCode::BadRequest, &why),
                        },
                    };
                    log_message(timed, &reply);
                    let _ = replies.send((reply, None)).await;
                    drop(permit);
                });
                Step::Nothing
            }
            Call::SubscribeResources => match shared.backend.resources() {
                None => Step::Send(error(
                    ErrorCode::NotWired,
                    "this machine doesn't share its resources",
                )),
                Some(resources) => {
                    let mut rx = resources.subscribe();
                    let now = rx.borrow_and_update().clone();
                    replies.resources = Some(rx);
                    Step::Send(ServerMessage::Response {
                        id,
                        result: Reply::Resources(now),
                    })
                }
            },
            Call::StopForward { port, token } => {
                forward::stop(&shared.peers, who.peer_id, port, &token);
                Step::Send(ServerMessage::Response {
                    id,
                    result: Reply::Ok,
                })
            }
            call => {
                let subscribe = matches!(call, Call::SubscribeShell);
                let Ok(permit) = in_flight.clone().try_acquire_owned() else {
                    return Step::Send(error(
                        ErrorCode::TooManyRequests,
                        "too many requests in flight",
                    ));
                };
                let arrival = subscribe.then(|| {
                    replies.subscribes += 1;
                    replies.subscribes
                });
                let backend = shared.backend.clone();
                let replies = replies.tx.clone();
                let gate = who.gate.clone();
                let timed = timed.take();
                let ctx = crate::serve_delegate::Ctx::new(shared, who);
                running.spawn(async move {
                    // The call can wait for a blocking thread while its device is revoked.
                    let run = move || match gate.cancelled() {
                        true => Err(RpcError::new(
                            ErrorCode::NotApproved,
                            "this device was cut off",
                        )),
                        false if subscribe => gate.run(|| {
                            backend.subscribe_shell().map(|f| {
                                (
                                    Reply::Shell(crate::backend::bound(f.snapshot)),
                                    Some(f.changes),
                                )
                            })
                        }),
                        false => gate.run(|| dispatch(&*backend, call, &ctx).map(|r| (r, None))),
                    };
                    let (reply, changes) = match tokio::task::spawn_blocking(run).await {
                        Ok(Ok((result, changes))) => {
                            (ServerMessage::Response { id, result }, changes)
                        }
                        Ok(Err(error)) => (
                            ServerMessage::Error {
                                id: Some(id),
                                error,
                            },
                            None,
                        ),
                        Err(_) => (
                            ServerMessage::Error {
                                id: Some(id),
                                error: RpcError::new(ErrorCode::Internal, "request failed"),
                            },
                            None,
                        ),
                    };
                    log_message(timed, &reply);
                    // Waits only while `serve` is busy writing; it drains this channel every turn.
                    let changes = arrival.zip(changes);
                    let _ = replies.send((reply, changes)).await;
                    drop(permit);
                });
                Step::Nothing
            }
        }
    })();
    log_reply(timed, &step);
    step
}
