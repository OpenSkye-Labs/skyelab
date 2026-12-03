//! Debug builds only: a daemon posing as an older minor (`SKYELAB_VERIFY_PROTOCOL_MINOR`) says so in hello, and
//! posing as a newer one is refused. Its own test binary: the pose holds for the whole process.
#![cfg(debug_assertions)]

mod common;

use std::sync::Arc;

use common::*;
use skyelab_daemon::pose_protocol_minor;
use skyelab_daemon::testing::Peer;
use skyelab_protocol::{Reply, ServerMessage, VERSION};

#[test]
fn hello_says_the_posed_minor_and_a_newer_one_is_refused() {
    assert!(pose_protocol_minor(VERSION.minor + 1).is_err());
    pose_protocol_minor(VERSION.minor - 1).expect("an older minor");
    pose_protocol_minor(VERSION.minor - 1).expect("the same one again");
    assert!(
        pose_protocol_minor(VERSION.minor - 2).is_err(),
        "a different second one"
    );
    let daemon = start(
        FakeTailnet::new(Peer::Own),
        Arc::new(Counting::default()),
        test_config(),
    );
    let mut ws = connect(daemon.local_addrs()[0]);
    match hello_with(&mut ws, VERSION) {
        Some(ServerMessage::Response {
            result: Reply::Hello(hello),
            ..
        }) => {
            assert_eq!(hello.protocol.major, VERSION.major);
            assert_eq!(hello.protocol.minor, VERSION.minor - 1);
        }
        other => panic!("expected hello, got {other:?}"),
    }
}
