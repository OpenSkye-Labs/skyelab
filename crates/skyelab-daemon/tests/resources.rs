//! `subscribe_resources` (1.9): this machine's providers, accounts and usage now, then the whole set again after each
//! change, only on approved connections that asked for it.

mod common;

use std::sync::Arc;

use common::*;
use skyelab_daemon::testing::Peer;
use skyelab_daemon::{Backend, NotWired, Resources, StoreBackend};
use skyelab_protocol::{AccountInfo, Call, ErrorCode, MachineResources, Reply, ServerMessage};
use skyelab_store::Store;

fn with_account(label: &str) -> MachineResources {
    MachineResources {
        providers: vec![],
        accounts: vec![AccountInfo {
            id: "work".into(),
            label: label.into(),
            provider: "claude".into(),
            ..AccountInfo::default()
        }],
    }
}

fn served() -> (Resources, skyelab_daemon::Daemon) {
    let backend = StoreBackend::new(Store::open_in_memory().expect("store"), NotWired);
    let resources = backend.resources().expect("a store backend has resources");
    let backend: Arc<dyn Backend> = Arc::new(backend);
    let daemon = start(FakeTailnet::new(Peer::Own), backend, test_config());
    (resources, daemon)
}

fn subscribe(ws: &mut Client) -> MachineResources {
    send(ws, 2, Call::SubscribeResources);
    match recv(ws) {
        Some(ServerMessage::Response {
            id: 2,
            result: Reply::Resources(r),
        }) => r,
        other => panic!("expected the resources, got {other:?}"),
    }
}

#[test]
fn the_current_set_then_each_change_once() {
    let (resources, daemon) = served();
    resources.set(with_account("Work"));
    let mut ws = connect_hello(daemon.local_addrs()[0]);
    assert_eq!(subscribe(&mut ws), with_account("Work"));

    resources.set(with_account("Work")); // unchanged: nothing goes out
    resources.set(with_account("Renamed"));
    match recv(&mut ws) {
        Some(ServerMessage::Resources(r)) => assert_eq!(r, with_account("Renamed")),
        other => panic!("expected the pushed change, got {other:?}"),
    }
    // The connection still answers calls in order: no stray push came between.
    send(&mut ws, 3, Call::ListProjects);
    assert!(matches!(
        recv(&mut ws),
        Some(ServerMessage::Response { id: 3, .. })
    ));
}

#[test]
fn nothing_is_pushed_to_a_connection_that_did_not_subscribe() {
    let (resources, daemon) = served();
    let mut ws = connect_hello(daemon.local_addrs()[0]);
    resources.set(with_account("Work"));
    send(&mut ws, 3, Call::ListProjects);
    assert!(matches!(
        recv(&mut ws),
        Some(ServerMessage::Response { id: 3, .. })
    ));
}

#[test]
fn before_hello_it_is_refused() {
    let (_resources, daemon) = served();
    let mut ws = connect(daemon.local_addrs()[0]);
    send(&mut ws, 2, Call::SubscribeResources);
    assert_eq!(error_code(recv(&mut ws)), ErrorCode::HelloRequired);
}

#[test]
fn a_backend_without_resources_says_not_wired() {
    let daemon = start(
        FakeTailnet::new(Peer::Own),
        Arc::new(Counting::default()),
        test_config(),
    );
    let mut ws = connect_hello(daemon.local_addrs()[0]);
    send(&mut ws, 2, Call::SubscribeResources);
    assert_eq!(error_code(recv(&mut ws)), ErrorCode::NotWired);
}
