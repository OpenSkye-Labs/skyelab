//! A terminal on another machine (1.13): a shell in one of that machine's projects (or a thread's worktree), whose
//! bytes go both ways as standard base64. The serving machine picks the folder, the account and the env; a client only
//! names a project, a thread and a script by id.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

/// The minor version that added `terminal_open` / `terminal_write` / `terminal_resize` / `terminal_close`,
/// [`crate::ServerMessage::Terminal`] and [`crate::Project::scripts`].
pub const TERMINALS_SINCE_MINOR: u32 = 13;
/// Most decoded bytes one `terminal_write` carries (a paste is split by the client).
pub const MAX_TERMINAL_INPUT: usize = 64 << 10;
/// Most terminals one device has open on a machine at once, across its connections.
pub const MAX_TERMINALS_PER_DEVICE: usize = 8;

/// A pushed terminal event, only to the connection that opened that terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TerminalEvent {
    /// Bytes the shell wrote, standard base64 (raw: a UTF-8 character can be split across two).
    Output { terminal_id: u64, data: String },
    /// The shell ended (or was closed); nothing more comes for this id.
    Exited { terminal_id: u64 },
}

impl TerminalEvent {
    pub fn output(terminal_id: u64, bytes: &[u8]) -> Self {
        Self::Output {
            terminal_id,
            data: STANDARD.encode(bytes),
        }
    }

    pub fn terminal_id(&self) -> u64 {
        match self {
            Self::Output { terminal_id, .. } | Self::Exited { terminal_id, .. } => *terminal_id,
        }
    }
}

/// Encodes input (or output) bytes for the wire.
pub fn terminal_data(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

/// Decodes `data`, refused when it isn't base64 or holds more than [`MAX_TERMINAL_INPUT`] bytes (checked before
/// decoding).
pub fn terminal_input(data: &str) -> Result<Vec<u8>, String> {
    // Base64 decodes to at most 3 bytes per 4 characters: refuse before allocating anything.
    if data.len() / 4 * 3 > MAX_TERMINAL_INPUT + 2 {
        return Err(format!(
            "terminal input is capped at {} KiB per write",
            MAX_TERMINAL_INPUT >> 10
        ));
    }
    let bytes = STANDARD
        .decode(data)
        .map_err(|_| "terminal input isn't base64".to_owned())?;
    match bytes.len() > MAX_TERMINAL_INPUT {
        true => Err(format!(
            "terminal input is capped at {} KiB per write",
            MAX_TERMINAL_INPUT >> 10
        )),
        false => Ok(bytes),
    }
}

/// A project script as another machine lists it (1.13): what it runs stays there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptRef {
    pub id: i64,
    pub name: String,
}
