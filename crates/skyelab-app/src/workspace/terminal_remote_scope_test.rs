//! No local shell shows under a linked machine's thread: its folder and account are on the other machine.

use super::center::Page;
use super::env_harness::*;
use super::env_linked::ToggleLinkedEnvironment;
use super::*;
use gpui::TestAppContext;
use skyelab_daemon::testing::NODE_NAME;

#[gpui::test]
fn a_local_shell_never_shows_under_a_linked_machines_thread(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    cx.dispatch_action(NewTerminal);
    wait_until(cx, "the local terminal", |cx| {
        ws.read_with(cx, |ws, _| ws.terminals.len() == 1)
    });
    let local = ws.read_with(cx, |ws, _| ws.terminals[0].clone());
    assert!(local.read_with(cx, |p, _| p.docked), "docked on Welcome");

    let action = ToggleLinkedEnvironment {
        host: NODE_NAME.into(),
    };
    ws.update_in(cx, |_, window, cx| window.dispatch_action(Box::new(action), cx));
    wait_until(cx, "the linked thread row", |cx| {
        raw_sidebar(&ws, cx)
            .into_iter()
            .flat_map(|(_, r)| r)
            .any(|r| r == "fix the login bug")
    });
    click_row(&ws, "fix the login bug", cx);
    wait_until(cx, "the remote thread page", |cx| {
        ws.read_with(cx, |ws, _| matches!(ws.page, Page::RemoteThread(_)))
    });
    cx.run_until_parked();
    let docked = local.read_with(cx, |p, _| p.docked);
    local.read_with(cx, |p, cx| p.shutdown(cx));
    assert!(!docked, "the local shell is out of the linked thread's drawer");
}
