//! Messages sent while the agent works (T3's follow-up behavior): Settings → Chat picks whether Send queues them for
//! after the turn or steers them into it, and Cmd/Ctrl-Enter does the other. A slash command always waits, since
//! steering it would replace the task. Stopping a turn pauses the queue until Resume or the next send.

use skyelab_agent::Attachment;
use std::collections::VecDeque;

/// What a send does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SendMode {
    /// No turn runs: send it.
    Now,
    /// Hold it until the running turn ends.
    Queue,
    /// Into the running turn.
    Steer,
}

/// `steer` is what the send asked for (the follow-up setting, or its opposite); `running` is whether a turn runs now.
pub(crate) fn mode(running: bool, steer: bool, text: &str) -> SendMode {
    match (running, steer) {
        (false, _) => SendMode::Now,
        (true, true) if !text.trim_start().starts_with('/') => SendMode::Steer,
        (true, _) => SendMode::Queue,
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Queued {
    pub id: u64,
    pub text: String,
    pub attachments: Vec<Attachment>,
}

/// The waiting messages, oldest first.
#[derive(Debug, Default)]
pub(crate) struct Queue {
    items: VecDeque<Queued>,
    next_id: u64,
    /// The user stopped the turn: nothing drains until Resume or a new send.
    pub paused: bool,
}

impl Queue {
    pub(crate) fn push(&mut self, text: String, attachments: Vec<Attachment>) -> u64 {
        self.next_id += 1;
        self.items.push_back(Queued {
            id: self.next_id,
            text,
            attachments,
        });
        self.next_id
    }

    /// Takes message `id` out (to steer it, or because it was removed).
    pub(crate) fn take(&mut self, id: u64) -> Option<Queued> {
        let ix = self.items.iter().position(|q| q.id == id)?;
        self.items.remove(ix)
    }

    /// The next message once a turn ended.
    pub(crate) fn pop(&mut self) -> Option<Queued> {
        self.items.pop_front()
    }

    /// Puts back a message whose send was refused, first in line again.
    pub(crate) fn put_back(&mut self, q: Queued) {
        self.items.push_front(q);
    }

    /// Moves message `id` to the front (Send now on a command, which can't go into the turn).
    pub(crate) fn move_front(&mut self, id: u64) {
        if let Some(q) = self.take(id) {
            self.put_back(q);
        }
    }

    /// The oldest message's id (Send queued now).
    pub(crate) fn first(&self) -> Option<u64> {
        self.items.front().map(|q| q.id)
    }

    /// The newest message's id (Edit queued).
    pub(crate) fn last(&self) -> Option<u64> {
        self.items.back().map(|q| q.id)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Queued> {
        self.items.iter()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}
