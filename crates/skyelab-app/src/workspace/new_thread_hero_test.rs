//! #323: a new thread's empty page asks "What should we build in <project>?" (T3's draft hero) and offers "or start
//! without a project", which opens the scratch thread's account picker.

use super::composer_layout_test::{button, node};
use super::worktree_thread_test::{fixture, open_thread_with};
use gpui::accesskit::Role;
use gpui::{Modifiers, TestAppContext};

#[gpui::test]
fn a_new_thread_asks_what_to_build(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, _thread, cx) = open_thread_with(&f, true, cx);
    cx.run_until_parked();
    node(cx, "hero heading", |s| {
        s.role() == Some(Role::Heading) && s.label() == Some("What should we build in repo?")
    });
    let start = button(cx, "or start without a project");
    cx.simulate_click(start.bounds().center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        cx.update(crate::ui::has_active_dialog),
        "it opens the scratch thread's account picker"
    );
}

#[gpui::test]
fn a_scratch_thread_has_nothing_to_start_instead(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread_with(&f, true, cx);
    thread.update(cx, |t, cx| {
        t.project_name = "Scratch · acme".into();
        cx.notify()
    });
    cx.run_until_parked();
    node(cx, "hero heading", |s| {
        s.role() == Some(Role::Heading) && s.label() == Some("What should we build?")
    });
    let offered = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .any(|s| s.visible() && s.label() == Some("or start without a project"));
    assert!(!offered, "a scratch thread offers no scratch thread");
}
