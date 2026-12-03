//! #83: a composer footer leaves no divider at the end (or the start) of its row: each one sits between two footer
//! items. Since #142 the row never wraps (`footer_one_row_test.rs`). Since #252 a chip with no room for its label
//! moves into the "…" and takes its divider with it; since #260 a side chat's footer has no machine chip, so it holds
//! no chip to divide at all. Both are checked: the thread's footer across the widths that move its machine, and the
//! side chat's in the narrow tools panel.

use super::composer_footer_overflow_test::{docks, redraw};
use super::side_chat::SideAsk;
use super::thread::ThreadViewEvent;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::{Bounds, EntityId, Pixels, VisualTestContext, px, size};

fn same_line(a: Bounds<Pixels>, b: Bounds<Pixels>) -> bool {
    let mid = a.center().y;
    mid >= b.top() && mid <= b.bottom()
}

fn by(cx: &mut VisualTestContext, name: &str, id: EntityId) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(Box::leak(format!("{name}-{id}").into_boxed_str()))
}

/// View `id`'s footer: on one row, nothing over its neighbour or past the footer, every divider between two items.
/// Returns how many dividers it drew.
fn no_dangling_divider(cx: &mut VisualTestContext, id: EntityId, at: &str) -> usize {
    let footer = by(cx, "composer-footer", id).expect("the footer");
    let items: Vec<Bounds<Pixels>> = (0..32).filter_map(|i| by(cx, &format!("footer-item-{i}"), id)).collect();
    let dividers: Vec<Bounds<Pixels>> = (0..32).filter_map(|i| by(cx, &format!("footer-divider-{i}"), id)).collect();
    let lines = items
        .iter()
        .map(|b| (b.center().y / px(1.)).round() as i64)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    assert_eq!(lines, 1, "one row (#142) at {at}: {items:?}");
    // Nothing on a line draws over its neighbour (an item squeezed below its content spills its text), and every
    // divider keeps its 1 px.
    for (i, a) in items.iter().enumerate() {
        for b in items.iter().skip(i + 1) {
            assert!(
                !same_line(*a, *b) || a.right() <= b.left() + px(0.5) || b.right() <= a.left() + px(0.5),
                "OVERLAP at {at}: {a:?} and {b:?}"
            );
        }
    }
    for b in items.iter().chain(&dividers) {
        assert!(b.right() <= footer.right() + px(0.5), "FOOTER_SPILLS at {at}: {b:?} past {footer:?}");
    }
    // The account's slot never shrinks below its chip (docs/gpui/fitting.md).
    let slot = by(cx, "footer-item-1", id).expect("the account's slot");
    let chip = by(cx, "footer-account", id).expect("the account chip");
    assert!(chip.right() <= slot.right() + px(0.5), "ACCOUNT_SPILLS at {at}: {chip:?} past {slot:?}");
    for d in &dividers {
        assert!(d.size.width >= px(0.5), "DIVIDER_GONE at {at}: {d:?}");
        let left = items.iter().any(|i| same_line(*d, *i) && i.right() <= d.left() + px(0.5));
        let right = items.iter().any(|i| same_line(*d, *i) && i.left() >= d.right() - px(0.5));
        assert!(
            left && right,
            "DANGLING_DIVIDER at {at}: {d:?} needs an item on each side on its line (items {items:?})"
        );
    }
    dividers.len()
}

#[gpui::test]
fn a_footer_leaves_no_divider_dangling(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(1200.), px(800.)));
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    let id = thread.entity_id();
    docks(&ws, true, false, cx);
    let mut moved = 0;
    for w in (700..=1500).step_by(20) {
        cx.simulate_resize(size(px(w as f32), px(800.)));
        redraw(&thread, cx);
        no_dangling_divider(cx, id, &format!("{w} pt"));
        moved += usize::from(by(cx, "footer-more", id).is_some());
    }
    assert!(moved > 0, "precondition: some width moves the machine into the \"…\"");
    // The side chat in the narrow tools panel: no machine (#260) and no checkout (#236), so nothing to divide.
    cx.simulate_resize(size(px(1200.), px(800.)));
    thread.update(cx, |_, cx| cx.emit(ThreadViewEvent::Side(SideAsk::New(None))));
    wait_until(cx, "the side chat pane", |cx| ws.read_with(cx, |ws, _| ws.side_chats.len() == 1));
    cx.run_until_parked();
    let side = ws
        .read_with(cx, |ws, cx| ws.side_chats.first().map(|s| s.read(cx).view.entity_id()))
        .expect("the side chat's thread view");
    assert_eq!(no_dangling_divider(cx, side, "the side chat"), 0, "a side chat's footer draws no divider");
}
