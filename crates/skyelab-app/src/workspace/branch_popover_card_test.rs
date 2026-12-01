//! Opening the thread details card leaves a branch picker open in the footer's popover alone: the card resets only
//! its own pages and pickers.

use super::worktree_thread_test::{fixture, open_thread};
use gpui::TestAppContext;

#[gpui::test]
fn opening_the_card_keeps_the_footer_branch_popover(cx: &mut TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    let picker = thread.read_with(cx, |t, _| t.branch_picker.clone());
    picker.update_in(cx, |p, window, cx| p.open_anchored(window, cx));
    cx.run_until_parked();
    ws.update(cx, |ws, cx| ws.set_details_open(true, cx));
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.details_open), "precondition: the card opened");
    assert!(
        picker.read_with(cx, |p, _| p.open && p.anchored.is_some()),
        "POPOVER_CLOSED: opening the card closed the footer's branch picker"
    );
}
