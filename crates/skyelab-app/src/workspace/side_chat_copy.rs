//! What a side chat says about itself: its empty state and Bring back, in plain words.

use crate::ui::Button;
use crate::workspace::thread::ThreadView;

const PROMPT_HINT: &str =
    "Write a prompt below. The agent runs in this folder under its bound account.";
const SIDE_HINT: &str = "Ask a quick question here without interrupting the thread. This chat starts from the \
thread's recent messages and runs in the same folder and account, reading only. Bring back adds its last answer \
to the thread's next message.";
pub(in crate::workspace) const BRING_BACK: &str = "Adds this side chat's last answer to the main thread's next message, as a chip you can remove before sending.";

impl ThreadView {
    /// What an empty timeline says: a side chat explains itself and Bring back; a thread asks for a prompt.
    pub(in crate::workspace) fn empty_copy(&self, project: &str) -> (String, &'static str) {
        match &self.thread {
            Some(_) if self.is_side_chat() => ("A side chat about this thread".into(), SIDE_HINT),
            None => (format!("New thread in {project}"), PROMPT_HINT),
            Some(_) => ("Nothing here yet".into(), PROMPT_HINT),
        }
    }
}

/// The side chat header's Bring back, shown once there is an answer to bring (#260: alone and disabled, it filled an
/// otherwise empty header; the empty chat already says what it does).
pub(super) fn bring_back_button() -> Button {
    Button::new("side-chat-bring-back")
        .outline()
        .xsmall()
        .label("Bring back")
        .tooltip(BRING_BACK)
        .accessibility_description(BRING_BACK)
}
