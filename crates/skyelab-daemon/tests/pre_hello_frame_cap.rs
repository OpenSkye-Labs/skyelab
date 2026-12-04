//! The message cap is big enough for a 1.10 message's attachments, but only an approved connection gets it: before
//! hello the socket reads at most 64 KiB per message, so an unapproved peer can't make the daemon buffer megabytes.
mod common;

use std::sync::Arc;

use common::*;
use skyelab_daemon::Config;
use skyelab_daemon::testing::Peer;
use skyelab_protocol::{Reply, ServerMessage};

fn padded(id: u64, pad: usize) -> tungstenite::Message {
    tungstenite::Message::text(format!(
        r#"{{"id":{id},"method":"list_threads","params":{{"project_id":1}},"pad":"{}"}}"#,
        "x".repeat(pad)
    ))
}

fn daemon() -> skyelab_daemon::Daemon {
    let config = Config {
        max_message_bytes: Config::default().max_message_bytes,
        ..test_config()
    };
    start(
        FakeTailnet::new(Peer::Own),
        Arc::new(Counting::default()),
        config,
    )
}

#[test]
fn big_frame_before_hello_closes_the_connection() {
    let daemon = daemon();
    let mut ws = connect(daemon.local_addrs()[0]);
    let _ = ws.send(padded(2, 1 << 20));
    let first = recv(&mut ws);
    assert!(first.is_none(), "closed unread, never answered: {first:?}");
}

#[test]
fn an_approved_connection_takes_a_big_message() {
    let daemon = daemon();
    let mut ws = connect_hello(daemon.local_addrs()[0]);
    ws.send(padded(2, 1 << 20)).expect("send");
    let got = recv(&mut ws);
    assert!(
        matches!(
            got,
            Some(ServerMessage::Response {
                id: 2,
                result: Reply::Threads(_)
            })
        ),
        "a 1 MiB request after hello is read: {got:?}"
    );
}
