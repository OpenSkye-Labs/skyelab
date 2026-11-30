//! Acceptance (#102): the terminal drawer shows only the terminals of the thread on screen. Project A (`~/code/api`,
//! account HOME) and project B (`~/bound`, WORK); a tab of B's from an earlier launch never shows under A's thread,
//! and Show terminal there starts A's own shell under A's account.

use super::add_project_rig::{Rig, rig};
use super::center::Page;
use super::terminal_panel::TerminalPanel;
use super::terminal_restore_test::config_dir;
use super::threads_test::wait_until;
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::Binding;
use skyelab_core::terminal_layout::{PaneTree, SavedTerminalTab};

fn bind_api(home: &std::path::Path, c: &mut AccountsConfig) {
    c.add_binding(Binding::new(home.join("code/api"), "home".into()))
        .expect("bind ~/code/api");
}

/// Adds A and B and returns their project ids.
fn two_projects(rig: &Rig, cx: &mut VisualTestContext) -> (i64, i64) {
    cx.executor().allow_parking();
    let id = |dir: &std::path::Path, cx: &mut VisualTestContext| {
        rig.ws
            .read_with(cx, |ws, _| ws.projects.iter().find(|p| p.path == dir).map(|p| p.id))
            .expect("project listed")
    };
    let (api, bound) = (rig.home.join("code/api"), rig.home.join("bound"));
    rig.ws.update(cx, |ws, cx| ws.add_project(api.clone(), cx));
    rig.wait_project(&api, cx);
    rig.ws.update(cx, |ws, cx| ws.add_project(bound.clone(), cx));
    rig.wait_project(&bound, cx);
    (id(&api, cx), id(&bound, cx))
}

/// Opens a draft in project `id` and sends its first prompt, so it is a thread with a row.
fn thread_in(id: i64, cx: &mut VisualTestContext, rig: &Rig) -> Entity<super::thread::ThreadView> {
    cx.dispatch_action(NewThreadIn { id });
    cx.run_until_parked();
    let view = rig.ws.read_with(cx, |ws, _| ws.current_thread()).expect("a draft shows");
    view.update_in(cx, |v, window, cx| v.submit_remote("turn", window, cx))
        .expect("sent");
    wait_until(cx, "the draft is a thread", |cx| {
        view.read_with(cx, |v, _| v.thread.is_some())
    });
    view
}

fn docked(panel: &Entity<TerminalPanel>, cx: &mut VisualTestContext) -> bool {
    panel.read_with(cx, |p, _| p.docked)
}

/// The tab opened last, once there are `n`.
fn nth_tab(rig: &Rig, n: usize, cx: &mut VisualTestContext) -> Entity<TerminalPanel> {
    wait_until(cx, "the new terminal", |cx| {
        rig.ws.read_with(cx, |ws, _| ws.terminals.len() == n)
    });
    rig.ws.read_with(cx, |ws, _| ws.terminals[n - 1].clone())
}

fn shutdown(rig: &Rig, cx: &mut VisualTestContext) {
    rig.ws.read_with(cx, |ws, cx| {
        for p in &ws.terminals {
            p.read(cx).shutdown(cx);
        }
    });
}

#[gpui::test]
fn a_restored_tab_of_another_project_never_shows_under_this_thread(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, bind_api);
    let (a, b) = two_projects(&rig, cx);
    let (api, bound) = (rig.home.join("code/api"), rig.home.join("bound"));
    // B's tab from an earlier launch, saved with no thread (a draft's or a closed thread's).
    let saved = SavedTerminalTab {
        thread: None,
        name: None,
        panes: PaneTree::Leaf(bound.clone()),
    };
    rig.ws
        .update_in(cx, |ws, window, cx| ws.restore_terminals(vec![saved], window, cx));
    let theirs = nth_tab(&rig, 1, cx);

    let mine_thread = thread_in(a, cx, &rig);
    cx.run_until_parked();
    assert!(!docked(&theirs, cx), "B's tab is not in A's drawer");

    // The Terminal bar under the chat (Show terminal).
    cx.dispatch_action(ToggleBottomPanel);
    let mine = nth_tab(&rig, 2, cx);
    assert!(docked(&mine, cx) && !docked(&theirs, cx));
    let (cwd, account, number) = mine.read_with(cx, |p, cx| {
        let pane = &p.panes[0];
        (
            pane.view.read(cx).terminal().cwd().to_path_buf(),
            pane.account.as_ref().map(|a| a.id.clone()),
            p.number,
        )
    });
    assert_eq!(cwd, api, "A's folder");
    assert_eq!(account.as_deref(), Some("home"), "A's account");
    assert_eq!(number, 1, "numbered among A's terminals only");
    assert_eq!(
        config_dir(&mine, 0, cx),
        rig.home.join(".claude-home").display().to_string(),
        "the shell runs under A's account"
    );

    // B's own thread shows the restored tab, and not A's.
    thread_in(b, cx, &rig);
    cx.run_until_parked();
    assert!(docked(&theirs, cx), "B's tab shows with B's thread");
    assert!(!docked(&mine, cx));
    assert_eq!(
        config_dir(&theirs, 0, cx),
        rig.home.join(".claude-work").display().to_string(),
        "B's tab kept running under B's account"
    );

    rig.ws.update_in(cx, |ws, window, cx| {
        ws.show(Page::Thread(mine_thread.downgrade()), window, cx)
    });
    cx.run_until_parked();
    assert!(docked(&mine, cx) && !docked(&theirs, cx), "back in A");
    shutdown(&rig, cx);
}

#[gpui::test]
fn switching_threads_shows_each_ones_own_terminals(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, bind_api);
    let (a, b) = two_projects(&rig, cx);
    let first = thread_in(a, cx, &rig);
    cx.dispatch_action(NewTerminal);
    let mine = nth_tab(&rig, 1, cx);
    let second = thread_in(b, cx, &rig);
    cx.dispatch_action(NewTerminal);
    let theirs = nth_tab(&rig, 2, cx);
    assert!(docked(&theirs, cx) && !docked(&mine, cx), "B shows B's");

    rig.ws
        .update_in(cx, |ws, window, cx| ws.show(Page::Thread(first.downgrade()), window, cx));
    cx.run_until_parked();
    assert!(docked(&mine, cx) && !docked(&theirs, cx), "A shows A's");
    rig.ws
        .update_in(cx, |ws, window, cx| ws.show(Page::Thread(second.downgrade()), window, cx));
    cx.run_until_parked();
    assert!(docked(&theirs, cx) && !docked(&mine, cx), "B again");

    thread_in(a, cx, &rig);
    cx.dispatch_action(NewTerminal);
    let other = nth_tab(&rig, 3, cx);
    assert!(docked(&other, cx) && !docked(&mine, cx) && !docked(&theirs, cx));
    assert_eq!(
        other.read_with(cx, |p, _| p.number),
        1,
        "a second thread in A numbers its first terminal 1, not \"api 2\""
    );
    shutdown(&rig, cx);
}

/// A thread's own tab whose shell was built for another account (its folder was rebound before the tab was restored)
/// stays out of that thread's drawer.
#[gpui::test]
fn an_owned_tab_under_another_account_stays_out_of_its_threads_drawer(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, bind_api);
    let (_, b) = two_projects(&rig, cx);
    let bound = rig.home.join("bound");
    let view = thread_in(b, cx, &rig);
    let thread_id = view.read_with(cx, |v, _| v.thread.as_ref().map(|t| t.id));
    rig.ws.update(cx, |ws, cx| {
        ws.config.remove_binding(&bound).expect("unbind");
        ws.config
            .add_binding(Binding::new(bound.clone(), "home".into()))
            .expect("rebind");
        ws.push_config(cx);
    });
    cx.run_until_parked();

    let saved = SavedTerminalTab {
        thread: thread_id,
        name: None,
        panes: PaneTree::Leaf(bound.clone()),
    };
    rig.ws
        .update_in(cx, |ws, window, cx| ws.restore_terminals(vec![saved], window, cx));
    let tab = nth_tab(&rig, 1, cx);
    cx.run_until_parked();
    let account = tab.read_with(cx, |p, _| p.panes[0].account.as_ref().map(|a| a.id.clone()));
    assert_eq!(account.as_deref(), Some("home"), "the shell was built for HOME");
    assert!(!docked(&tab, cx), "a HOME shell never shows under a WORK thread");
    shutdown(&rig, cx);
}

/// A draft whose folder is rebound to another account drops the old account's shell from its drawer at once.
#[gpui::test]
fn a_rebound_drafts_drawer_drops_the_old_accounts_shell(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, bind_api);
    let (a, _) = two_projects(&rig, cx);
    let api = rig.home.join("code/api");
    cx.dispatch_action(NewThreadIn { id: a });
    cx.run_until_parked();
    cx.dispatch_action(NewTerminal);
    let tab = nth_tab(&rig, 1, cx);
    // Opened with the draft, then the draft is closed: the tab has no thread and goes by folder and account.
    rig.ws.update_in(cx, |ws, window, cx| {
        let draft = ws.current_thread().expect("the draft");
        ws.orphan_terminals(draft.entity_id(), window, cx)
    });
    assert!(docked(&tab, cx), "HOME's shell shows with HOME's draft");
    rig.ws.update(cx, |ws, cx| {
        ws.config.remove_binding(&api).expect("unbind");
        ws.config
            .add_binding(Binding::new(api.clone(), "work".into()))
            .expect("rebind");
        ws.push_config(cx);
    });
    cx.run_until_parked();
    assert!(!docked(&tab, cx), "the old account's shell leaves the drawer");
    shutdown(&rig, cx);
}
