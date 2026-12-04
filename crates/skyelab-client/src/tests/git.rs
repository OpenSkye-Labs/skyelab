//! `git` (1.12): never sent to an older machine (nor is a new thread's worktree choice), and what a machine answers
//! is kept bounded: a diff row naming an unlisted file is refused, a listing loses names that can't be asked for again.

use std::net::TcpListener;

use skyelab_protocol::{
    Call, DiffRow, DirEntry, DirListing, EntryKind, GitAt, GitOp, GitReply, Hello, Reply, Request,
    ServerMessage, TurnOptions, Version, WireChanges,
};
use tungstenite::Message;

use super::*;
use crate::{Error, ErrorCode};

/// A machine speaking 1.`minor` that answers every `git` call with `answer`, and reports every frame it got.
fn machine(minor: u32, answer: GitReply) -> (Client, flume::Receiver<String>) {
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
        while let Ok(msg) = ws.read() {
            let Message::Text(t) = msg else { continue };
            let req = serde_json::from_str::<Request>(&t).expect("request");
            let result = match req.call {
                Call::Hello { .. } => Reply::Hello(Hello {
                    protocol: Version { major: 1, minor },
                    capabilities: vec![],
                    node_id: None,
                }),
                _ => {
                    let _ = seen_tx.send(t.to_string());
                    Reply::Git(Box::new(answer.clone()))
                }
            };
            let reply = ServerMessage::Response { id: req.id, result };
            ws.send(Message::text(reply.to_json())).expect("send");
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
    (client, seen)
}

fn too_old<T: std::fmt::Debug>(r: Result<T, Error>) {
    match r {
        Err(Error::Rpc(e)) => {
            assert_eq!(e.code, ErrorCode::NotWired);
            assert!(e.message.contains("update SkyeLab on"), "{e:?}");
        }
        other => panic!("expected too old, got {other:?}"),
    }
}

#[test]
fn an_older_machine_is_never_asked() {
    let (client, seen) = machine(11, GitReply::Done { note: "x".into() });
    assert!(!client.speaks_git());
    too_old(client.git(GitAt::Thread(1), GitOp::Branch).recv());
    let worktree = TurnOptions {
        worktree: true,
        ..Default::default()
    };
    too_old(client.start_thread_with(1, "go", worktree).recv());
    assert!(
        seen.recv_timeout(Duration::from_millis(300)).is_err(),
        "nothing was sent"
    );
}

#[test]
fn a_reply_is_bounded_before_anyone_reads_it() {
    let bad = GitReply::Changes(WireChanges {
        rows: vec![DiffRow::File { file: 4 }],
        ..Default::default()
    });
    let (client, seen) = machine(12, bad);
    assert!(client.speaks_git());
    assert!(
        client
            .git(
                GitAt::Thread(1),
                GitOp::Changes {
                    ignore_whitespace: false
                }
            )
            .recv()
            .is_err()
    );
    let sent = seen.recv_timeout(Duration::from_secs(5)).expect("sent");
    assert!(sent.contains(r#""method":"git""#), "{sent}");

    let entry = |name: &str| DirEntry {
        name: name.into(),
        kind: EntryKind::File,
    };
    let listing = GitReply::Dir(DirListing {
        entries: vec![entry("ok"), entry("../up")],
        truncated: false,
    });
    let (client, _seen) = machine(12, listing);
    match client
        .git(GitAt::Thread(1), GitOp::ListDir { path: "".into() })
        .recv()
    {
        Ok(GitReply::Dir(l)) => assert_eq!(l.entries, vec![entry("ok")]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_1_14_ops_wait_for_a_1_14_machine_and_their_lists_are_bounded() {
    let (client, seen) = machine(13, GitReply::Files(vec!["x".into()]));
    assert!(client.speaks_git() && !client.speaks_git_more());
    for op in [
        GitOp::Files,
        GitOp::Status,
        GitOp::Branches,
        GitOp::Switch {
            branch: "dev".into(),
        },
        GitOp::CreateBranch {
            branch: "dev".into(),
        },
    ] {
        too_old(client.git(GitAt::Thread(1), op).recv());
    }
    assert!(
        seen.recv_timeout(Duration::from_millis(300)).is_err(),
        "nothing was sent"
    );

    let (client, _seen) = machine(14, GitReply::Files(vec!["a.rs".into(), "../b".into()]));
    assert!(client.speaks_git_more());
    match client.git(GitAt::Thread(1), GitOp::Files).recv() {
        Ok(GitReply::Files(f)) => assert_eq!(f, ["a.rs"]),
        other => panic!("{other:?}"),
    }
    let changed = |path: &str| skyelab_protocol::ChangedFile {
        path: path.into(),
        old_path: None,
        status: skyelab_protocol::FileStatus::Modified,
        binary: false,
    };
    let (client, _seen) = machine(14, GitReply::Status(vec![changed("ok"), changed("/abs")]));
    match client.git(GitAt::Thread(1), GitOp::Status).recv() {
        Ok(GitReply::Status(f)) => assert_eq!(f, [changed("ok")]),
        other => panic!("{other:?}"),
    }
}
