//! #178 kept #69's order: a side chat footer short of room cuts the machine name (down to its 60 px floor) before the
//! account, and the account is only cut once the machine can give no more.

use super::side_chat_account_cut_test::{by, resize_dock, side_chat};
use crate::workspace::worktree_thread_test::fixture;
use gpui::px;

#[gpui::test]
fn the_account_gives_way_only_after_the_machine(cx: &mut gpui::TestAppContext) {
    let mut f = fixture();
    let (ws, id, cx) = side_chat(&mut f, px(1600.), px(600.), cx);
    let whole = |cx: &mut gpui::VisualTestContext| {
        (
            by(cx, "footer-machine", id).expect("the machine chip").size.width,
            by(cx, "footer-account", id).expect("the account chip").size.width,
        )
    };
    let (machine_whole, account_whole) = whole(cx);
    let mut machine_cut = 0;
    for dock in (260..=600).step_by(4) {
        resize_dock(&ws, px(dock as f32), cx);
        let (machine, account) = whole(cx);
        if machine > px(60.5) && machine < machine_whole - px(0.5) {
            machine_cut += 1;
            assert!(
                account >= account_whole - px(0.01),
                "ACCOUNT_FIRST: at a {dock} px dock the account is {account:?} of {account_whole:?} while the \
                 machine still has {machine:?} of {machine_whole:?}"
            );
        }
        assert!(machine >= px(59.5), "MACHINE_GONE: at a {dock} px dock the machine is {machine:?}");
    }
    assert!(machine_cut > 0, "precondition: some dock width cuts the machine name but not to its floor");
}
