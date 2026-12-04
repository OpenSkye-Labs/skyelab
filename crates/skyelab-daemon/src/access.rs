//! Which device keys may use this machine: the user's approvals, the requests waiting for an answer, and the
//! keys turned down since the daemon started. Checked at hello, under one lock that a revoke also takes, so a
//! revoke can't miss a hello passing at the same moment.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use skyelab_core::DeviceScope;
use std::time::{Duration, Instant};

use skyelab_protocol::{device_code, device_key_hash, is_device_key};

use crate::peers::{Peers, lock_peers};

/// One approved device: a client install's key, on the tailnet node it was approved for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Approval {
    /// The node's Tailscale StableID, from whois.
    pub node_id: String,
    /// [`skyelab_protocol::device_key_hash`] of the client's key.
    pub key_hash: String,
}

/// A device that said hello with a key nobody approved yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessRequest {
    pub node_id: String,
    /// MagicDNS name, without the trailing dot.
    pub device: String,
    pub user: String,
    pub key_hash: String,
    /// What the device shows too, so the user can tell their own request from another.
    pub code: String,
}

/// Requests kept at once. A process that keeps making keys can't grow this; past the cap new ones are dropped.
pub(crate) const MAX_REQUESTS: usize = 16;
/// Requests kept per node; a newer one replaces the oldest.
const MAX_REQUESTS_PER_NODE: usize = 2;
/// Denials kept for the daemon's life; the oldest goes first.
const MAX_DENIED: usize = 64;
/// A request nobody answered is dropped after this long without a new try.
const REQUEST_TTL: Duration = Duration::from_secs(600);

#[derive(Default)]
pub(crate) struct Access {
    approved: Vec<Approval>,
    /// What each approval may do (1.11); one not listed has [`DeviceScope::defaults`].
    scopes: HashMap<Approval, Vec<DeviceScope>>,
    requests: Vec<(AccessRequest, Instant)>,
    denied: Vec<Approval>,
    /// Shells each device started here (1.13) that aren't reaped yet: a closed one counts against its cap until it
    /// is gone.
    pub(crate) live_terminals: HashMap<Approval, usize>,
}

pub(crate) type SharedAccess = Arc<Mutex<Access>>;

pub(crate) fn lock(access: &SharedAccess) -> MutexGuard<'_, Access> {
    access.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Who whois said is on the other end.
pub(crate) struct Who {
    pub(crate) peer_id: u64,
    pub(crate) node_id: String,
    pub(crate) device: String,
    pub(crate) user: String,
    /// Cancelled when this connection is revoked or disconnected.
    pub(crate) gate: crate::CallGate,
}

pub(crate) enum Verdict {
    Approved,
    NotApproved,
    Denied,
}

impl Access {
    /// An approval given no scopes gets [`DeviceScope::defaults`], as an approval saved before scopes existed.
    pub(crate) fn new(approved: Vec<Approval>, scopes: Vec<(Approval, Vec<DeviceScope>)>) -> Self {
        let mut scopes: HashMap<_, _> = scopes.into_iter().collect();
        for a in &approved {
            scopes
                .entry(a.clone())
                .or_insert_with(DeviceScope::defaults);
        }
        Self {
            approved,
            scopes,
            ..Self::default()
        }
    }

    /// Fails closed: an approval missing from the map (dropped by `set_scopes` while a revoke lands) may do nothing.
    pub(crate) fn scopes_of(&self, approval: &Approval) -> Vec<DeviceScope> {
        self.scopes.get(approval).cloned().unwrap_or_default()
    }

    fn expire(&mut self) {
        self.requests
            .retain(|(_, seen)| seen.elapsed() < REQUEST_TTL);
    }

    pub(crate) fn requests(&mut self) -> Vec<AccessRequest> {
        self.expire();
        self.requests.iter().map(|(r, _)| r.clone()).collect()
    }
}

/// Hello's check. An approved key is recorded on the peer while the lock is held, so [`set_approved`] sees it.
pub(crate) fn check(access: &SharedAccess, peers: &Peers, who: &Who, key: Option<&str>) -> Verdict {
    let Some(key) = key.filter(|k| is_device_key(k)) else {
        return Verdict::NotApproved;
    };
    let wanted = Approval {
        node_id: who.node_id.clone(),
        key_hash: device_key_hash(key),
    };
    let mut access = lock(access);
    if access.denied.contains(&wanted) {
        return Verdict::Denied;
    }
    if access.approved.contains(&wanted) {
        if let Some(entry) = lock_peers(peers).get_mut(&who.peer_id) {
            entry.approval = Some(wanted);
        }
        return Verdict::Approved;
    }
    access.expire();
    let now = Instant::now();
    // A node that keeps making keys only replaces its own requests, so it can't push other devices off the list.
    let known = access
        .requests
        .iter()
        .any(|(r, _)| r.node_id == wanted.node_id && r.key_hash == wanted.key_hash);
    let from_node: Vec<usize> = (0..access.requests.len())
        .filter(|&i| access.requests[i].0.node_id == wanted.node_id)
        .collect();
    if !known && from_node.len() >= MAX_REQUESTS_PER_NODE {
        access.requests.remove(from_node[0]);
    }
    let full = access.requests.len() >= MAX_REQUESTS;
    match access
        .requests
        .iter_mut()
        .find(|(r, _)| r.node_id == wanted.node_id && r.key_hash == wanted.key_hash)
    {
        Some((_, seen)) => *seen = now,
        None if full => eprintln!(
            "skyelab-daemon: not listing a request from {:?}: {MAX_REQUESTS} already wait",
            who.device
        ),
        None => access.requests.push((
            AccessRequest {
                code: device_code(&wanted.key_hash),
                node_id: wanted.node_id,
                device: who.device.clone(),
                user: who.user.clone(),
                key_hash: wanted.key_hash,
            },
            now,
        )),
    }
    Verdict::NotApproved
}

/// Replaces the approvals and closes every connection whose approval is no longer among them.
pub(crate) fn set_approved(access: &SharedAccess, peers: &Peers, approved: Vec<Approval>) {
    let mut access = lock(access);
    access.requests.retain(|(r, _)| {
        !approved
            .iter()
            .any(|a| a.node_id == r.node_id && a.key_hash == r.key_hash)
    });
    access.denied.retain(|d| !approved.contains(d));
    for entry in lock_peers(peers).values() {
        if entry
            .approval
            .as_ref()
            .is_some_and(|a| !approved.contains(a))
        {
            entry.gate.cancel();
            // notify_one keeps the wakeup if the serve loop isn't waiting right now.
            entry.kick.notify_one();
        }
    }
    // A device approved just now without scopes gets the defaults; one that left takes its scopes with it.
    let before = std::mem::take(&mut access.approved);
    access.scopes.retain(|a, _| approved.contains(a));
    for a in approved.iter().filter(|a| !before.contains(a)) {
        access
            .scopes
            .entry(a.clone())
            .or_insert_with(DeviceScope::defaults);
    }
    access.approved = approved;
}

/// Replaces every device's scopes. A connection whose device gained or lost Run threads is closed (its calls already
/// read are refused): the client reconnects and subscribes again, so its shell and resources streams stop and start
/// with the scope. Other scopes apply to its next call without closing it.
pub(crate) fn set_scopes(
    access: &SharedAccess,
    peers: &Peers,
    scopes: Vec<(Approval, Vec<DeviceScope>)>,
) {
    // Declared first, so it drops last: its shells end after every lock below is let go (ending one counts it out
    // under the access lock, on this thread when no end thread can start).
    let mut ended = Vec::new();
    let mut access = lock(access);
    let new: HashMap<_, _> = scopes.into_iter().collect();
    let operates = |m: &HashMap<Approval, Vec<DeviceScope>>, a: &Approval| {
        m.get(a)
            .is_some_and(|s| s.contains(&DeviceScope::OperateThreads))
    };
    let terminal = |m: &HashMap<Approval, Vec<DeviceScope>>, a: &Approval| {
        m.get(a).is_some_and(|s| s.contains(&DeviceScope::Terminal))
    };
    for entry in lock_peers(peers).values_mut() {
        if let Some(a) = &entry.approval
            && operates(&access.scopes, a) != operates(&new, a)
        {
            entry.gate.cancel();
            entry.kick.notify_one();
        }
        // Terminal went off: its shells end now (each drop kills one on a thread of its own), even a silent one.
        if let Some(a) = &entry.approval
            && !terminal(&new, a)
        {
            ended.push(std::mem::take(&mut entry.terminals));
        }
    }
    access.scopes = new;
}

pub(crate) fn deny(access: &SharedAccess, node_id: &str, key_hash: &str) {
    let denied = Approval {
        node_id: node_id.to_owned(),
        key_hash: key_hash.to_owned(),
    };
    let mut access = lock(access);
    access
        .requests
        .retain(|(r, _)| !(r.node_id == node_id && r.key_hash == key_hash));
    if !access.denied.contains(&denied) {
        if access.denied.len() >= MAX_DENIED {
            access.denied.remove(0);
        }
        access.denied.push(denied);
    }
}
