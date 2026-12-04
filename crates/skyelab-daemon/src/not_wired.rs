//! The agents of a machine that runs none for others, and refusing choices a backend can't honour.

use skyelab_protocol::{ErrorCode, RpcError, TurnOptions};

use crate::Agents;

/// Options nobody here can honour are refused, never dropped.
pub(crate) fn no_options(o: &TurnOptions) -> Result<(), RpcError> {
    match o.is_empty() {
        true => Ok(()),
        false => Err(RpcError::new(
            ErrorCode::BadRequest,
            "this machine can't take model, mode or attachment choices",
        )),
    }
}

/// Every call fails with [`ErrorCode::NotWired`].
pub struct NotWired;

impl NotWired {
    pub(crate) fn err<T>() -> Result<T, RpcError> {
        Err(RpcError::new(
            ErrorCode::NotWired,
            "running agents remotely is not wired up yet",
        ))
    }
}

impl Agents for NotWired {
    fn start_thread(&self, _: i64, _: &str) -> Result<i64, RpcError> {
        Self::err()
    }
    fn send_message(&self, _: i64, _: &str) -> Result<(), RpcError> {
        Self::err()
    }
    fn interrupt(&self, _: i64) -> Result<(), RpcError> {
        Self::err()
    }
}
