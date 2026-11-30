//! #83: a side chat in the narrow tools panel wraps its composer footer, and no divider is left at the end (or the
//! start) of a line: each one sits between two footer items on its own line.

use super::side_chat::SideAsk;
use super::thread::ThreadViewEvent;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::{Bounds, Pixels, px, size};

fn same_line(a: Bounds<Pixels>, b: Bounds<Pixels>) -> bool {
    let mid = a.center().y;
    mid >= b.top() && mid <= b.bottom()
}

#[gpui::test]
fn a_wrapped_side_chat_footer_leaves_no_divider_dangling(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(1200.), px(800.)));
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    thread.update(cx, |_, cx| {
        cx.emit(ThreadViewEvent::Side(SideAsk::New(None)))
    });
    wait_until(cx, "the side chat pane", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == 1)
    });
    cx.run_until_parked();
    let footer_id = ws
        .read_with(cx, |ws, cx| ws.side_chats.first().map(|s| s.read(cx).view.entity_id()))
        .expect("the side chat's thread view");
    let by = |cx: &mut gpui::VisualTestContext, name: &str| {
        cx.debug_bounds(Box::leak(format!("{name}-{footer_id}").into_boxed_str()))
    };
    let items: Vec<Bounds<Pixels>> = (0..32).filter_map(|i| by(cx, &format!("footer-item-{i}"))).collect();
    let dividers: Vec<Bounds<Pixels>> =
        (0..32).filter_map(|i| by(cx, &format!("footer-divider-{i}"))).collect();
    assert!(!dividers.is_empty(), "precondition: the footer has dividers");
    let lines = items
        .iter()
        .map(|b| (b.top() / px(1.)).round() as i64)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    assert!(lines >= 2, "precondition: the side chat's footer wraps (items {items:?})");
    for d in &dividers {
        let left = items.iter().any(|i| same_line(*d, *i) && i.right() <= d.left() + px(0.5));
        let right = items.iter().any(|i| same_line(*d, *i) && i.left() >= d.right() - px(0.5));
        assert!(
            left && right,
            "DANGLING_DIVIDER: {d:?} needs an item on each side on its line (items {items:?})"
        );
    }
}
