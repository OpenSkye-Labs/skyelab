//! #287: after the first send the footer's branch chip still opens the branch picker (it was plain text, so switching
//! meant opening Thread details), and the footer's "…" sits at the row's start, where the machine it holds was, not
//! between the checkout and the context meter.

use super::composer_footer_overflow_test::{docks, more_name, redraw};
use super::git_menu_signin_test::node_id;
use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::{Modifiers, px, size};

#[gpui::test]
fn a_sent_threads_branch_chip_opens_the_picker(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the turn ends and the footer reads the branch", |cx| {
        thread.read_with(cx, |t, _| {
            t.thread.is_some() && !t.turn_running() && t.composer.footer.branch.is_some()
        })
    });
    cx.run_until_parked();
    let chip = node_id(cx, "footer-branch-pick");
    assert_eq!(chip.label(), Some("Branch: main"), "BRANCH_CHIP_DEAD: named after the branch");
    cx.simulate_click(chip.bounds().center(), Modifiers::none());
    cx.run_until_parked();
    let picker = thread.read_with(cx, |t, _| t.branch_picker.clone());
    picker.read_with(cx, |p, _| {
        assert!(p.open && p.anchored.is_some(), "BRANCH_CHIP_DEAD: the chip opened no picker")
    });
}

#[gpui::test]
fn the_overflow_sits_at_the_footers_start(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the thread", |cx| thread.read_with(cx, |t, _| t.thread.is_some()));
    cx.run_until_parked();
    let id = thread.entity_id();
    let at = |cx: &mut gpui::VisualTestContext, key: &str| {
        cx.debug_bounds(Box::leak(format!("{key}-{id}").into_boxed_str()))
    };
    docks(&ws, true, true, cx);
    let mut seen = 0;
    for w in (860..=1300).step_by(40) {
        cx.simulate_resize(size(px(w as f32), px(800.)));
        redraw(&thread, cx);
        let Some(more) = at(cx, "footer-more") else { continue };
        seen += 1;
        let account = at(cx, "footer-account").expect("the account chip");
        assert!(
            more.right() <= account.left(),
            "MORE_IN_THE_MIDDLE: at {w} pt the \"…\" {more:?} is not before the account {account:?}"
        );
        assert!(more_name(cx).is_some_and(|n| n.contains("Machine: ")), "named after what it holds");
    }
    assert!(seen > 0, "precondition: some width moves the machine into the \"…\"");
}
