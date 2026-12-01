//! #83: a side chat's composer footer in the narrow tools panel leaves no divider at the end (or the start) of its
//! row: each one sits between two footer items. Since #142 the row never wraps (`footer_one_row_test.rs`).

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
        .map(|b| (b.center().y / px(1.)).round() as i64)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    assert_eq!(lines, 1, "one row (#142): {items:?}");
    // Nothing on a line draws over its neighbour (an item squeezed below its content spills its text), and every
    // divider keeps its 1 px.
    for (i, a) in items.iter().enumerate() {
        for b in items.iter().skip(i + 1) {
            assert!(
                !same_line(*a, *b) || a.right() <= b.left() + px(0.5) || b.right() <= a.left() + px(0.5),
                "OVERLAP: {a:?} and {b:?}"
            );
        }
    }
    for d in &dividers {
        assert!(d.size.width >= px(0.5), "DIVIDER_GONE: {d:?}");
    }
    // The line still fits the window: items give way by truncating, not by running past its edge.
    for b in items.iter().chain(&dividers) {
        assert!(b.right() <= px(1200.5), "FOOTER_SPILLS: {b:?} past the window");
    }
    // The account's slot never shrinks below its chip (docs/gpui/fitting.md).
    let slot = by(cx, "footer-item-1").expect("the account's slot");
    let chip = by(cx, "footer-account").expect("the account chip");
    assert!(chip.right() <= slot.right() + px(0.5), "ACCOUNT_SPILLS: {chip:?} past {slot:?}");
    // The machine chip stays inside its slot, its icon at least: a name that doesn't fit whole isn't drawn, since a
    // stub of it says nothing (#175, `composer_footer_fit_test.rs`).
    let slot = by(cx, "footer-item-0").expect("the machine's slot");
    let machine = by(cx, "footer-machine").expect("the side chat's machine chip");
    assert!(machine.size.width >= px(42.), "MACHINE_CHIP_GONE: {machine:?}");
    assert!(machine.right() <= slot.right() + px(0.5), "MACHINE_SPILLS: {machine:?} past {slot:?}");
    for d in &dividers {
        let left = items.iter().any(|i| same_line(*d, *i) && i.right() <= d.left() + px(0.5));
        let right = items.iter().any(|i| same_line(*d, *i) && i.left() >= d.right() - px(0.5));
        assert!(
            left && right,
            "DANGLING_DIVIDER: {d:?} needs an item on each side on its line (items {items:?})"
        );
    }
}
