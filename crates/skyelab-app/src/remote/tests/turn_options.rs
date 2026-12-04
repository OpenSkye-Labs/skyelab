//! A start from another machine carrying the composer's choices (1.10): the agent runs with that model, effort and
//! mode, under this machine's bound account, and gets the files; anything this machine doesn't offer is refused
//! before a thread exists.

use super::calls::{connect_hello, error_of, sharing_workspace};
use super::*;
use skyelab_protocol::{TurnOptions, WireAttachment};

fn start(
    client: &Client,
    id: u64,
    project_id: i64,
    options: TurnOptions,
    events: &mut Vec<skyelab_protocol::ThreadEvent>,
    cx: &mut VisualTestContext,
) -> ServerMessage {
    client.send(
        id,
        Call::StartThread {
            project_id,
            prompt: "hello from the phone".into(),
            options: Some(options),
        },
    );
    client.reply(id, events, cx)
}

#[gpui::test]
fn picks_reach_the_agent_and_the_account_stays_this_machines(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    let client = connect_hello(&f, cx);
    let project_id = f.ws.read_with(cx, |ws, _| ws.project_ids()[0]);
    let mut events = Vec::new();
    let options = TurnOptions {
        worktree_base: None,
        model: Some("sonnet".into()),
        effort: Some("high".into()),
        mode: Some("plan".into()),
        attachments: vec![WireAttachment::new("notes.txt", b"remote-notes-content")],
        worktree: false,
    };
    let thread_id = match start(&client, 2, project_id, options, &mut events, cx) {
        ServerMessage::Response {
            result: Answer::ThreadStarted { thread_id },
            ..
        } => thread_id,
        other => panic!("start failed: {other:?}"),
    };
    let account = f.account_dir.to_str().expect("utf-8").to_owned();
    wait_until(cx, "the fake's env event pushed", |_| {
        while let Ok(msg) = client.inbox.try_recv() {
            if let ServerMessage::Event(e) = msg {
                events.push(e);
            }
        }
        events.iter().any(|e| e.payload_json.contains("argv"))
    });
    let env = events
        .iter()
        .find(|e| e.payload_json.contains("argv"))
        .expect("env event");
    let argv = &env.payload_json;
    assert!(argv.contains(r#""--model","sonnet""#), "{argv}");
    assert!(argv.contains(r#""--permission-mode","plan""#), "{argv}");
    assert!(argv.contains(&account), "the bound account: {argv}");
    let row = f
        .store
        .lock()
        .expect("lock")
        .thread(thread_id)
        .expect("read")
        .expect("row");
    assert_eq!(row.account_id, "acme");
    assert_eq!(row.permission_mode, "plan");
    // The thread's pick only: this machine's default for the project's new threads stays as it was.
    let default = f
        .store
        .lock()
        .expect("lock")
        .project_model(project_id)
        .expect("model");
    assert_eq!(default, Default::default());
    wait_until(cx, "the file reached the agent", |_| {
        while let Ok(msg) = client.inbox.try_recv() {
            if let ServerMessage::Event(e) = msg {
                events.push(e);
            }
        }
        events.iter().any(|e| e.payload_json.contains("notes.txt"))
    });
}

#[gpui::test]
fn choices_not_offered_here_are_refused_before_a_thread_exists(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    let client = connect_hello(&f, cx);
    let project_id = f.ws.read_with(cx, |ws, _| ws.project_ids()[0]);
    let mut events = Vec::new();
    let bad = [
        TurnOptions {
            model: Some("gpt-9".into()),
            ..Default::default()
        },
        TurnOptions {
            mode: Some("bypass".into()),
            ..Default::default()
        },
        TurnOptions {
            attachments: vec![WireAttachment::new("a.bin", &[0, 159, 146, 150, 0])],
            ..Default::default()
        },
    ];
    for (n, options) in bad.into_iter().enumerate() {
        let reply = start(&client, 10 + n as u64, project_id, options, &mut events, cx);
        assert_eq!(
            error_of(reply).code,
            skyelab_protocol::ErrorCode::BadRequest
        );
    }
    let threads = f
        .store
        .lock()
        .expect("lock")
        .list_threads(project_id)
        .expect("list");
    assert!(threads.is_empty(), "no thread was created: {threads:?}");
}

#[gpui::test]
fn a_refused_send_changes_nothing_on_the_thread(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    let client = connect_hello(&f, cx);
    let project_id = f.ws.read_with(cx, |ws, _| ws.project_ids()[0]);
    let mut events = Vec::new();
    let thread_id = match start(
        &client,
        2,
        project_id,
        TurnOptions::default(),
        &mut events,
        cx,
    ) {
        ServerMessage::Response {
            result: Answer::ThreadStarted { thread_id },
            ..
        } => thread_id,
        other => panic!("start failed: {other:?}"),
    };
    // Over the prompt limit, so the thread refuses it: its mode must not move to Plan meanwhile.
    let long = "x".repeat(skyelab_core::prompt::MAX_PROMPT_CHARS + 10);
    client.send(
        3,
        Call::SendMessage {
            thread_id,
            text: long,
            options: Some(TurnOptions {
                mode: Some("plan".into()),
                ..Default::default()
            }),
        },
    );
    assert!(matches!(
        client.reply(3, &mut events, cx),
        ServerMessage::Error { .. }
    ));
    let mode = f.ws.read_with(cx, |ws, cx| ws.thread_mode(thread_id, cx));
    assert_eq!(mode, Some(skyelab_agent::Mode::Default));
}

#[gpui::test]
fn files_alone_start_a_thread(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    let client = connect_hello(&f, cx);
    let project_id = f.ws.read_with(cx, |ws, _| ws.project_ids()[0]);
    let mut events = Vec::new();
    client.send(
        2,
        Call::StartThread {
            project_id,
            prompt: String::new(),
            options: Some(TurnOptions {
                attachments: vec![WireAttachment::new("only-file.txt", b"just the file")],
                ..Default::default()
            }),
        },
    );
    match client.reply(2, &mut events, cx) {
        ServerMessage::Response {
            result: Answer::ThreadStarted { .. },
            ..
        } => {}
        other => panic!("a files-only start was refused: {other:?}"),
    }
    wait_until(cx, "the file reached the agent", |_| {
        while let Ok(msg) = client.inbox.try_recv() {
            if let ServerMessage::Event(e) = msg {
                events.push(e);
            }
        }
        events
            .iter()
            .any(|e| e.payload_json.contains("only-file.txt"))
    });
}

#[gpui::test]
fn an_over_long_prompt_is_refused_with_why(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    let client = connect_hello(&f, cx);
    let project_id = f.ws.read_with(cx, |ws, _| ws.project_ids()[0]);
    let long = "x".repeat(skyelab_core::prompt::MAX_PROMPT_CHARS + 10);
    for options in [
        None,
        Some(TurnOptions {
            mode: Some("plan".into()),
            ..Default::default()
        }),
    ] {
        client.send(
            2,
            Call::StartThread {
                project_id,
                prompt: long.clone(),
                options,
            },
        );
        let error = error_of(client.reply(2, &mut Vec::new(), cx));
        assert!(error.message.contains("character limit"), "{error:?}");
    }
    let threads = f
        .store
        .lock()
        .expect("lock")
        .list_threads(project_id)
        .expect("list");
    assert!(threads.is_empty(), "{threads:?}");
}

#[gpui::test]
fn the_queue_another_machine_fills_is_bounded(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    let client = connect_hello(&f, cx);
    let project_id = f.ws.read_with(cx, |ws, _| ws.project_ids()[0]);
    let thread_id = match start(
        &client,
        2,
        project_id,
        TurnOptions::default(),
        &mut Vec::new(),
        cx,
    ) {
        ServerMessage::Response {
            result: Answer::ThreadStarted { thread_id },
            ..
        } => thread_id,
        other => panic!("start failed: {other:?}"),
    };
    f.ws.update(cx, |ws, cx| {
        ws.fill_queue(thread_id, crate::remote::MAX_OUTSIDE_QUEUED, cx)
    });
    client.send(
        3,
        Call::SendMessage {
            thread_id,
            text: "one more".into(),
            options: None,
        },
    );
    let error = error_of(client.reply(3, &mut Vec::new(), cx));
    assert!(error.message.contains("waiting"), "{error:?}");
}
