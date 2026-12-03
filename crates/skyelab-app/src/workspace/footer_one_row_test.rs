//! #142: the composer footer stays on one row, as T3's does: at the default window size with the sidebar and the
//! tools panel open, and in a side chat in the narrow tools panel. Items give way by truncating, never by wrapping,
//! overlapping or running past the footer. Since #252 a chip with no room for its label moves into the "…"; since
//! #260 a side chat's footer has no machine chip, so it holds only the account and its meter.

use crate::ui::dock::DockPlacement;
use crate::workspace::side_chat::SideAsk;
use crate::workspace::thread::ThreadViewEvent;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::{Bounds, Pixels, VisualTestContext, px, size};

/// The footer's items and dividers drawn by thread view `view`.
fn parts(cx: &mut VisualTestContext, view: gpui::EntityId) -> Vec<Bounds<Pixels>> {
    let mut by = |name: String| cx.debug_bounds(Box::leak(name.into_boxed_str()));
    (0..32)
        .flat_map(|i| {
            [
                format!("footer-item-{i}-{view}"),
                format!("footer-divider-{i}-{view}"),
            ]
        })
        .filter_map(&mut by)
        .collect()
}

/// View `view`'s own footer row.
fn footer(cx: &mut VisualTestContext, view: gpui::EntityId) -> Bounds<Pixels> {
    cx.debug_bounds(Box::leak(format!("composer-footer-{view}").into_boxed_str()))
        .expect("the footer")
}

/// The parts (at least `min`) on one row, apart, and none past `right_edge`, the footer's own edge.
fn one_row(parts: &[Bounds<Pixels>], min: usize, right_edge: Pixels) {
    assert!(
        parts.len() >= min,
        "precondition: the footer is drawn ({parts:?})"
    );
    let lines = parts
        .iter()
        .map(|b| (b.center().y / px(1.)).round() as i64)
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(lines.len(), 1, "FOOTER_WRAPS: {parts:?}");
    let mut sorted = parts.to_vec();
    sorted.sort_by(|a, b| a.left().partial_cmp(&b.left()).expect("a number"));
    for w in sorted.windows(2) {
        assert!(
            w[0].right() <= w[1].left() + px(0.5),
            "OVERLAP: {:?} and {:?}",
            w[0],
            w[1]
        );
    }
    for b in parts {
        assert!(
            b.right() <= right_edge + px(0.5),
            "FOOTER_SPILLS: {b:?} past {right_edge:?}"
        );
    }
}

#[gpui::test]
fn a_new_threads_footer_is_one_row_at_the_default_size(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |dock, cx| {
            if !dock.is_dock_open(DockPlacement::Right) {
                dock.toggle_dock(DockPlacement::Right, window, cx);
            }
        })
    });
    wait_until(cx, "the branch chip", |cx| {
        thread.read_with(cx, |t, _| t.composer.footer.branch.is_some())
    });
    cx.run_until_parked();
    let view = thread.entity_id();
    let footer = footer(cx, view);
    one_row(&parts(cx, view), 4, footer.right());
}

/// A draft's checkout and branch are menu buttons: with a long branch in a narrow footer, the machine and the checkout
/// move into the "…" (#252) and nothing draws over another.
#[gpui::test]
fn a_drafts_footer_is_one_row_in_a_narrow_window(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let ok = std::process::Command::new("git")
        .args(["checkout", "-q", "-b", "feature/a-long-branch-name-for-the-footer"])
        .current_dir(&f.project)
        .env_remove("GIT_DIR")
        .status()
        .expect("git")
        .success();
    assert!(ok, "git checkout -b");
    let (ws, thread, cx) = open_thread(&f, cx);
    // The live check's window: 1,400 wide with the sidebar and the tools panel open.
    cx.simulate_resize(size(px(1400.), px(900.)));
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |dock, cx| {
            if !dock.is_dock_open(DockPlacement::Right) {
                dock.toggle_dock(DockPlacement::Right, window, cx);
            }
        })
    });
    wait_until(cx, "the branch chip", |cx| {
        thread.read_with(cx, |t, _| t.composer.footer.branch.is_some())
    });
    cx.run_until_parked();
    let view = thread.entity_id();
    let footer = footer(cx, view);
    // The account, the git state, and the checkout menu or the "…" holding it.
    one_row(&parts(cx, view), 3, footer.right());
    let snaps = cx.update(|w, _| crate::ui::test_support::snapshots(w));
    let menu = snaps.iter().find(|s| s.label() == Some("Checkout: Local checkout")).map(|s| s.bounds());
    let more = snaps
        .iter()
        .find(|s| s.label().is_some_and(|l| l.starts_with("More footer controls") && l.contains("Local checkout")));
    match menu {
        Some(menu) => {
            let checkout = cx
                .debug_bounds(Box::leak(format!("footer-item-2-{view}").into_boxed_str()))
                .expect("the checkout slot");
            assert!(menu.right() <= checkout.right() + px(0.5), "CHECKOUT_CLIPPED: {menu:?} past {checkout:?}");
        }
        None => assert!(more.is_some(), "the checkout is neither in the footer nor in its \"…\""),
    }
}

#[gpui::test]
fn a_side_chats_footer_is_one_row_in_the_tools_panel(cx: &mut gpui::TestAppContext) {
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
    let view = ws
        .read_with(cx, |ws, cx| {
            ws.side_chats.first().map(|s| s.read(cx).view.entity_id())
        })
        .expect("the side chat's thread view");
    // The account and the (empty) git state: a side chat has no machine (#260) and no checkout (#236).
    let footer = footer(cx, view);
    one_row(&parts(cx, view), 2, footer.right());
}
