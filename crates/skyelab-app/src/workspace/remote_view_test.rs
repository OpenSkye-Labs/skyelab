//! One thread view (R4): another machine's thread opens in the real `ThreadView`. Its composer lists that machine's
//! models and modes, a send carries the picks and files (1.10), answers and Interrupt go to that machine, Retry keeps
//! the page, and nothing of it lands in this machine's store.

use super::env_harness::*;
use super::env_mode::{NewThreadOn, RetryEnvironment};
use super::thread::ThreadView;
use super::thread_items::ItemsView as _;
use super::thread_model::{Item, Record};
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_daemon::testing::NODE_NAME;
use skyelab_protocol::{AccountInfo, MachineResources, ModelOption, ProviderInfo};

const ROW: &str = "fix the login bug";

#[path = "remote_changes_test.rs"]
mod changes;
#[path = "remote_polish_test.rs"]
mod polish;
#[path = "remote_follow_test.rs"]
mod follow;

fn resources() -> MachineResources {
    let model = |id: &str, label: &str| ModelOption {
        id: id.into(),
        label: label.into(),
        efforts: vec!["low".into(), "high".into()],
        ..Default::default()
    };
    MachineResources {
        providers: vec![ProviderInfo {
            kind: "claude".into(),
            label: "Claude".into(),
            version: Some("2.1.0".into()),
            // Not this machine's list: what the other machine offers is what the composer shows.
            models: vec![model("remote-only-model", "Remote Only"), model("sonnet", "Sonnet")],
            permission_modes: vec!["default".into(), "plan".into(), "bypass".into()],
        }],
        accounts: vec![AccountInfo {
            id: "work".into(),
            label: "Work".into(),
            provider: "claude".into(),
            ..Default::default()
        }],
    }
}

/// The remote thread's page, open, with its machine's resources known.
fn open_remote(cx: &mut TestAppContext) -> (RemoteSide, Entity<Workspace>, SharedStore, Entity<ThreadView>, &mut VisualTestContext) {
    let remote = remote_side(FakeTailnet::default());
    remote.resources.set(resources());
    let (ws, local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    connect(&ws, &remote, cx);
    wait_until(cx, "the remote row", |cx| {
        raw_sidebar(&ws, cx).into_iter().flat_map(|(_, r)| r).any(|r| r == ROW)
    });
    click_row(&ws, ROW, cx);
    wait_until(cx, "the thread page", |cx| ws.read_with(cx, |ws, _| ws.remote_tabs().len()) == 1);
    let view = ws.read_with(cx, |ws, _| ws.remote_tabs()[0].clone());
    wait_until(cx, "the machine's models", |cx| {
        view.read_with(cx, |v, _| v.picker_models("").len()) == 3
    });
    (remote, ws, local, view, cx)
}

#[gpui::test]
fn the_composer_lists_that_machines_models_and_a_send_carries_the_picks(cx: &mut TestAppContext) {
    let (remote, _ws, local, view, cx) = open_remote(cx);
    view.read_with(cx, |v, _| {
        let ids: Vec<_> = v.picker_models("").into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, [None, Some("remote-only-model".into()), Some("sonnet".into())]);
        let modes = &v.remote.as_ref().expect("remote").modes;
        assert_eq!(modes, &[skyelab_agent::Mode::Default, skyelab_agent::Mode::Plan], "never Full access");
        assert_eq!(v.shown_provider(), Some(skyelab_core::Provider::Claude));
        assert_eq!(v.title().as_ref(), ROW);
    });
    view.update_in(cx, |v, window, cx| {
        v.pick_model(
            skyelab_store::ModelChoice {
                model: Some("remote-only-model".into()),
                effort: Some("high".into()),
            },
            cx,
        );
        v.set_mode(skyelab_agent::Mode::Plan, cx);
        v.composer
            .attachments
            .push(skyelab_agent::Attachment::new("notes.txt", b"hello".to_vec()).expect("text"));
        v.send_text("go on", window, cx);
    });
    let thread = remote.thread_id;
    wait_until(cx, "the send", |_| remote.ran().contains(&Ran::Send(thread, "go on".into())));
    let sent = remote.agents.options.lock().expect("options").clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].model.as_deref(), Some("remote-only-model"));
    assert_eq!(sent[0].effort.as_deref(), Some("high"));
    assert_eq!(sent[0].mode.as_deref(), Some("plan"));
    assert_eq!(sent[0].attachments.len(), 1);
    assert_eq!(sent[0].attachments[0].name, "notes.txt");
    view.read_with(cx, |v, cx| {
        assert!(v.composer.attachments.is_empty(), "sent");
        assert!(v.prompt.read(cx).value().is_empty());
    });
    // Nothing of it in this machine's store: no thread, no remembered model for a project of that id.
    let local = local.lock().expect("local store");
    assert!(local.list_all_threads().expect("threads").is_empty());
    assert_eq!(local.project_model(1).expect("model"), Default::default());
}

#[gpui::test]
fn an_approval_and_interrupt_go_to_that_machine(cx: &mut TestAppContext) {
    let (remote, _ws, _local, view, cx) = open_remote(cx);
    let ask = Record::Agent(skyelab_agent::Event::Permission {
        id: "req-1".into(),
        tool: "Bash".into(),
        input: serde_json::json!({"command": "make deploy"}),
    });
    let (kind, payload) = ask.to_row();
    remote.push(kind, &payload);
    wait_until(cx, "the approval card", |cx| {
        view.read_with(cx, |v, _| v.items.iter().any(|i| matches!(i, Item::Approval(a) if a.id == "req-1")))
    });
    view.read_with(cx, |v, cx| assert!(v.can_answer(cx), "answerable from here"));
    view.update_in(cx, |v, window, cx| {
        super::thread_items::ItemsView::answer(v, "req-1", skyelab_agent::Decision::AllowOnce, window, cx)
    });
    let thread = remote.thread_id;
    wait_until(cx, "the answer", |_| {
        remote.ran().contains(&Ran::Answer(
            thread,
            "req-1".into(),
            skyelab_protocol::PermissionAnswer::AllowOnce,
        ))
    });
    view.update_in(cx, |v, window, cx| v.interrupt(&super::thread::Interrupt, window, cx));
    wait_until(cx, "the interrupt", |_| remote.ran().contains(&Ran::Interrupt(thread)));
}

#[gpui::test]
fn a_new_thread_starts_there_and_retry_keeps_its_page(cx: &mut TestAppContext) {
    let (mut remote, ws, _local, _view, cx) = open_remote(cx);
    let project = remote.project_id;
    ws.update_in(cx, |_, window, cx| {
        window.dispatch_action(Box::new(NewThreadOn { host: NODE_NAME.into(), id: project }), cx)
    });
    wait_until(cx, "the new page", |cx| ws.read_with(cx, |ws, _| ws.remote_tabs().len()) == 2);
    let new = ws.read_with(cx, |ws, _| ws.remote_tabs()[1].clone());
    new.update_in(cx, |v, window, cx| v.send_text("add tests", window, cx));
    wait_until(cx, "started there", |cx| new.read_with(cx, |v, _| v.remote_thread_id().is_some()));
    assert!(remote.ran().iter().any(|r| matches!(r, Ran::Start(p, t) if *p == project && t == "add tests")));
    // A plain start carried nothing: an older machine would take it as it is.
    assert!(remote.agents.options.lock().expect("options").is_empty());

    remote.stop();
    wait_until(cx, "reconnecting", |cx| state(&ws, cx).starts_with("Reconnecting"));
    ws.update_in(cx, |_, window, cx| {
        window.dispatch_action(Box::new(RetryEnvironment { host: NODE_NAME.into() }), cx)
    });
    remote.serve();
    wait_until(cx, "connected again", |cx| state(&ws, cx) == "Connected");
    assert_eq!(ws.read_with(cx, |ws, _| ws.remote_tabs().len()), 2, "Retry keeps the pages");
    let env = remote_env(&ws, cx).expect("a connection");
    assert_eq!(new.read_with(cx, |v, _| v.remote_env().cloned()), Some(env), "on the new connection");
    // Still followed there: a new event shows.
    let id = new.read_with(cx, |v, _| v.remote_thread_id().expect("started"));
    remote.store_texts(id, &["after the retry"], true);
    wait_until(cx, "the event after the retry", |cx| {
        new.read_with(cx, |v, _| v.items.iter().any(|i| matches!(i, Item::Text(t) if t == "after the retry")))
    });
}

/// The page's thread view, this machine's or another's.
fn shown(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<Entity<ThreadView>> {
    ws.read_with(cx, |ws, _| match &ws.page {
        super::center::Page::Thread(v) | super::center::Page::RemoteThread(v) => v.upgrade(),
        _ => None,
    })
}

#[gpui::test]
fn a_new_threads_machine_is_picked_in_the_composer_and_locks_once_sent(cx: &mut TestAppContext) {
    use super::env_mode::draft_machine::PickDraftMachine;
    let remote = remote_side(FakeTailnet::default());
    remote.resources.set(resources());
    let (ws, local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    // The same project ("app") on this machine and on the saved one.
    let mine = local
        .lock()
        .expect("local store")
        .create_project("app", Path::new("/local/app"))
        .expect("project")
        .id;
    ws.update(cx, |ws, cx| ws.load_projects(None, cx));
    connect(&ws, &remote, cx);
    wait_until(cx, "the remote project", |cx| remote_project_names(&ws, cx) == ["app"]);
    ws.update_in(cx, |_, window, cx| {
        window.dispatch_action(Box::new(super::thread_list::NewThreadIn { id: mine }), cx)
    });
    let draft = shown(&ws, cx).expect("a draft");
    let labels = |v: &Entity<ThreadView>, cx: &mut VisualTestContext| {
        v.read_with(cx, |v, _| v.composer.machines.iter().map(|m| m.host.clone()).collect::<Vec<_>>())
    };
    assert_eq!(labels(&draft, cx), [None, Some(NODE_NAME.to_owned())], "both machines hold it");
    draft.update_in(cx, |v, window, cx| v.set_prompt("keep this draft", window, cx));

    let there = remote.project_id;
    ws.update_in(cx, |_, window, cx| {
        window.dispatch_action(Box::new(PickDraftMachine { host: Some(NODE_NAME.into()), id: there }), cx)
    });
    let moved = shown(&ws, cx).expect("the moved draft");
    assert_ne!(moved, draft);
    moved.read_with(cx, |v, cx| {
        assert!(v.remote.is_some(), "on the other machine now");
        assert_eq!(v.prompt.read(cx).value(), "keep this draft", "the text came along");
        assert_eq!(v.composer.machines.len(), 2, "still pickable before the first message");
    });
    assert!(
        !ws.read_with(cx, |ws, _| ws.open_threads.contains(&draft)),
        "the local draft closed"
    );

    moved.update_in(cx, |v, window, cx| v.submit(super::thread::composer::Submit::Send, window, cx));
    wait_until(cx, "started there", |cx| moved.read_with(cx, |v, _| v.remote_thread_id().is_some()));
    // Locked: the chip is a label, and a pick can't move it.
    moved.read_with(cx, |v, _| assert!(v.render_machine_pick("x".into()).is_none()));
    ws.update_in(cx, |_, window, cx| {
        window.dispatch_action(Box::new(PickDraftMachine { host: None, id: mine }), cx)
    });
    assert_eq!(shown(&ws, cx), Some(moved), "a sent thread stays on its machine");
}

/// A draft moved to another machine leaves nothing behind here: a new draft in the same project starts empty.
#[gpui::test]
fn a_moved_draft_leaves_no_saved_copy_here(cx: &mut TestAppContext) {
    use super::env_mode::draft_machine::PickDraftMachine;
    let remote = remote_side(FakeTailnet::default());
    let (ws, local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    let mine = local.lock().expect("store").create_project("app", Path::new("/local/app")).expect("p").id;
    ws.update(cx, |ws, cx| ws.load_projects(None, cx));
    connect(&ws, &remote, cx);
    wait_until(cx, "the remote project", |cx| remote_project_names(&ws, cx) == ["app"]);
    let new_here = |ws: &Entity<Workspace>, cx: &mut VisualTestContext| {
        ws.update_in(cx, |_, window, cx| {
            window.dispatch_action(Box::new(super::thread_list::NewThreadIn { id: mine }), cx)
        });
        cx.run_until_parked();
        shown(ws, cx).expect("a draft")
    };
    let draft = new_here(&ws, cx);
    draft.update_in(cx, |v, window, cx| {
        v.set_prompt("moving text", window, cx);
        v.composer
            .attachments
            .push(skyelab_agent::Attachment::new("a.txt", b"hi".to_vec()).expect("text"));
    });
    cx.run_until_parked();
    let there = remote.project_id;
    ws.update_in(cx, |_, window, cx| {
        window.dispatch_action(Box::new(PickDraftMachine { host: Some(NODE_NAME.into()), id: there }), cx)
    });
    // The old draft's cleared copy is written in the background: it lands before a new draft here reads it.
    cx.run_until_parked();
    let moved = shown(&ws, cx).expect("moved");
    moved.read_with(cx, |v, _| assert_eq!(v.composer.attachments.len(), 1, "the file came along"));
    let again = new_here(&ws, cx);
    again.read_with(cx, |v, cx| {
        assert_eq!(v.prompt.read(cx).value(), "", "no copy left here");
        assert!(v.composer.attachments.is_empty());
    });
}

/// A turn that ended there with no result (a crash, a Stop at that machine) doesn't leave this view working.
#[gpui::test]
fn a_turn_ended_there_without_a_result_stops_working_here(cx: &mut TestAppContext) {
    let (remote, _ws, _local, view, cx) = open_remote(cx);
    let thread = remote.thread_id;
    remote.store.lock().expect("store").set_thread_status(thread, "running").expect("status");
    let (kind, payload) = Record::Prompt("go".into()).to_row();
    remote.push(kind, &payload);
    wait_until(cx, "working", |cx| view.read_with(cx, |v, _| v.turn_running()));
    let row_status = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            let env = v.remote_env().expect("remote").read(cx);
            env.threads.iter().find(|t| t.id == thread).map(|t| t.status.clone())
        })
    };
    wait_until(cx, "the running row", |cx| row_status(cx).as_deref() == Some("running"));
    remote.store.lock().expect("store").set_thread_status(thread, "stopped").expect("status");
    wait_until(cx, "the end shown", |cx| view.read_with(cx, |v, _| !v.turn_running()));
}

/// This machine's worktree, side chats, Changes, scheduling and restart act on this machine's folders and agents:
/// none is offered (palette or keys) on another machine's thread, and calling one directly changes nothing.
#[gpui::test]
fn local_only_actions_are_not_offered_on_a_remote_thread(cx: &mut TestAppContext) {
    use super::side_chat::NewSideChat;
    use super::surfaces::{OpenSideChat, OpenThreadChanges};
    use super::thread::RestartAgentSession;
    use super::thread_worktree::{DiscardWorktree, OpenChanges, OpenWorktreeTerminal, ToggleWorktree};
    use gpui::Action;
    let (remote, _ws, _local, view, cx) = open_remote(cx);
    // A turn runs there: Restart would ask to stop it.
    let (kind, payload) = Record::Prompt("go".into()).to_row();
    remote.push(kind, &payload);
    wait_until(cx, "working", |cx| view.read_with(cx, |v, _| v.turn_running()));
    view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    cx.run_until_parked();
    let offered: Vec<&str> = cx.update(|window, cx| {
        let local_only: [&dyn Action; 6] = [
            &DiscardWorktree,
            &OpenWorktreeTerminal,
            &NewSideChat,
            &OpenSideChat,
            &super::scheduled::SchedulePrompt,
            &RestartAgentSession,
        ];
        local_only
            .into_iter()
            .filter(|a| window.is_action_available(*a, cx))
            .map(|a| a.name())
            .collect()
    });
    assert!(offered.is_empty(), "offered on a remote thread: {offered:?}");
    // That machine's own Changes and checkout pick (R6, 1.12): offered, and they act there.
    let theirs = cx.update(|window, cx| {
        [&OpenChanges as &dyn Action, &OpenThreadChanges, &ToggleWorktree]
            .into_iter()
            .all(|a| window.is_action_available(a, cx))
    });
    assert!(theirs, "a 1.12 machine's Changes and checkout pick are offered");
    view.update_in(cx, |v, window, cx| {
        v.toggle_worktree(&ToggleWorktree, window, cx);
        v.restart_session(&RestartAgentSession, window, cx);
    });
    view.read_with(cx, |v, _| assert!(!v.wt.use_worktree, "a remote draft has no worktree choice here"));
    let dialog = cx.update(crate::ui::has_active_dialog);
    assert!(!dialog, "no restart confirm for another machine's agent");
}
