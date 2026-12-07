//! `/clear` (T3's): the thread's next send starts a new agent session, under the thread's own account, and what came
//! before stays visible above a "New session" divider. The divider is stored, so the fresh start survives a restart.

use super::thread::ThreadView;
use crate::workspace::thread_model::{Item, Record};
use gpui::Context;
use skyelab_agent::{Divider, Event};

/// Whether the next send starts a new session: a "New session" divider came after the last prompt.
pub(in crate::workspace) fn new_session_pending(items: &[Item]) -> bool {
    items
        .iter()
        .rev()
        .find_map(|i| match i {
            Item::Divider(Divider::NewSession) => Some(true),
            Item::Prompt(_) => Some(false),
            _ => None,
        })
        .unwrap_or(false)
}

impl ThreadView {
    /// Ends an idle agent and stores the divider; the next send launches without the old session. A running turn
    /// never gets here: the command waits in the queue like any other.
    pub(in crate::workspace) fn clear_session(&mut self, cx: &mut Context<Self>) {
        if self.remote.is_some() {
            self.composer.notice = Some("/clear runs on this machine's threads only.".into());
            return cx.notify();
        }
        if self.starting {
            self.composer.notice = Some("The agent is still starting; /clear once it runs.".into());
            return cx.notify();
        }
        if self.thread.is_none() || new_session_pending(&self.items) {
            return cx.notify(); // nothing sent yet: the first send starts a new session anyway
        }
        if self.session.is_some() {
            self.stop_requested = true; // `ended` records it stopped, not exited
            self.kill(cx);
        }
        self.save_now(Record::Agent(Event::Divider(Divider::NewSession)), cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_divider_after_the_last_prompt_starts_a_new_session() {
        let prompt = || Item::Prompt("hi".into());
        let divider = || Item::Divider(Divider::NewSession);
        assert!(!new_session_pending(&[]));
        assert!(!new_session_pending(&[prompt()]));
        assert!(new_session_pending(&[prompt(), divider()]));
        assert!(
            !new_session_pending(&[divider(), prompt()]),
            "the fresh session started"
        );
    }
}
