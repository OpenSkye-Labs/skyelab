//! One thread in two windows: each window's lane comes from its own width, so A's inline card never sits over A's chat
//! because B is narrower, and the two windows never redraw each other forever.

use super::multi_window_test::{in_window, seed};
use super::threads_test::{fixture, open_workspace, setup};
use super::*;
use crate::ui::dock::DockPlacement;
use gpui::{TestAppContext, px, size};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[gpui::test]
fn each_window_lays_out_its_own_lane(cx: &mut TestAppContext) {
    // A redraw loop never returns from the effect flush: say so instead of hanging until nextest kills it.
    let armed = Arc::new(AtomicBool::new(true));
    {
        let armed = armed.clone();
        std::thread::spawn(move || {
            let end = Instant::now() + Duration::from_secs(60);
            while Instant::now() < end {
                if !armed.load(Ordering::SeqCst) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            eprintln!("LANE_REDRAW_LOOP: two windows of one thread kept redrawing each other");
            std::process::exit(101);
        });
    }
    setup(cx);
    let f = fixture(true);
    let id = seed(&f.store, &f.project_dir);
    let (_orch_tx, orch_rx) = flume::unbounded();
    cx.update(|cx| set_hub(None, Some(orch_rx), cx));
    let (a, cx) = open_workspace(&f, cx);
    let a_window = a.read_with(cx, |ws, _| ws.window_handle);
    in_window(a_window, &a, cx, |ws, window, cx| ws.claim_hub(window, cx));
    let left = a.read_with(cx, |ws, cx| ws.dock_width(DockPlacement::Left, cx));
    cx.simulate_resize(size(crate::ui::RAIL_W + left + px(1100.), px(900.)));
    cx.dispatch_action(OpenThread { id });
    cx.run_until_parked();
    in_window(a_window, &a, cx, |ws, _, cx| ws.set_details_open(true, cx));
    cx.run_until_parked();

    // The same thread in a second, narrower window without the card.
    cx.dispatch_action(NewWindow);
    cx.run_until_parked();
    let b_window = cx.update(|_, cx| window_handles(cx))[1];
    let b = cx.update(|_, cx| windows::workspaces(cx)[1].clone());
    cx.simulate_window_resize(b_window, size(px(900.), px(900.)));
    in_window(b_window, &b, cx, |ws, window, cx| {
        ws.open_thread(&OpenThread { id }, window, cx)
    });
    cx.run_until_parked();
    let view = cx
        .update(|_, cx| a.read(cx).open_view(id, cx))
        .expect("open in A");
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();

    let card = cx.debug_bounds("thread-details-card").expect("A's card");
    let composer = cx.debug_bounds("composer-card").expect("A's composer");
    armed.store(false, Ordering::SeqCst);
    assert!(
        composer.right() <= card.left(),
        "LANE_FROM_OTHER_WINDOW: A's chat {composer:?} runs under A's inline card {card:?}"
    );
}
