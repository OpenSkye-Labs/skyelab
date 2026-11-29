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

/// Adds project A (`~/code/api`, account HOME) and opens its draft, then adds B (`~/bound`, WORK) while the draft stays
/// on screen and sends the draft's first prompt: B is selected, A's thread shows.
fn sent_draft_after_adding_b(
    rig: &super::add_project_rig::Rig,
    cx: &mut VisualTestContext,
) -> (i64, Entity<super::thread::ThreadView>) {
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
    (a, draft)
}

fn bind_api(home: &std::path::Path, c: &mut AccountsConfig) {
    c.add_binding(Binding::new(home.join("code/api"), "home".into()))
        .expect("bind ~/code/api");
}

/// The first terminal's folder and account.
fn first_terminal(rig: &super::add_project_rig::Rig, cx: &mut VisualTestContext) -> (std::path::PathBuf, Option<String>) {
    wait_until(cx, "a terminal", |cx| {
        rig.ws.read_with(cx, |ws, _| !ws.terminals.is_empty())
    });
    let panel = rig.ws.read_with(cx, |ws, _| ws.terminals[0].clone());
    panel.read_with(cx, |p, cx| {
        let pane = &p.panes[0];
        (
            pane.view.read(cx).terminal().cwd().to_path_buf(),
            pane.account.as_ref().map(|a| a.id.clone()),
        )
    })
}

#[gpui::test]
fn a_sent_drafts_terminal_opens_in_its_folder_under_its_account(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, bind_api);
    sent_draft_after_adding_b(&rig, cx);
    cx.dispatch_action(NewTerminal);
    let (cwd, account) = first_terminal(&rig, cx);
    assert_eq!(cwd, rig.home.join("code/api"), "the thread's folder, not the added project's");
    assert_eq!(account.as_deref(), Some("home"), "the thread's account");
    let panel = rig.ws.read_with(cx, |ws, _| ws.terminals[0].clone());
    assert_eq!(
        config_dir(&panel, 0, cx),
        rig.home.join(".claude-home").display().to_string(),
        "the shell runs under the thread's account"
    );
}

#[gpui::test]
fn the_palettes_scripts_are_the_shown_threads_and_run_under_its_account(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, bind_api);
    let (a, _draft) = sent_draft_after_adding_b(&rig, cx);
    let b = project_id(&rig.ws, &rig.home.join("bound"), cx);
    let store = rig.ws.read_with(cx, |ws, _| ws.backend.store.clone());
    let script = {
        let store = store.lock().expect("lock");
        store.add_project_script(b, "B only", "true", false).expect("add");
        store.add_project_script(a, "Dev", "true", false).expect("add")
    };
    rig.ws.update(cx, |ws, cx| ws.load_scripts(cx));
    wait_until(cx, "A's scripts in the palette", |cx| {
        rig.ws.read_with(cx, |ws, _| {
            ws.scripts.iter().map(|s| s.id).collect::<Vec<_>>() == [script.id]
        })
    });
    cx.dispatch_action(super::scripts::RunProjectScript { id: script.id });
    let (cwd, account) = first_terminal(&rig, cx);
    assert_eq!(cwd, rig.home.join("code/api"), "the thread's folder, not the selected project's");
    assert_eq!(account.as_deref(), Some("home"));
}

/// A draft sent to several models shows the Compare page: its terminal is still the compared threads'.
#[gpui::test]
fn a_compare_pages_terminal_opens_in_its_threads_folder_under_their_account(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = rig(cx, bind_api);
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
    rig.ws.update(cx, |ws, cx| ws.add_project(bound.clone(), cx));
    rig.wait_project(&bound, cx);
    wait_until(cx, "B is selected", |cx| {
        rig.ws
            .read_with(cx, |ws, _| ws.project.as_ref().is_some_and(|p| p.path == bound))
    });
    draft.update(cx, |v, _| {
        v.composer.compare = Some(super::compare::Compare {
            models: vec!["opus".into(), "sonnet".into()],
            worktrees: false,
        })
    });
    draft.update_in(cx, |v, window, cx| {
        v.prompt.update(cx, |p, cx| p.set_value("turn", window, cx))
    });
    let home = rig
        .ws
        .read_with(cx, |ws, _| ws.config.accounts.iter().find(|a| a.id == "home").cloned())
        .expect("home account");
    rig.ws
        .update_in(cx, |ws, window, cx| ws.compare_send(&draft, &home, window, cx));
    cx.run_until_parked();
    assert!(
        rig.ws
            .read_with(cx, |ws, _| matches!(ws.page, center::Page::Compare(_))),
        "the Compare page shows A's threads"
    );
    cx.dispatch_action(NewTerminal);
    let (cwd, account) = first_terminal(&rig, cx);
    assert_eq!(cwd, api, "the compared threads' folder, not the added project's");
    assert_eq!(account.as_deref(), Some("home"), "the compared threads' account");
}
