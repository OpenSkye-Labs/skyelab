//! Review proofs (R5): pushes respect scopes, an unlisted approval gets nothing, home can't be bound remotely,
//! hidden folders can't be browsed into, and existence outside the roots isn't revealed.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::*;
use skyelab_core::DeviceScope;
use skyelab_daemon::testing::{FakeTailnet, Peer, approvals};
use skyelab_daemon::{Backend, NotWired, StoreBackend};
use skyelab_protocol::{Call, ErrorCode, ServerMessage, ThreadEvent};
use skyelab_store::Store;

fn home_backend(home: &std::path::Path) -> Arc<dyn Backend> {
    Arc::new(
        StoreBackend::new(Store::open_in_memory().expect("store"), NotWired)
            .with_home(Some(home.to_owned())),
    )
}

#[test]
fn a_device_without_operate_threads_gets_no_pushed_thread_events() {
    let mut config = test_config();
    config.scopes = vec![(approvals()[0].clone(), vec![DeviceScope::BrowseFolders])];
    let daemon = start(
        FakeTailnet::new(Peer::Own),
        store_backend(Store::open_in_memory().expect("store")),
        config,
    );
    let mut ws = connect_hello(daemon.local_addrs()[0]);
    daemon.push_event(ThreadEvent {
        thread_id: 3,
        seq: 1,
        kind: "assistant".into(),
        payload_json: r#"{"text":"secret reply"}"#.into(),
        created_at: 1,
    });
    std::thread::sleep(Duration::from_millis(200));
    send(&mut ws, 2, Call::ListProjects);
    match recv(&mut ws) {
        Some(ServerMessage::Error { id: Some(2), .. }) => {}
        other => panic!("LEAK: {other:?}"),
    }
}

#[test]
fn an_approval_dropped_from_the_scope_map_gets_nothing() {
    let mut config = test_config();
    config.scopes = vec![(approvals()[0].clone(), vec![DeviceScope::OperateThreads])];
    let daemon = start(
        FakeTailnet::new(Peer::Own),
        store_backend(Store::open_in_memory().expect("store")),
        config,
    );
    let mut ws = connect_hello(daemon.local_addrs()[0]);
    daemon.set_scopes(vec![]); // the revoke window: scopes replaced, approval not yet removed
    send(&mut ws, 2, Call::ListProjects);
    // Refused, or closed outright (Run threads went with it); never answered.
    match recv(&mut ws) {
        None => {}
        Some(ServerMessage::Error { error, .. }) => assert_eq!(error.code, ErrorCode::NotPermitted),
        other => panic!("FAIL-OPEN: {other:?}"),
    }
}

fn ask(daemon: &skyelab_daemon::Daemon, call: Call) -> ErrorCode {
    let mut ws = connect_hello(daemon.local_addrs()[0]);
    send(&mut ws, 2, call);
    error_code(recv(&mut ws))
}

#[test]
fn home_hidden_folders_and_outside_existence_are_refused_alike() {
    let home = tempfile::tempdir().expect("home");
    std::fs::create_dir_all(home.path().join(".claude-work/projects/-Users-me-client"))
        .expect("mkdir");
    let mut config = test_config();
    config.scopes = vec![(
        approvals()[0].clone(),
        vec![DeviceScope::BrowseFolders, DeviceScope::AddProjects],
    )];
    let daemon = start(
        FakeTailnet::new(Peer::Own),
        home_backend(home.path()),
        config,
    );
    let add = |p: &str| Call::AddProject {
        path: p.into(),
        account_id: Some("work".into()),
    };
    assert_eq!(ask(&daemon, add("~")), ErrorCode::NotPermitted, "HOME");
    assert_eq!(ask(&daemon, add("~/")), ErrorCode::NotPermitted, "HOME/");
    let browse = |p: &str| Call::BrowseFolder { path: p.into() };
    assert_eq!(
        ask(&daemon, browse("~/.claude-work/projects/")),
        ErrorCode::NotPermitted,
        "HIDDEN"
    );
    let outside = tempfile::tempdir().expect("outside");
    let real = std::fs::canonicalize(outside.path()).expect("canon");
    let exists = ask(&daemon, browse(&format!("{}/", real.display())));
    let missing = ask(&daemon, browse(&format!("{}/nope/", real.display())));
    assert_eq!(exists, missing, "EXISTENCE ORACLE");
    // Inside a root, a missing folder still says so.
    assert_eq!(ask(&daemon, browse("~/nope/")), ErrorCode::NotFound);
}
