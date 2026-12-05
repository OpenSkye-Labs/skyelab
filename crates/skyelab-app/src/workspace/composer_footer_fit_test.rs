//! Acceptance (#175): the composer footer never shows a machine or checkout label cut to a stub ("All…", "Lo…").
//! Across window widths around the reporter's 900 pt, with the sidebar open and closed and a long machine name, each
//! chip draws its whole label (a long machine name: at least its capped width) or none, and its accessible name
//! always holds the whole text. Since #252 a machine with no room for its name moves into the footer's "…", whose name
//! holds it.

use super::ThreadView;
use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;
use gpui::{Entity, VisualTestContext, px, size};

const MACHINE: &str = "Workstation of the Design Team";

/// The label each chip drew in a fresh frame, with its width (`None`: icon only), after the frame that measured the
/// room.
fn drawn(
    thread: &Entity<ThreadView>,
    cx: &mut VisualTestContext,
) -> (Option<(String, gpui::Pixels)>, Option<String>) {
    thread.update(cx, |t, cx| {
        t.composer.footer.machine = Some(MACHINE.into());
        cx.notify();
    });
    cx.run_until_parked();
    super::shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let shown = |key: &str| super::shown_text::shown(key).into_iter().next();
    let checkout = shown("footer-checkout-text").map(|(t, _)| t);
    (shown("footer-machine-text"), checkout)
}

fn names(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

#[gpui::test]
fn footer_chips_draw_their_whole_label_or_move_into_the_overflow(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the thread", |cx| thread.read_with(cx, |t, _| t.thread.is_some()));
    cx.run_until_parked();
    super::side_chat_account_cut_test::with_meter(&thread, cx);
    super::side_chat_account_cut_test::assert_meter_drew(thread.entity_id(), cx);
    let mut moved = 0;
    for sidebar in [true, false] {
        ws.update_in(cx, |ws, window, cx| {
            if ws.dock.read(cx).is_dock_open(DockPlacement::Right) {
                ws.toggle(DockPlacement::Right, window, cx);
            }
            if ws.dock.read(cx).is_dock_open(DockPlacement::Left) != sidebar {
                ws.toggle(DockPlacement::Left, window, cx);
            }
        });
        for w in (860..=1300).step_by(20) {
            cx.simulate_resize(size(px(w as f32), px(800.)));
            let (machine, checkout) = drawn(&thread, cx);
            let at = format!("{w} pt, sidebar {sidebar}");
            // A long name may be cut at the chip's cap, which still reads as the name; never to a stub.
            assert!(
                machine.as_ref().is_none_or(|(m, _)| m == MACHINE || m.chars().count() >= 10),
                "a STUB of the machine name at {at}: {machine:?}"
            );
            assert!(
                checkout.as_deref().is_none_or(|c| c == "Local"),
                "CUT checkout label at {at}: {checkout:?}"
            );
            moved += usize::from(machine.is_none());
            let names = names(cx);
            assert!(
                names.iter().any(|n| n == &format!("Machines ({MACHINE})") || n == &format!("Runs on {MACHINE}")
                    || (n.starts_with("More footer controls") && n.contains(&format!("Machine: {MACHINE}")))),
                "the machine chip, or the \"…\" holding it, keeps the whole name at {at}"
            );
            assert!(names.iter().any(|n| n == "Checkout: Local"), "at {at}: {names:?}");
        }
    }
    assert!(moved > 0, "precondition: some widths have no room for the whole machine name");
    cx.simulate_resize(size(px(1940.), px(1290.)));
    let (machine, checkout) = drawn(&thread, cx);
    assert!(machine.is_some(), "a wide window shows the name");
    // After the first send the checkout keeps its word (#261).
    assert!(checkout.as_deref().is_none_or(|c| c == "Local"), "CUT checkout label: {checkout:?}");
}
