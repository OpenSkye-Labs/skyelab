//! #178 kept #69's order: a footer short of room lets the machine give way before the account, and the account is only
//! cut once the machine can give no more. Since #175 the machine gives way whole (a name cut to a stub says nothing),
//! since #252 into the footer's "…". Since #260 a side chat has no machine chip (it runs on its thread's machine), so
//! the order is checked on the thread's own footer, under the same long account name, as the window narrows.

use super::composer_footer_overflow_test::{docks, redraw_named};
use super::side_chat_account_cut_test::{LONG, by, with_meter};
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::{px, size};

/// A short machine name: room for it beside the long account in a wide window (and, since #287, the branch's caret;
/// since #310, the permissions chip).
const MACHINE: &str = "Mac";

#[gpui::test]
fn the_account_gives_way_only_after_the_machine(cx: &mut gpui::TestAppContext) {
    let mut f = fixture();
    f.config.accounts[0].label = LONG.into();
    let (ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(1940.), px(800.)));
    send(cx);
    wait_until(cx, "the turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    with_meter(&thread, cx);
    docks(&ws, true, true, cx);
    let id = thread.entity_id();
    redraw_named(&thread, MACHINE, cx);
    let account_whole = by(cx, "footer-account", id).expect("the account chip").size.width;
    assert!(
        by(cx, "footer-machine", id).is_some(),
        "precondition: a wide window shows the machine with its name"
    );
    let mut machine_first = 0;
    for w in (700..=1940).step_by(10) {
        cx.simulate_resize(size(px(w as f32), px(800.)));
        redraw_named(&thread, MACHINE, cx);
        let machine = by(cx, "footer-machine", id);
        let account = by(cx, "footer-account", id).expect("the account chip").size.width;
        let account_cut = account < account_whole - px(0.01);
        assert!(
            !account_cut || machine.is_none(),
            "ACCOUNT_FIRST: at {w} pt the account ({LONG:?}) is {account:?} of {account_whole:?} while the machine \
             keeps its place ({machine:?})"
        );
        machine_first += usize::from(machine.is_none() && !account_cut);
    }
    assert!(
        machine_first > 0,
        "precondition: some width moves the machine into the \"…\" while the account stays whole"
    );
}
