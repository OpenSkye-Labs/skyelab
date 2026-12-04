//! A terminal on the environment (protocol 1.13): a shell in one of its projects (or a thread's worktree), under the
//! account that folder is bound to there. Output and the end arrive as [`crate::Update::Terminal`].

use skyelab_protocol::{Call, MAX_TERMINAL_INPUT, TERMINALS_SINCE_MINOR, terminal_data};

use crate::{Client, Pending, ok};

/// Where a new terminal starts on the environment: a project, optionally one of its threads' folders, and a
/// project script to run in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalTarget {
    pub project_id: i64,
    pub thread_id: Option<i64>,
    pub script_id: Option<i64>,
}

impl Client {
    /// Opens a terminal there named `terminal_id` (see [`Client::next_terminal_id`]), `cols` × `rows` cells.
    /// Its output may arrive before this answers. Needs this device's terminal scope there; an environment older
    /// than 1.13 is never asked: it fails here with a `NotWired` error that says to update SkyeLab there. The
    /// terminal ends with this connection: a reconnect never brings it back.
    pub fn terminal_open(
        &self,
        terminal_id: u64,
        target: TerminalTarget,
        cols: u16,
        rows: u16,
    ) -> Pending<()> {
        if let Some(refused) = self.older_than(TERMINALS_SINCE_MINOR, "terminals") {
            return refused;
        }
        let call = Call::TerminalOpen {
            terminal_id,
            project_id: target.project_id,
            thread_id: target.thread_id,
            script_id: target.script_id,
            cols,
            rows,
        };
        self.call(call, ok)
    }

    /// Types `bytes` into it, split into writes the environment takes. Answers with the last write's result.
    pub fn terminal_write(&self, terminal_id: u64, bytes: &[u8]) -> Pending<()> {
        let mut last = None;
        for chunk in bytes.chunks(MAX_TERMINAL_INPUT) {
            let data = terminal_data(chunk);
            last = Some(self.call(Call::TerminalWrite { terminal_id, data }, ok));
        }
        last.unwrap_or_else(|| Pending::ready(Ok(())))
    }

    pub fn terminal_resize(&self, terminal_id: u64, cols: u16, rows: u16) -> Pending<()> {
        let call = Call::TerminalResize {
            terminal_id,
            cols,
            rows,
        };
        self.call(call, ok)
    }

    /// Ends its shell there; its `exited` still arrives.
    pub fn terminal_close(&self, terminal_id: u64) -> Pending<()> {
        self.call(Call::TerminalClose { terminal_id }, ok)
    }

    /// A terminal id no other terminal of this client used.
    pub fn next_terminal_id(&self) -> u64 {
        self.next_terminal
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }
}
