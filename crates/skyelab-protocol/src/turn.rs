//! What a thread's start or follow-up carries besides its text (1.10): the composer's model, effort and permission
//! mode, and its attachments. The serving machine checks every value against its own providers and runs the thread
//! under its own folder binding: nothing here names an account.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

/// The minor version that added `options` to `start_thread` / `send_message` and `Project::provider`.
pub const TURN_OPTIONS_SINCE_MINOR: u32 = 10;
/// Most attachments one message carries over the wire; the composer holds a thread on another machine to it.
pub const MAX_WIRE_ATTACHMENTS: usize = 10;
/// Most decoded bytes all of one message's attachments add up to. Base64 makes that about 5.4 MB on the wire, under
/// the daemon's message cap.
pub const MAX_WIRE_ATTACHMENT_BYTES: usize = 4 << 20;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnOptions {
    /// A model id from that machine's resources (`ModelOption::id`); `None`: the account's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// One of that model's `efforts`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// One of the provider's `permission_modes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<WireAttachment>,
    /// A new thread runs in its own new worktree there (1.12); ignored on a follow-up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub worktree: bool,
    /// The local branch there that new worktree starts from (1.14), as "From <branch>" picks it; `None`: its current
    /// branch. That machine takes only one of its own local branches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree_base: Option<String>,
}

/// One attached file: its name and its bytes as standard base64.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireAttachment {
    pub name: String,
    pub data: String,
}

impl WireAttachment {
    pub fn new(name: impl Into<String>, bytes: &[u8]) -> Self {
        Self {
            name: name.into(),
            data: STANDARD.encode(bytes),
        }
    }
}

impl TurnOptions {
    /// Nothing but the text: a call an older machine can take as it is.
    pub fn is_empty(&self) -> bool {
        self.model.is_none()
            && self.effort.is_none()
            && self.mode.is_none()
            && self.attachments.is_empty()
            && !self.worktree
            && self.worktree_base.is_none()
    }

    /// The attachments as (file name, bytes), refused whole when there are too many, they add up to more than
    /// [`MAX_WIRE_ATTACHMENT_BYTES`] (checked before decoding), one isn't base64, or one has no file name. Names lose
    /// any folder part, control and invisible characters, and anything past 120 characters.
    pub fn decoded(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
        if self.attachments.len() > MAX_WIRE_ATTACHMENTS {
            return Err(format!(
                "a message can carry up to {MAX_WIRE_ATTACHMENTS} files"
            ));
        }
        // Base64 decodes to at most 3 bytes per 4 characters: refuse before allocating anything.
        let estimate: usize = self.attachments.iter().map(|a| a.data.len() / 4 * 3).sum();
        if estimate > MAX_WIRE_ATTACHMENT_BYTES + 3 * self.attachments.len() {
            return Err(too_large());
        }
        let mut total = 0;
        let mut out = Vec::with_capacity(self.attachments.len());
        for a in &self.attachments {
            let name = file_name(&a.name).ok_or("an attachment has no file name")?;
            let bytes = STANDARD
                .decode(a.data.as_bytes())
                .map_err(|_| format!("{name} isn't readable"))?;
            total += bytes.len();
            if total > MAX_WIRE_ATTACHMENT_BYTES {
                return Err(too_large());
            }
            out.push((name, bytes));
        }
        Ok(out)
    }
}

fn too_large() -> String {
    format!(
        "attachments to another machine can add up to {} MB",
        MAX_WIRE_ATTACHMENT_BYTES >> 20
    )
}

/// The last path component, without control or invisible characters, at most 120 characters; `None` when nothing is
/// left.
fn file_name(name: &str) -> Option<String> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    // No control, bidi or zero-width characters: a name can't pretend to end in another extension.
    let clean = crate::resources::clean(last);
    let clean = clean.trim();
    (!clean.is_empty() && clean != "." && clean != "..").then(|| clean.to_owned())
}
