//! #178 kept #69's order: a side chat footer short of room lets the machine give way before the account, and the
//! account is only cut once the machine can give no more. Since #175 the machine gives way by dropping its name for
//! its icon (a name cut to a stub says nothing), not by cutting to a 60 px floor.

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
    // The icon alone (with its chevron) is under 50 px; a chip with its name is wider.
    let icon_only = |w: gpui::Pixels| w < px(50.);
    let mut machine_first = 0;
    for dock in (260..=600).step_by(4) {
        resize_dock(&ws, px(dock as f32), cx);
        let (machine, account) = whole(cx);
        let account_cut = account < account_whole - px(0.01);
        assert!(
            !account_cut || icon_only(machine),
            "ACCOUNT_FIRST: at a {dock} px dock the account is {account:?} of {account_whole:?} while the \
             machine still shows its name ({machine:?} of {machine_whole:?})"
        );
        machine_first += usize::from(icon_only(machine) && !account_cut);
        assert!(machine >= px(30.), "MACHINE_GONE: at a {dock} px dock the machine is {machine:?}");
    }
    assert!(
        machine_first > 0,
        "precondition: some dock width drops the machine's name while the account stays whole"
    );
}
