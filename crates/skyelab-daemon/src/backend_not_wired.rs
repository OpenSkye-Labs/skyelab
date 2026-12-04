//! The backend of a machine that runs no agents for others.

use super::Agents;
use skyelab_protocol::{ErrorCode, RpcError};

/// Every call fails with [`ErrorCode::NotWired`].
pub struct NotWired;

impl NotWired {
    pub(super) fn err<T>() -> Result<T, RpcError> {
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
