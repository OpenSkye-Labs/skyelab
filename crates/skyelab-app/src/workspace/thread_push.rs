//! A record arriving in a thread: it updates the turn state and splices the timeline's rows.

use super::{ThreadView, ThreadViewEvent};
use crate::ui::motion::Appeared;
use crate::workspace::thread_find::FindHost as _;
use crate::workspace::thread_model::{Record, apply, limit_after, stamp_done};
use gpui::Context;

impl ThreadView {
    pub(in crate::workspace) fn push(&mut self, record: &Record, cx: &mut Context<Self>) {
        self.push_dated(record, crate::ui::now_ms(), cx);
    }

    /// Pushes a record made at `at_ms`: another machine's event keeps its own time, not when it got here.
    pub(in crate::workspace) fn push_dated(
        &mut self,
        record: &Record,
        at_ms: i64,
        cx: &mut Context<Self>,
    ) {
        if let Record::Agent(skyelab_agent::Event::Assistant { content }) = record {
            self.report_edits(content);
        }
        if matches!(record, Record::Prompt(_)) {
            self.note_switch(cx);
        }
        // A prompt with no turn running starts one (a steer or queued send joins it).
        if matches!(record, Record::Prompt(_) | Record::Steer(_)) {
            self.composer.extras.suggestion = None; // it guessed this message; the next turn brings its own
            self.composer.extras.suggestion_open = false;
            self.release.disarm();
            self.sent_before_resume(cx);
        }
        if matches!(record, Record::Agent(skyelab_agent::Event::Result { .. })) {
            self.composer.extras.suggestion_open = true;
        }
        if matches!(record, Record::Prompt(_)) && !self.turn_running() {
            self.turn_started_ms = Some(crate::ui::now_ms());
            self.asked_ms = None;
            self.tick_while_working(cx);
        }
        if let Record::Agent(skyelab_agent::Event::RateLimit { .. }) = record {
            cx.emit(ThreadViewEvent::UsageReported);
        }
        self.note_model(record, true);
        self.remember_default_model(record, cx);
        if matches!(record, Record::Agent(skyelab_agent::Event::Context { .. })) {
            self.note_context(record);
            cx.notify();
        }
        if crate::workspace::thread_details::fold_mcp(&mut self.details.mcp, record) {
            cx.notify();
        }
        self.new_session = super::composer::new_session_after(self.new_session, record);
        let limited = limit_after(self.limited, record);
        if limited != self.limited {
            self.limited = limited;
            cx.notify();
        }
        let old = self.items.len();
        let readers = self.lists.streamed_readers(record, &self.items);
        use skyelab_agent::timeline::fold::{Fold, fold_key, fold_key_of};
        let live = fold_key_of(&self.items, Fold::Live);
        if let Some(first) = apply(&mut self.items, record) {
            // A live row the reader opened stays open as its turn's finished line: the box doesn't snap shut.
            let done = self.items.len() - 1;
            if matches!(
                self.items.last(),
                Some(crate::workspace::thread_model::Item::Done { .. })
            ) && self.expanded.remove(&live)
            {
                self.expanded.insert(fold_key(&self.items, done));
            }
            if self.items.len() > old {
                let now = Appeared::now(cx);
                self.appeared = Some(arrived_from(self.appeared, old, record, now));
            }
            stamp_done(&mut self.items, at_ms);
            self.pause_while_asked();
            self.find_rows_changed();
            let rows = (first..old, self.items.len() - first);
            self.lists
                .splice_after(&readers, &self.items, rows.0, rows.1, cx);
            self.lists.reveal_ask(record);
            cx.notify();
        }
        self.track_record(record);
    }
}

/// How long rows a live record added count as new: their first draw comes a frame later, and a row first drawn long
/// after (scrolled to) is no longer new.
pub(super) const ARRIVED: std::time::Duration = std::time::Duration::from_secs(1);

/// The rows that just arrived once `record` added rows from `old` on. A turn's result (its divider) keeps the rows
/// that arrived just before it new: a whole reply and its result often land in one frame.
fn arrived_from(
    last: Option<(usize, crate::ui::motion::Appeared)>,
    old: usize,
    record: &Record,
    now: crate::ui::motion::Appeared,
) -> (usize, crate::ui::motion::Appeared) {
    match last {
        Some((at, when))
            if matches!(record, Record::Agent(skyelab_agent::Event::Result { .. }))
                && now.since(when) < ARRIVED =>
        {
            (at.min(old), when)
        }
        _ => (old, now),
    }
}
