//! Acceptance (#235's comment): the composer footer's "Open Changes" button moves the keys into the Changes panel;
//! the `OpenChanges` action run while typing in the prompt leaves them in the prompt.

use super::changes_model_test::git;
use super::thread::ThreadView;
use super::thread_worktree::OpenChanges;
use super::threads_test::{fixture, open_workspace, project_thread, setup, wait_until};
use super::Workspace;
use crate::ui::test_support::snapshots;
use gpui::{Entity, TestAppContext, VisualTestContext, px, size};

fn thread_with_changes(cx: &mut TestAppContext) -> (Entity<Workspace>, Entity<ThreadView>, &mut VisualTestContext) {
    setup(cx);
    let f = fixture(true);
    git(&f.project_dir, &["init", "-q", "-b", "main"]);
    std::fs::write(f.project_dir.join("notes.md"), "one\n").expect("file");
    git(&f.project_dir, &["add", "-A"]);
    git(&f.project_dir, &["commit", "-q", "-m", "init"]);
    std::fs::write(f.project_dir.join("notes.md"), "two\n").expect("edit");
    let (ws, cx) = open_workspace(&f, cx);
    cx.update(|window, _| window.activate_window());
    let thread = project_thread(&f, &ws, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    wait_until(cx, "the footer's Open Changes button", |cx| {
        thread.read_with(cx, |t, _| t.composer.footer.changes.is_some())
    });
    std::mem::forget(f); // the fixture's folders outlive the test's windows
    (ws, thread, cx)
}

fn changes_has_focus(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
    ws.update_in(cx, |ws, window, cx| {
        ws.changes_views
            .last()
            .and_then(|c| c.upgrade())
            .is_some_and(|c| gpui::Focusable::focus_handle(c.read(cx), cx).contains_focused(window, cx))
    })
}

#[gpui::test]
fn the_footer_button_moves_the_keys_into_changes(cx: &mut TestAppContext) {
    let (ws, _thread, cx) = thread_with_changes(cx);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let button = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.path().last() == Some(&gpui::ElementId::Name("footer-changes".into())))
        .expect("the footer draws Open Changes");
    cx.simulate_click(button.bounds().center(), gpui::Modifiers::none());
    cx.run_until_parked();
    cx.run_until_parked();
    assert!(changes_has_focus(&ws, cx), "STAYED: the keys stayed on the footer button after Open Changes");
    if let Some(p) = super::focus_rig::stop_problem(cx) {
        panic!("UNNAMED: after Open Changes, {p}");
    }
}

#[gpui::test]
fn the_action_while_typing_leaves_the_keys_in_the_prompt(cx: &mut TestAppContext) {
    let (ws, thread, cx) = thread_with_changes(cx);
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.run_until_parked();
    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    cx.run_until_parked();
    assert!(
        ws.read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()).is_some()),
        "precondition: Changes opened"
    );
    let in_prompt = thread.update_in(cx, |t, window, cx| gpui::Focusable::focus_handle(t.prompt.read(cx), cx).is_focused(window));
    assert!(in_prompt, "MOVED: the action pulled the keys out of the prompt");
}
