//! The debug log line for each request a connection answers.

use skyelab_protocol::ServerMessage;

use super::Step;

/// Logs a request answered here and now (the backend and forward tasks log their own).
pub(super) fn log_reply(timed: Option<skyelab_core::debug::RpcCall>, step: &Step) {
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
pub(super) fn log_message(timed: Option<skyelab_core::debug::RpcCall>, msg: &ServerMessage) {
    if let Some(timed) = timed {
        match msg {
            ServerMessage::Error { error, .. } => timed.done(Some(&error.message)),
            _ => timed.done(None),
        }
    }
}
