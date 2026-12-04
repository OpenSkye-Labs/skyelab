//! A start or follow-up with the composer's choices (1.10): it reaches the serving machine's agents whole, and a
//! machine older than 1.10 is never sent one (it would run the thread without them).

use std::net::TcpListener;

use skyelab_protocol::{
    Hello, Reply, Request, ServerMessage, TurnOptions, Version, WireAttachment,
};
use tungstenite::Message;

use super::*;
use crate::{Error, ErrorCode};

fn picks() -> TurnOptions {
    TurnOptions {
        worktree_base: None,
        model: Some("opus".into()),
        effort: Some("high".into()),
        mode: Some("plan".into()),
        attachments: vec![WireAttachment::new("a.txt", b"hi")],
        worktree: false,
    }
}

#[test]
fn options_reach_the_serving_machine() {
    let env = Env::start();
    let client = Client::connect(HOST, options(env.port)).expect("client");
    connected(&client);
    let id = client
        .start_thread_with(env.project_id, "go", picks())
        .recv()
        .expect("started");
    client
        .send_message_with(id, "more", picks())
        .recv()
        .expect("sent");
    // A plain send carries none: the agents' plain path runs.
    client.send_message(id, "plain").recv().expect("sent");
    let seen = env.agents.options.lock().expect("options").clone();
    assert_eq!(seen, vec![picks(), picks()]);
}

/// A 1.9 machine is never sent options: the client fails the call, naming the machine to update. A plain start still
/// goes out.
#[test]
fn options_need_1_10() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let (seen_tx, seen) = flume::unbounded::<String>();
    std::thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else {
            return;
        };
        let Ok(mut ws) = tungstenite::accept(stream) else {
            return;
        };
        let Ok(Message::Text(hello)) = ws.read() else {
            return;
        };
        let id = serde_json::from_str::<Request>(&hello).expect("hello").id;
        let reply = ServerMessage::Response {
            id,
            result: Reply::Hello(Hello {
                protocol: Version { major: 1, minor: 9 },
                capabilities: vec![],
                node_id: None,
            }),
        };
        ws.send(Message::text(reply.to_json())).expect("send hello");
        while let Ok(msg) = ws.read() {
            if let Message::Text(t) = msg {
                let _ = seen_tx.send(t.to_string());
            }
        }
    });
    let client = Client::connect(
        HOST,
        Options {
            plaintext: true,
            ..options(port)
        },
    )
    .expect("client");
    connected(&client);
    for refused in [
        client.start_thread_with(1, "go", picks()).recv().map(drop),
        client.send_message_with(1, "go", picks()).recv(),
    ] {
        match refused {
            Err(Error::Rpc(e)) => {
                assert_eq!(e.code, ErrorCode::NotWired);
                assert!(
                    e.message.contains(&format!("update SkyeLab on {HOST}")),
                    "{e:?}"
                );
            }
            other => panic!("expected too old, got {other:?}"),
        }
    }
    assert!(
        seen.recv_timeout(Duration::from_millis(300)).is_err(),
        "nothing was sent"
    );
    let _plain = client.send_message(1, "go");
    let sent = seen
        .recv_timeout(Duration::from_secs(5))
        .expect("a plain send goes out");
    assert!(
        sent.contains("send_message") && !sent.contains("options"),
        "{sent}"
    );
}
