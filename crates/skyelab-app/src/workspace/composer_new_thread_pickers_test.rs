//! Acceptance (#126): before the first send, a new thread's composer footer picks the branch (it opens the branch
//! picker) and the checkout from a menu that says what each choice does, instead of a toggle that flips silently.

use super::worktree_thread_test::{fixture, open_thread};
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::accesskit::Role;
use gpui::{Modifiers, VisualTestContext};
use gpui::TestAppContext;

fn find(cx: &mut VisualTestContext, what: &str, ok: impl Fn(&ElementSnapshot) -> bool) -> ElementSnapshot {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.visible() && ok(s))
        .unwrap_or_else(|| panic!("no visible {what}"))
}

fn click(cx: &mut VisualTestContext, node: ElementSnapshot) {
    let at = node.bounds().center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn footer_branch_opens_the_picker(cx: &mut TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    cx.run_until_parked();
    assert!(thread.read_with(cx, |t, _| t.thread.is_none()), "nothing sent yet");
    let branch = find(cx, "footer branch", |s| {
        s.label().is_some_and(|l| l.starts_with("Branch: ")) && s.role() == Some(Role::Button)
    });
    click(cx, branch);
    assert!(
        thread.read_with(cx, |t, cx| t.branch_picker.read(cx).open),
        "NO_BRANCH_PICKER: the footer's branch opened nothing"
    );
    assert!(
        !ws.read_with(cx, |ws, _| ws.details_open),
        "the picker opens on its chip, not in the details card (#142)"
    );
}

#[gpui::test]
fn checkout_is_a_menu(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.run_until_parked();
    assert!(!thread.read_with(cx, |t, _| t.wt.use_worktree));
    let checkout = find(cx, "checkout control", |s| s.label() == Some("Checkout: Local checkout"));
    click(cx, checkout);
    assert!(
        !thread.read_with(cx, |t, _| t.wt.use_worktree),
        "SILENT_FLIP: a click on the checkout changed it without a choice"
    );
    let item = find(cx, "New worktree menu item", |s| {
        s.role() == Some(Role::MenuItem) && s.label().is_some_and(|l| l.starts_with("New worktree"))
    });
    click(cx, item);
    assert!(thread.read_with(cx, |t, _| t.wt.use_worktree), "the pick applies");
}

/// Once sent, a new thread is starting and its row lands later: the footer drops the pickers at the send, not when
/// the row lands (they would act on a thread already starting, and the footer would change size mid-turn).
#[gpui::test]
fn a_starting_thread_offers_no_pickers(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.run_until_parked();
    let pickers = |cx: &mut VisualTestContext| {
        cx.update(|window, _| snapshots(window))
            .into_iter()
            .filter(|s| s.visible() && s.role() == Some(Role::Button))
            .filter_map(|s| s.label().map(str::to_owned))
            .filter(|l| l.starts_with("Branch: ") || l.starts_with("Checkout: "))
            .count()
    };
    assert_eq!(pickers(cx), 2, "before the send: branch and checkout");
    thread.update(cx, |t, cx| {
        t.starting = true;
        cx.notify()
    });
    cx.run_until_parked();
    assert_eq!(pickers(cx), 0, "PICKERS_WHILE_STARTING");
}
