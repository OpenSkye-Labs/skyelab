//! Every connected machine's resources (protocol 1.9): each [`RemoteEnv`] subscribes when it connects and keeps its
//! machine's entry in the app's one [`Machines`] book, which the Usage dialog, Settings and the composer read.

use std::collections::{BTreeMap, HashMap};

use gpui::{App, AppContext as _, Context, Entity, EntityId, Global};
use skyelab_protocol::MachineResources;

use super::RemoteEnv;

/// Connected machines' resources by MagicDNS name. Two windows linked to one machine each keep an entry; any one
/// stands for the machine, and it leaves once the last disconnects.
#[derive(Default)]
pub struct Machines {
    by_host: BTreeMap<String, HashMap<EntityId, MachineResources>>,
}

struct Shared(Entity<Machines>);
impl Global for Shared {}

impl Machines {
    /// The app's one book, made on first use.
    pub fn shared(cx: &mut App) -> Entity<Self> {
        if let Some(s) = cx.try_global::<Shared>() {
            return s.0.clone();
        }
        let entity = cx.new(|_| Self::default());
        cx.set_global(Shared(entity.clone()));
        entity
    }

    /// Every connected machine's, by name.
    pub fn all(&self) -> impl Iterator<Item = (&str, &MachineResources)> {
        self.by_host
            .iter()
            .filter_map(|(host, by)| Some((host.as_str(), by.values().next()?)))
    }

    fn has(&self, host: &str, writer: EntityId) -> bool {
        self.by_host
            .get(host)
            .is_some_and(|by| by.contains_key(&writer))
    }

    /// Sets (or with `None` drops) what the connection `writer` says `host` has.
    pub fn put(
        &mut self,
        host: &str,
        writer: EntityId,
        resources: Option<MachineResources>,
        cx: &mut Context<Self>,
    ) {
        let by = self.by_host.entry(host.to_owned()).or_default();
        let changed = match resources {
            Some(r) => by.insert(writer, r.clone()).as_ref() != Some(&r),
            None => by.remove(&writer).is_some(),
        };
        if by.is_empty() {
            self.by_host.remove(host);
        }
        if changed {
            cx.notify();
        }
    }
}

impl RemoteEnv {
    /// Asks a 1.9 machine for its resources; later changes arrive as [`skyelab_client::Update::Resources`]. An older
    /// machine (or one that doesn't share them) is simply left out of the book.
    pub(super) fn subscribe_resources(&mut self, cx: &mut Context<Self>) {
        if !self.speaks(skyelab_protocol::RESOURCES_SINCE_MINOR) {
            return;
        }
        let pending = self.client.subscribe_resources();
        self._resources = Some(cx.spawn(async move |this, cx| {
            if let Ok(resources) = pending.recv_async().await {
                let _ = this.update(cx, |this, cx| {
                    // A push can land before the reply (another queue): the reply is then older, keep the push.
                    let (host, me) = (this.host.clone(), cx.entity_id());
                    let pushed = Machines::shared(cx).read(cx).has(&host, me);
                    if !pushed {
                        this.got_resources(Some(resources), cx);
                    }
                });
            }
        }));
    }

    /// Records (or with `None` forgets) this machine's resources; only while connected.
    pub(super) fn got_resources(
        &mut self,
        resources: Option<MachineResources>,
        cx: &mut Context<Self>,
    ) {
        let resources = resources.filter(|_| self.state == super::ConnState::Connected);
        let (host, me) = (self.host.clone(), cx.entity_id());
        Machines::shared(cx).update(cx, |m, cx| m.put(&host, me, resources, cx));
    }
}

#[cfg(test)]
#[path = "environment_resources_test.rs"]
mod tests;
