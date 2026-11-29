//! Acceptance (#50): the parent's "Started a thread" row links the child it started, and a click opens it.
#![cfg(unix)]

use super::delegation_test::{open, rig, start, wait_until};
use gpui::TestAppContext;

#[gpui::test]
fn the_start_row_links_its_child_and_a_click_opens_it(cx: &mut TestAppContext) {
    let (rig, accounts, config) = rig();
    let (ws, cx) = open(&rig, accounts, config, cx);
    let parent = start(&ws, rig.work_a, &format!("delegate {}", rig.work_b), cx);
    let mut child = None;
    wait_until(cx, "the child listed", |cx| {
        child = parent.read_with(cx, |p, _| p.children.first().map(|c| c.id));
        child.is_some()
    });
    let child = child.expect("waited");
    let selector: &'static str = Box::leak(format!("tool-child-link-{child}").into_boxed_str());
    wait_until(cx, "the start row's link to the child drawn", |cx| {
        parent.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        cx.debug_bounds(selector).is_some()
    });
    let link = cx.debug_bounds(selector).expect("the link");
    cx.simulate_click(link.center(), gpui::Modifiers::none());
    wait_until(cx, "the child shown", |cx| {
        ws.read_with(cx, |ws, cx| ws.shows_thread(child, cx))
    });
}
