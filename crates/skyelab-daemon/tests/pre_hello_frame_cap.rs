//! The message cap is big enough for a 1.10 message's attachments, but only an approved connection gets it: a large
//! frame before hello ends the connection.
mod common;

use std::sync::Arc;

use common::*;
use skyelab_daemon::Config;
use skyelab_daemon::testing::Peer;

#[test]
fn big_frame_before_hello_closes_the_connection() {
    let config = Config {
        max_message_bytes: Config::default().max_message_bytes,
        ..test_config()
    };
    let daemon = start(
        FakeTailnet::new(Peer::Own),
        Arc::new(Counting::default()),
        config,
    );
    let mut ws = connect(daemon.local_addrs()[0]);
    let big = format!(
        r#"{{"id":2,"method":"list_projects","params":{{}},"pad":"{}"}}"#,
        "x".repeat(1 << 20)
    );
    let _ = ws.send(tungstenite::Message::text(big));
    let first = recv(&mut ws);
    assert!(
        matches!(
            first,
            Some(skyelab_protocol::ServerMessage::Error { id: None, .. })
        ),
        "{first:?}"
    );
    assert!(recv(&mut ws).is_none(), "closed after the refusal");
}
