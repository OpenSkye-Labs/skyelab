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

/// Sends each chunk after the one before it was answered, and stops at the first error.
async fn in_order<'a>(
    chunks: impl Iterator<Item = &'a [u8]>,
    mut send: impl FnMut(&'a [u8]) -> Pending<()>,
) -> Result<(), crate::Error> {
    for chunk in chunks {
        send(chunk).recv_async().await?;
    }
    Ok(())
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

    /// Types `bytes` into it, split into writes the environment takes, each sent once the one before it was taken.
    /// The first refusal (the shell stopped reading, say) fails the whole write and nothing after it is sent, so a
    /// paste never arrives with a piece missing from its middle.
    pub async fn terminal_write(&self, terminal_id: u64, bytes: &[u8]) -> Result<(), crate::Error> {
        in_order(bytes.chunks(MAX_TERMINAL_INPUT), |chunk| {
            let data = terminal_data(chunk);
            self.call(Call::TerminalWrite { terminal_id, data }, ok)
        })
        .await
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

#[cfg(test)]
mod tests {
    use super::in_order;
    use crate::{Error, Pending};
    use skyelab_protocol::{ErrorCode, RpcError};

    #[test]
    fn a_refused_chunk_fails_the_write_and_nothing_after_it_is_sent() {
        let chunks: [&[u8]; 3] = [b"one", b"two", b"three"];
        let mut sent = Vec::new();
        let result = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime")
            .block_on(in_order(chunks.into_iter(), |c| {
                sent.push(c.to_vec());
                Pending::ready(match c {
                    b"two" => Err(Error::Rpc(RpcError::new(
                        ErrorCode::TooManyRequests,
                        "full",
                    ))),
                    _ => Ok(()),
                })
            }));
        assert!(matches!(result, Err(Error::Rpc(e)) if e.code == ErrorCode::TooManyRequests));
        assert_eq!(
            sent,
            [b"one".to_vec(), b"two".to_vec()],
            "the third chunk never went"
        );
    }
}
