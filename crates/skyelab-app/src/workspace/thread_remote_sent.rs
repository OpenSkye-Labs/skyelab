//! A remote thread's sent message chips (#326, 1.15): the other machine keeps them, and its events carry them.

use crate::workspace::sent_message::Owed;
use crate::workspace::thread::ThreadView;
use gpui::Context;

/// How long after a pushed prompt row its chips are fetched (`remote_sent`).
const SENT_AFTER: std::time::Duration = std::time::Duration::from_secs(1);

impl ThreadView {
    /// The chips and file names a prompt row (`record`, just pushed) was sent with there (1.15): from its event, else, for a
    /// row pushed as it was stored (before them), from one fetch of that event a moment later.
    pub(super) fn remote_sent(
        &mut self,
        event: &skyelab_client::ThreadEvent,
        record: &crate::workspace::thread_model::Record,
        cx: &mut Context<Self>,
    ) {
        use crate::workspace::thread_model::Record;
        let (Record::Prompt(text) | Record::Steer(text)) = record else {
            return;
        };
        use crate::workspace::sent_message::SentMessages;
        let nth = SentMessages::last_nth(&self.items, text);
        if let Some(meta) = meta(event.sent.as_deref()) {
            self.sent.put(text, nth, meta);
            return crate::workspace::thread_find::FindHost::find_rows_changed(self);
        }
        let Some(link) = self.remote.as_ref() else {
            return;
        };
        let speaks = link.env.read(cx).speaks(skyelab_protocol::SENT_SINCE_MINOR);
        // A fetched row (a replay) already had them if there were any; only a pushed one went out before them.
        if speaks && event.pushed {
            self.fetch_sent((event.seq, text.to_owned(), nth), SENT_AFTER, cx);
        }
    }

    /// Fetches again the chips a dropped connection kept from this view, once it is connected again.
    pub(super) fn remote_sent_retry(&mut self, cx: &mut Context<Self>) {
        if self.sent.owed.is_empty() || !self.remote_connected(cx) {
            return;
        }
        for owed in std::mem::take(&mut self.sent.owed) {
            self.fetch_sent(owed, std::time::Duration::ZERO, cx);
        }
    }

    /// One fetch of event `seq` after `after`, for its chips; one the connection dropped is owed for the reconnect.
    fn fetch_sent(
        &mut self,
        (seq, text, nth): Owed,
        after: std::time::Duration,
        cx: &mut Context<Self>,
    ) {
        let Some(thread_id) = self.remote.as_ref().and_then(|l| l.thread_id) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            // The sending side keeps them right after the row; one fetch after that, never a poll.
            cx.background_executor().timer(after).await;
            let pending = this.update(cx, |this, _| {
                (this.remote.as_ref()).map(|l| l.client.thread_events_since(thread_id, seq - 1))
            });
            let Ok(Some(pending)) = pending else {
                return;
            };
            let events = match pending.recv_async().await {
                Ok(events) => events,
                // Only a dropped connection is owed: the env's next change once it is back retries it.
                Err(skyelab_client::Error::NotConnected | skyelab_client::Error::Stopped) => {
                    let _ = this.update(cx, |this, _| this.sent.owed.push((seq, text, nth)));
                    return;
                }
                Err(_) => return,
            };
            let sent = events
                .into_iter()
                .find(|e| e.seq == seq)
                .and_then(|e| e.sent);
            if let Some(meta) = meta(sent.as_deref()) {
                let _ = this.update(cx, |this, cx| {
                    this.sent.put(&text, nth, meta);
                    crate::workspace::thread_find::FindHost::find_rows_changed(this);
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

fn meta(sent: Option<&str>) -> Option<crate::workspace::sent_message::SentMeta> {
    sent.and_then(|m| serde_json::from_str(m).ok())
}
