//! Terminals this window opened on the machine (1.13): what each shell writes goes to its grid, and a lost
//! connection ends every one of them with a note in the pane (the machine killed them), never a frozen pane.

use base64::Engine as _;
use skyelab_protocol::TerminalEvent;
use skyelab_terminal::RemoteFeed;

use super::RemoteEnv;

impl RemoteEnv {
    /// Routes `terminal_id`'s output and end to `feed`, from before it is opened (output can beat the answer).
    pub fn add_terminal(&mut self, terminal_id: u64, feed: RemoteFeed) {
        self.terminals.insert(terminal_id, feed);
    }

    /// `terminal_id` still has a pane here (it didn't end or fail).
    pub fn has_terminal(&self, terminal_id: u64) -> bool {
        self.terminals.contains_key(&terminal_id)
    }

    /// Writes `note` into `terminal_id`'s pane; it keeps running.
    pub fn note_terminal(&self, terminal_id: u64, note: &str) {
        if let Some(feed) = self.terminals.get(&terminal_id) {
            feed.note(note);
        }
    }

    /// Ends `terminal_id` here with `note` (it failed to open, or was closed).
    pub fn end_terminal(&mut self, terminal_id: u64, note: &str) {
        if let Some(feed) = self.terminals.remove(&terminal_id) {
            feed.ended(note);
        }
    }

    pub(super) fn on_terminal(&mut self, ev: TerminalEvent) {
        match ev {
            TerminalEvent::Output { terminal_id, data } => {
                let feed = self.terminals.get(&terminal_id);
                // A chunk that isn't base64 is dropped: it came from a broken or hostile server.
                let bytes = base64::engine::general_purpose::STANDARD.decode(data);
                if let (Some(feed), Ok(bytes)) = (feed, bytes) {
                    feed.output(&bytes);
                }
            }
            TerminalEvent::Exited { terminal_id } => {
                self.end_terminal(terminal_id, "process exited")
            }
        }
    }

    /// The connection went (or the machine was turned off here): that machine ended every terminal it opened.
    pub(super) fn end_terminals(&mut self) {
        let note = format!(
            "the connection to {} was lost, so this terminal ended there",
            self.host.split('.').next().unwrap_or(&self.host)
        );
        for (_, feed) in self.terminals.drain() {
            feed.ended(&note);
        }
    }
}

impl Drop for RemoteEnv {
    /// Turned off, forgotten or its window closed: the client goes with it, and so do its terminals there.
    fn drop(&mut self) {
        self.end_terminals();
    }
}
