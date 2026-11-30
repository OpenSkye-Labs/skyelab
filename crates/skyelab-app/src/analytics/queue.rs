//! The events waiting for the next batch: at most [`CAP`], the newest dropped past that, and taken whole.

use skyelab_core::analytics::Stamped;

/// How many events wait at most between batches.
pub(crate) const CAP: usize = 200;

pub(crate) struct Queue(Vec<Stamped>);

impl Queue {
    pub(crate) const fn new() -> Self {
        Self(Vec::new())
    }

    pub(crate) fn push(&mut self, e: Stamped) {
        if self.0.len() < CAP {
            self.0.push(e);
        }
    }

    /// Everything queued, leaving it empty: a batch that then fails to send is gone, never retried.
    pub(crate) fn take(&mut self) -> Vec<Stamped> {
        std::mem::take(&mut self.0)
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }
}
