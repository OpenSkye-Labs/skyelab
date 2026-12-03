//! `subscribe_resources` (1.9) against the real daemon: the machine's resources, then each change as an update, cleaned
//! of what another machine shouldn't make this one draw. A machine older than 1.9 is never asked.

use std::net::TcpListener;
use std::time::Duration;

use skyelab_protocol::{
    AccountInfo, Hello, MachineResources, Reply, Request, ServerMessage, Version,
};
use tungstenite::Message;

use super::*;
use crate::{Error, ErrorCode};

fn account(label: &str) -> MachineResources {
    MachineResources {
        providers: vec![],
        accounts: vec![AccountInfo {
            id: "work".into(),
            label: label.into(),
            provider: "claude".into(),
            signed_in: Some(true),
            ..AccountInfo::default()
        }],
    }
}

/// The next resources update, skipping others.
fn next_resources(client: &Client) -> MachineResources {
    loop {
        if let Update::Resources(r) = next(client) {
            return r;
        }
    }
}

#[test]
fn the_set_then_each_change_cleaned() {
    let env = Env::start();
    env.resources.set(account("Work"));
    let client = Client::connect(HOST, options(env.port)).expect("client");
    connected(&client);
    assert_eq!(
        client.subscribe_resources().recv().expect("resources"),
        account("Work")
    );

    env.resources.set(account("Pers\u{202E}onal\n"));
    assert_eq!(next_resources(&client), account("Personal"));
}

/// A fake 1.8 machine on loopback: answers hello, then reports every text frame it gets.
fn old_machine() -> (u16, flume::Receiver<String>) {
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
                protocol: Version { major: 1, minor: 8 },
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
    (port, seen)
}

fn plaintext(port: u16) -> Options {
    Options {
        plaintext: true,
        ..options(port)
    }
}

/// A 1.8 machine is never sent `subscribe_resources`: the client fails it, naming the machine to update.
#[test]
fn an_older_environment_is_told_to_update() {
    let (port, seen) = old_machine();
    let client = Client::connect(HOST, plaintext(port)).expect("client");
    connected(&client);
    match client.subscribe_resources().recv() {
        Err(Error::Rpc(e)) => {
            assert_eq!(e.code, ErrorCode::NotWired);
            assert!(
                e.message.contains(&format!("update SkyeLab on {HOST}")),
                "{e:?}"
            );
        }
        other => panic!("expected too old, got {other:?}"),
    }
    assert!(
        seen.recv_timeout(Duration::from_millis(300)).is_err(),
        "nothing was sent"
    );
}

/// Asked before the hello is known, the call still never reaches a 1.8 machine: the connection checks its version.
#[test]
fn asked_before_hello_an_older_environment_is_still_never_asked() {
    let (port, seen) = old_machine();
    let client = Client::connect(HOST, plaintext(port)).expect("client");
    let pending = client.subscribe_resources();
    connected(&client);
    assert!(pending.recv().is_err(), "refused, not answered");
    assert!(
        seen.recv_timeout(Duration::from_millis(300)).is_err(),
        "nothing was sent"
    );
}
