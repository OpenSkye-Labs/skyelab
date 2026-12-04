//! Starts and follow-ups carrying the composer's choices (1.10).

use skyelab_protocol::{Call, Reply, TurnOptions};

use crate::{Client, Pending, ok, too_old};

impl Client {
    /// A start with the composer's model, effort, mode and attachments (1.10). Options an older machine would drop
    /// are refused here instead; empty ones go out as a plain start.
    pub fn start_thread_with(
        &self,
        project_id: i64,
        prompt: impl Into<String>,
        options: TurnOptions,
    ) -> Pending<i64> {
        let Some(options) = self.options_for(options) else {
            return self.too_old_for_options();
        };
        let prompt = prompt.into();
        let call = Call::StartThread {
            project_id,
            prompt,
            options,
        };
        self.call(call, |r| match r {
            Reply::ThreadStarted { thread_id } => Some(thread_id),
            _ => None,
        })
    }

    /// A follow-up with the composer's choices, as [`Client::start_thread_with`].
    pub fn send_message_with(
        &self,
        thread_id: i64,
        text: impl Into<String>,
        options: TurnOptions,
    ) -> Pending<()> {
        let Some(options) = self.options_for(options) else {
            return self.too_old_for_options();
        };
        let text = text.into();
        let call = Call::SendMessage {
            thread_id,
            text,
            options,
        };
        self.call(call, ok)
    }

    /// `Some(None)` for empty options (any machine takes the call), `Some(Some(o))` for a 1.10 machine, `None` when
    /// the machine is older (or not known yet) and would run the thread without them.
    fn options_for(&self, options: TurnOptions) -> Option<Option<TurnOptions>> {
        if options.is_empty() {
            return Some(None);
        }
        // A new worktree there (1.12) is a choice a 1.10 machine would drop as well.
        // So is its base (1.14): an older machine would start the worktree from its current branch instead.
        let needs = match (options.worktree_base.is_some(), options.worktree) {
            (true, _) => skyelab_protocol::GIT_MORE_SINCE_MINOR,
            (false, true) => skyelab_protocol::GIT_SINCE_MINOR,
            (false, false) => skyelab_protocol::TURN_OPTIONS_SINCE_MINOR,
        };
        let old = self.hello().is_none_or(|h| h.protocol.minor < needs);
        (!old).then_some(Some(options))
    }

    fn too_old_for_options<T>(&self) -> Pending<T> {
        let (tx, rx) = flume::bounded(1);
        let _ = tx.send(Err(too_old(
            &self.host,
            "model, mode and attachment choices",
        )));
        Pending(rx)
    }
}
