//! #286: after the first message a thread can't move to another machine, so its footer chip is a plain label (T3's
//! locked environment), not a button that still opened the machine menu and added a device on a click. A draft's chip
//! still opens the menu, and on a started thread the footer "…" menu's Machines item is disabled.

use super::composer_footer_overflow_test::{MACHINE, redraw};
use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::{VisualTestContext, accesskit::Role, px, size};

fn chip(cx: &mut VisualTestContext) -> Option<ElementSnapshot> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label().is_some_and(|l| l.contains(MACHINE)) && s.visible())
}

#[gpui::test]
fn a_started_threads_machine_chip_is_a_plain_label(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    redraw(&thread, cx);
    let draft = chip(cx).expect("the draft's machine chip");
    assert_eq!(draft.role(), Some(Role::Button), "a draft's chip opens the menu");

    send(cx);
    wait_until(cx, "the thread", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some())
    });
    redraw(&thread, cx);
    let started = chip(cx).expect("the started thread's machine chip");
    assert_eq!(
        started.role(),
        Some(Role::Label),
        "a started thread's chip is a label, not a button: {:?}",
        started.label()
    );
    assert_eq!(started.label(), Some(format!("Runs on {MACHINE}").as_str()));
}
