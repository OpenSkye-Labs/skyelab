//! This machine's resources (protocol 1.9): the app sets them, each subscribed connection gets the newest.

use std::sync::Arc;

use skyelab_protocol::MachineResources;
use tokio::sync::watch;

/// The newest [`MachineResources`] and who watches them. Clones share one value.
#[derive(Clone)]
pub struct Resources(Arc<watch::Sender<MachineResources>>);

impl Default for Resources {
    fn default() -> Self {
        Self(Arc::new(watch::Sender::new(MachineResources::default())))
    }
}

impl Resources {
    /// Replaces the value; subscribed connections get it only when it differs from the last. Never blocks.
    pub fn set(&self, resources: MachineResources) {
        self.0.send_if_modified(|now| {
            let changed = *now != resources;
            if changed {
                *now = resources;
            }
            changed
        });
    }

    /// Whether any connection subscribed, so the app may skip rebuilding a value nobody reads.
    pub fn is_watched(&self) -> bool {
        self.0.receiver_count() > 0
    }

    /// The value now, and each change after it.
    pub(crate) fn subscribe(&self) -> watch::Receiver<MachineResources> {
        self.0.subscribe()
    }
}
