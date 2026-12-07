//! `/clear` (T3's): the thread's next send starts a new agent session, under the thread's own account, and what came
//! before stays visible above a "New session" divider. The divider is stored, so the fresh start survives a restart.

use super::thread::ThreadView;
use crate::workspace::thread_model::Record;
use gpui::Context;
use skyelab_agent::{Divider, Event};

/// Whether the next start is a new session once `record` arrives: a "New session" divider sets it, and only the next
/// agent's own init clears it. A prompt doesn't, so a start that fails before init never resumes the cleared session.
pub(in crate::workspace) fn new_session_after(pending: bool, record: &Record) -> bool {
    match record {
        Record::Agent(Event::Divider(Divider::NewSession)) => true,
        Record::Agent(Event::Init { .. }) => false,
        _ => pending,
    }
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
        if self.thread.is_none() || self.new_session {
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
    fn only_the_next_init_ends_a_pending_new_session() {
        let fold = |records: &[Record]| records.iter().fold(false, new_session_after);
        let prompt = || Record::Prompt("hi".into());
        let divider = || Record::Agent(Event::Divider(Divider::NewSession));
        let init = || {
            Record::Agent(Event::Init {
                session_id: "s2".into(),
                model: String::new(),
            })
        };
        assert!(!fold(&[]));
        assert!(!fold(&[prompt()]));
        assert!(fold(&[prompt(), divider()]));
        // The next prompt is stored before its agent starts: a launch that fails there still starts fresh next time.
        assert!(
            fold(&[divider(), prompt()]),
            "a prompt alone isn't the new session"
        );
        assert!(
            !fold(&[divider(), prompt(), init()]),
            "the new session started"
        );
    }
}
