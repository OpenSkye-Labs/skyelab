use super::timeline_smooth_follow_test::{below_end, rest, running_thread, settle, tall};
use gpui::TestAppContext;

#[gpui::test]
fn a_queued_send_mid_turn_keeps_following_the_end(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let rest = rest(&view, cx);
    view.update(cx, |v, cx| {
        v.own_list().scroll_to_end();
        cx.notify();
    });
    cx.run_until_parked();
    view.update(cx, |v, cx| v.push(&tall(0), cx));
    cx.run_until_parked();
    settle(cx);
    let gap = below_end(&view, rest, cx);
    assert!(gap.abs() <= 1., "a send mid-turn stopped the follow: {gap} px above the end");
}
