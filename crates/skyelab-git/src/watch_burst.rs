//! The debounce: when the folder watch calls back for a burst of events.

use super::{MAX_WAIT, QUIET};
use std::time::Instant;

/// The burst being collected: one callback per burst, due `QUIET` after its last event or `MAX_WAIT` after its first.
/// Times come from the caller, so the rule is tested without a clock (#216).
#[derive(Default)]
pub(super) struct Burst(Option<(Instant, Instant)>);

impl Burst {
    pub(super) fn event(&mut self, now: Instant) {
        self.0 = Some((self.0.map_or(now, |(first, _)| first), now));
    }

    /// When the callback is due; `None` while no burst is open.
    pub(super) fn due(&self) -> Option<Instant> {
        self.0
            .map(|(first, last)| (last + QUIET).min(first + MAX_WAIT))
    }

    /// Closes the burst when it is due at `now`: `true` means call back.
    pub(super) fn fire(&mut self, now: Instant) -> bool {
        let due = self.due().is_some_and(|d| now >= d);
        if due {
            self.0 = None;
        }
        due
    }
}
