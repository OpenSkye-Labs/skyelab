//! `browse_folder` and `add_project` (1.11): refused by a real daemon without the device's scope (an answer, never a
//! hang), and never sent to an older machine.

use std::net::TcpListener;

use skyelab_protocol::{Hello, Reply, Request, ServerMessage, Version};
use tungstenite::Message;

use super::*;
use crate::{Error, ErrorCode};

#[test]
fn without_the_scope_the_daemon_refuses_and_says_where_to_allow_it() {
    let env = Env::start();
    let client = Client::connect(HOST, options(env.port)).expect("client");
    connected(&client);
    for result in [
        client.browse_folder("~/").recv().map(drop),
        client
            .add_project("~/a", Some("work".into()))
            .recv()
            .map(drop),
    ] {
        match result {
            Err(Error::Rpc(e)) => {
                assert_eq!(e.code, ErrorCode::NotPermitted);
                assert!(e.message.contains("Settings → Sharing & access"), "{e:?}");
            }
            other => panic!("expected not_permitted, got {other:?}"),
        }
    }
}

/// A 1.10 machine is never sent the folder calls: the client fails them, naming the machine to update.
#[test]
fn an_older_environment_is_never_asked_to_browse_or_add() {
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
                protocol: Version {
                    major: 1,
                    minor: 10,
                },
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
    let older = |r: Result<(), Error>| match r {
        Err(Error::Rpc(e)) => {
            assert_eq!(e.code, ErrorCode::NotWired);
            assert!(
                e.message.contains(&format!("update SkyeLab on {HOST}")),
                "{e:?}"
            );
        }
        other => panic!("expected too old, got {other:?}"),
    };
    older(client.browse_folder("~/").recv().map(drop));
    older(
        client
            .add_project("~/a", Some("work".into()))
            .recv()
            .map(drop),
    );
    assert!(
        seen.recv_timeout(Duration::from_millis(300)).is_err(),
        "nothing was sent"
    );
}
