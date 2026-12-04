//! No local shell shows under a linked machine's thread: its folder and account are on the other machine. A terminal
//! there (1.13): ⌘J opens it in the same panel, its shell runs there, its tab names the machine, a refusal and a lost
//! connection say so in the pane, and Run script runs that project's script there.

use super::center::Page;
use super::env_harness::*;
use super::env_linked::ToggleLinkedEnvironment;
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::{Account, AccountsConfig, DeviceScope};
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

/// The other machine with a real folder bound to "work", served with `scopes`, and its project's script id.
fn machine(scopes: Vec<DeviceScope>) -> (RemoteSide, i64, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("real dir");
    let app = root.join("app");
    std::fs::create_dir_all(&app).expect("app dir");
    let mut config = AccountsConfig {
        accounts: vec![Account {
            id: "work".into(),
            label: "Work".into(),
            config_dir: root.join("claude-work"),
            provider: Default::default(),
            gh_config_dir: None,
            ssh_agent: false,
        }],
        ..AccountsConfig::default()
    };
    skyelab_core::onboarding::bind_project(&mut config, &app, "work").expect("bind");
    let accounts = root.join("accounts.toml");
    config.save(&accounts).expect("save");
    let mut remote = RemoteSide::with(
        FakeTailnet::default(),
        app.to_str().expect("utf-8"),
        "fix the login bug",
    );
    let script = remote
        .store
        .lock()
        .expect("store")
        .add_project_script(remote.project_id, "Answer", "echo ANSWER_$((6*7))", false)
        .expect("script")
        .id;
    remote.accounts = Some(accounts);
    remote.scopes = scopes;
    remote.serve();
    (remote, script, dir)
}

/// Links the machine and opens its thread.
fn open_remote_thread<'a>(
    remote: &RemoteSide,
    cx: &'a mut TestAppContext,
) -> (Entity<Workspace>, &'a mut VisualTestContext) {
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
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
    (ws, cx)
}

fn pane_text(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    ws.read_with(cx, |ws, cx| {
        ws.terminals
            .first()
            .and_then(|p| p.read(cx).panes.first().map(|p| p.view.read(cx).terminal().text()))
            .unwrap_or_default()
    })
}

fn wait_for_text(ws: &Entity<Workspace>, want: &str, cx: &mut VisualTestContext) {
    wait_until(cx, want, |cx| pane_text(ws, cx).contains(want));
}

#[gpui::test]
fn the_shell_runs_on_that_machine_and_ends_with_its_connection(cx: &mut TestAppContext) {
    let (mut remote, _, _dir) = machine(vec![DeviceScope::OperateThreads, DeviceScope::Terminal]);
    let (ws, cx) = open_remote_thread(&remote, cx);
    cx.dispatch_action(NewTerminal);
    wait_until(cx, "the remote terminal tab", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.terminals
                .first()
                .is_some_and(|p| p.read(cx).docked && p.read(cx).panes[0].remote.is_some())
        })
    });
    let machine = ws.read_with(cx, |ws, cx| {
        ws.terminals[0].read(cx).panes[0].remote.as_ref().map(|r| r.machine.clone())
    });
    assert_eq!(machine.as_deref(), Some("On desktop"), "its tab names the machine");
    ws.read_with(cx, |ws, cx| {
        let view = ws.terminals[0].read(cx).panes[0].view.clone();
        view.read(cx).terminal().write(b"echo REMOTE_$((6*7)) \"$(pwd -P)\"\n".to_vec());
    });
    wait_for_text(&ws, "REMOTE_42 /", cx);
    assert!(pane_text(&ws, cx).contains("/app"), "it ran in the project's folder there");

    // The machine goes away: the pane says the shell ended, rather than freezing.
    remote.stop();
    wait_for_text(&ws, "this terminal ended there", cx);
    let ended = ws.read_with(cx, |ws, cx| {
        ws.terminals[0].read(cx).panes[0].view.read(cx).terminal().exit_status().is_some()
    });
    assert!(ended, "the pane knows its shell ended");
}

#[gpui::test]
fn with_the_terminal_scope_off_the_pane_says_which_to_turn_on(cx: &mut TestAppContext) {
    let (remote, _, _dir) = machine(vec![DeviceScope::OperateThreads]);
    let (ws, cx) = open_remote_thread(&remote, cx);
    cx.dispatch_action(NewTerminal);
    wait_for_text(&ws, "Terminal", cx);
    assert!(
        pane_text(&ws, cx).contains("couldn't open a terminal there"),
        "{}",
        pane_text(&ws, cx)
    );
    assert!(
        !remote.asked().contains(&"terminal_spec"),
        "the refused call never reached that machine's folders"
    );
}

#[gpui::test]
fn run_script_runs_that_projects_script_there(cx: &mut TestAppContext) {
    let (remote, script, _dir) = machine(vec![DeviceScope::OperateThreads, DeviceScope::Terminal]);
    let (ws, cx) = open_remote_thread(&remote, cx);
    let listed = ws.read_with(cx, |ws, cx| ws.remote_scripts(cx));
    assert_eq!(listed, vec![(script, "Answer".into())]);
    // A local script id never runs there: ids are each machine's own.
    cx.dispatch_action(super::scripts::RunProjectScript { id: script });
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.terminals.is_empty()));
    cx.dispatch_action(super::terminals::RunRemoteScript { id: script });
    wait_for_text(&ws, "ANSWER_42", cx);
    let name = ws.read_with(cx, |ws, cx| ws.terminals[0].read(cx).name.clone());
    assert_eq!(name.as_deref(), Some("Run: Answer"));
}

/// Eight remote tabs crowd the strip down to each tab's floor: every tab still shows its × inside it (the machine pill
/// gives way first).
#[gpui::test]
fn eight_remote_tabs_each_keep_their_close_button(cx: &mut TestAppContext) {
    let (remote, _, _dir) = machine(vec![DeviceScope::OperateThreads, DeviceScope::Terminal]);
    let (ws, cx) = open_remote_thread(&remote, cx);
    cx.simulate_resize(gpui::size(gpui::px(900.), gpui::px(700.)));
    for n in 1..=8 {
        cx.dispatch_action(NewTerminal);
        wait_until(cx, "the remote terminal tab", |cx| {
            ws.read_with(cx, |ws, _| ws.terminals.len() == n)
        });
    }
    cx.run_until_parked();
    let ids: Vec<_> = ws.read_with(cx, |ws, _| ws.terminals.iter().map(|p| p.entity_id()).collect());
    let tabs: Vec<_> = (0..8)
        .filter_map(|ix| cx.debug_bounds(Box::leak(format!("dock-tab-{ix}").into_boxed_str())))
        .collect();
    assert_eq!(tabs.len(), 8, "every tab drawn");
    for id in ids {
        let close = cx
            .debug_bounds(Box::leak(format!("close-terminal-tab-{id}").into_boxed_str()))
            .unwrap_or_else(|| panic!("tab {id} draws no ×"));
        let tab = tabs
            .iter()
            .find(|t| t.left() <= close.left() && close.left() < t.right())
            .unwrap_or_else(|| panic!("tab {id}'s × lies outside every tab"));
        assert!(
            close.right() <= tab.right() + gpui::px(0.5),
            "tab {id}'s × is cut off: {close:?} in {tab:?}"
        );
    }
    // A title keeps a few letters (the last tab's, as drawn).
    let title = cx.debug_bounds("terminal-title").expect("a title drawn");
    assert!(title.size.width >= gpui::px(28.), "{title:?}");
}

/// A shell that opens there after its pane already ended (the connection dropped while ⌘J's open was on its way,
/// and the open went out on the next connection) is closed there at once, never left running unseen. Eight such
/// shells left open would fill the device's cap there, so a ninth ⌘J could never open.
#[gpui::test]
fn terminal_remote_reconnect_a_shell_opened_after_its_pane_ended_is_closed(cx: &mut TestAppContext) {
    let (remote, _, _dir) = machine(vec![DeviceScope::OperateThreads, DeviceScope::Terminal]);
    let (ws, cx) = open_remote_thread(&remote, cx);
    let env = remote_env(&ws, cx).expect("the machine");
    for id in 1..=8 {
        cx.dispatch_action(NewTerminal);
        // The drop is seen before the open's answer: the pane ends first.
        env.update(cx, |e, _| e.end_terminal(id, "lost"));
    }
    let last_text = |cx: &mut VisualTestContext| {
        ws.read_with(cx, |ws, cx| {
            let pane = ws.terminals.last().map(|p| p.read(cx).panes[0].view.clone());
            pane.map(|v| v.read(cx).terminal().text()).unwrap_or_default()
        })
    };
    // Each try is a new tab; a full cap refuses it, and the next try comes once the closes went through.
    wait_until(cx, "a ninth terminal opens there", |cx| {
        let text = last_text(cx);
        if text.contains("NINTH_42") {
            return true;
        }
        if ws.read_with(cx, |ws, _| ws.terminals.len() == 8) || text.contains("couldn't open") {
            cx.dispatch_action(NewTerminal);
            ws.read_with(cx, |ws, cx| {
                let view = ws.terminals.last().map(|p| p.read(cx).panes[0].view.clone());
                if let Some(v) = view {
                    v.read(cx).terminal().write(b"echo NINTH_$((6*7))\n".to_vec());
                }
            });
        }
        false
    });
}

/// Add to prompt from a remote pane goes to its own thread's composer, as a local pane's does.
#[gpui::test]
fn add_to_prompt_from_a_remote_pane_reaches_its_thread(cx: &mut TestAppContext) {
    let (remote, _, _dir) = machine(vec![DeviceScope::OperateThreads, DeviceScope::Terminal]);
    let (ws, cx) = open_remote_thread(&remote, cx);
    cx.dispatch_action(NewTerminal);
    wait_until(cx, "the remote terminal tab", |cx| {
        ws.read_with(cx, |ws, _| ws.terminals.len() == 1)
    });
    let view = ws.read_with(cx, |ws, cx| ws.terminals[0].read(cx).panes[0].view.clone());
    view.update(cx, |_, cx| {
        cx.emit(skyelab_terminal::TerminalEvent::AddToPrompt("$ make".into()))
    });
    cx.run_until_parked();
    let thread = ws
        .read_with(cx, |ws, _| ws.remote_page_thread())
        .expect("the remote thread");
    let chips = thread.read_with(cx, |t, _| t.composer.contexts.len());
    assert_eq!(chips, 1, "the selection is a context chip on the remote thread");
}
