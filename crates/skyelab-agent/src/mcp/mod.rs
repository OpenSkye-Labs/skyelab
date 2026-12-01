//! SkyeLab's own MCP server, so an agent can delegate to other threads and drive its own browser tab and devices.
//!
//! `claude` spawns the proxy (`skyelab --mcp-proxy`) from the `--mcp-config` file a [`Grant`] writes. The proxy
//! connects to the app (a unix socket in a private (0700) dir, or on Windows a per-run named pipe only this user can
//! open), sends its one-use token, then pipes stdio both ways. The server speaks just enough MCP (JSON-RPC 2.0, one
//! message per line) for tools: `initialize`, `ping`, `tools/list` and `tools/call`. Every tool input is validated
//! here; the [`Host`] (the app) decides the rest.

pub mod bridge;
mod browser;
pub mod cli;
mod device;
mod html;
pub mod outside;
mod outside_conn;
mod proxy;
mod server;
mod tools;
mod transport;

pub use browser::BrowserTool;
pub use device::{DeviceKey, DeviceTool};
pub use html::{
    COLUMN_WIDTH as HTML_COLUMN_WIDTH, HtmlTool, MAX_HEIGHT as HTML_MAX_HEIGHT,
    MAX_HTML as HTML_MAX_CHARS, RENDERED as HTML_RENDERED, is_rendered_page,
};
pub use proxy::{proxy_main, run_proxy};
pub use server::{Grant, Server, remove_stale_runs};
#[cfg(unix)]
pub(crate) use server::{random_token, same as same_token};
pub use tools::Tool;
pub(crate) use transport::create_private_file;

use serde_json::Value;
use std::path::PathBuf;

/// The proxy's env: where the app listens (a socket path, or a pipe name on Windows), and its one-use token.
pub const SOCKET_ENV: &str = "SKYELAB_MCP_SOCKET";
pub const TOKEN_ENV: &str = "SKYELAB_MCP_TOKEN";

/// The thread whose agent is calling: the grant it was launched with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub thread_id: i64,
    /// The account the caller's agent runs under.
    pub account_id: String,
}

/// Where an outside client stands, as the app's settings say now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutsideState {
    /// The user approved it.
    Allowed,
    /// The user made it and hasn't approved it yet.
    Waiting,
    /// No such client (never made, denied or revoked), or its account is gone.
    Gone,
}

/// Answers tool calls. `Err` is shown to the agent as a tool error.
pub trait Host: Send + Sync {
    fn call(&self, caller: &Caller, tool: Tool) -> Result<Value, String>;

    /// Whether `caller`'s thread is one an outside app started (or a descendant of one): it gets only the local
    /// delegation tools.
    fn limited(&self, caller: &Caller) -> bool {
        let _ = caller;
        false
    }

    /// The token hash of outside client `id`, if the user made it and it is still there.
    fn outside_hash(&self, id: &str) -> Option<String> {
        let _ = id;
        None
    }

    fn outside_state(&self, id: &str) -> OutsideState {
        let _ = id;
        OutsideState::Gone
    }

    /// A waiting client said hello (`client_info` is what the app reported about itself, untrusted): the app may
    /// ask the user now.
    fn outside_hello(&self, id: &str, client_info: &Value) {
        let _ = (id, client_info);
    }

    /// A tool call from outside client `id`, already allowed and parsed by [`outside::parse`].
    fn call_outside(
        &self,
        id: &str,
        tool: Tool,
        granted: &dyn Fn() -> bool,
    ) -> Result<Value, String> {
        let _ = (id, tool, granted);
        Err("SkyeLab doesn't serve apps outside it here".into())
    }

    /// [`Host::call`], with `granted` saying whether the caller's grant still stands, so a long call (a wait) can
    /// stop once the agent is gone.
    fn call_granted(
        &self,
        caller: &Caller,
        tool: Tool,
        granted: &dyn Fn() -> bool,
    ) -> Result<Value, String> {
        let _ = granted;
        self.call(caller, tool)
    }
}

/// The command `claude` runs as the MCP server.
#[derive(Debug, Clone)]
pub struct Proxy {
    pub program: PathBuf,
    pub args: Vec<String>,
}
