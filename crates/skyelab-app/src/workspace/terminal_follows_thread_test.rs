//! Acceptance (#66): a terminal opened for the shown thread runs in that thread's folder under its account, even after
//! Add project selected another project while the thread was still a draft.

use super::add_project_rig::rig;
use super::terminal_restore_test::config_dir;
use super::threads_test::wait_until;
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::Binding;

fn project_id(ws: &Entity<Workspace>, dir: &std::path::Path, cx: &mut VisualTestContext) -> i64 {
    ws.read_with(cx, |ws, _| ws.projects.iter().find(|p| p.path == dir).map(|p| p.id))
        .expect("project listed")
}

#[gpui::test]
fn a_sent_drafts_terminal_opens_in_its_folder_under_its_account(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, |home, c| {
        c.add_binding(Binding::new(home.join("code/api"), "home".into()))
            .expect("bind ~/code/api");
    });
    cx.executor().allow_parking();
    let (api, bound) = (rig.home.join("code/api"), rig.home.join("bound"));
    rig.ws.update(cx, |ws, cx| ws.add_project(api.clone(), cx));
    rig.wait_project(&api, cx);
    let a = project_id(&rig.ws, &api, cx);
    cx.dispatch_action(NewThreadIn { id: a });
    cx.run_until_parked();
    let draft = rig
        .ws
        .read_with(cx, |ws, _| ws.current_thread())
        .expect("A's draft shows");

    // Add project B (bound to WORK) while A's draft stays on screen, then send the draft's first prompt.
    rig.ws.update(cx, |ws, cx| ws.add_project(bound.clone(), cx));
    rig.wait_project(&bound, cx);
    wait_until(cx, "B is selected", |cx| {
        rig.ws
            .read_with(cx, |ws, _| ws.project.as_ref().is_some_and(|p| p.path == bound))
    });
    draft
        .update_in(cx, |v, window, cx| v.submit_remote("turn", window, cx))
        .expect("sent");
    wait_until(cx, "the draft is a thread in A", |cx| {
        draft.read_with(cx, |v, _| v.thread.as_ref().is_some_and(|t| t.account_id == "home"))
    });

    cx.dispatch_action(NewTerminal);
    wait_until(cx, "a terminal", |cx| {
        rig.ws.read_with(cx, |ws, _| !ws.terminals.is_empty())
    });
    let panel = rig.ws.read_with(cx, |ws, _| ws.terminals[0].clone());
    let (cwd, account) = panel.read_with(cx, |p, cx| {
        let pane = &p.panes[0];
        (
            pane.view.read(cx).terminal().cwd().to_path_buf(),
            pane.account.as_ref().map(|a| a.id.clone()),
        )
    });
    assert_eq!(cwd, api, "the thread's folder, not the added project's");
    assert_eq!(account.as_deref(), Some("home"), "the thread's account");
    assert_eq!(
        config_dir(&panel, 0, cx),
        rig.home.join(".claude-home").display().to_string(),
        "the shell runs under the thread's account"
    );
}
