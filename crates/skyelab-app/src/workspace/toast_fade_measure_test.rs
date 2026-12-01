//! Acceptance (#159): the "Thread completed" toast, posted the way a finished turn posts it, fades out over its
//! frames instead of going from opaque to gone, and the oldest of six fades out too. Measured on the painted quads,
//! 10 ms a frame.

use super::threads_test::{fixture, open_workspace, setup};
use crate::ui::toast::{self, AUTOHIDE, Toast};
use gpui::{Bounds, ScaledPixels, TestAppContext, VisualTestContext};
use std::time::Duration;

fn quads(cx: &mut VisualTestContext) -> Vec<(Bounds<ScaledPixels>, f32)> {
    cx.update(|window, _| {
        window
            .painted_quads()
            .iter()
            .filter_map(|q| q.background.as_solid().map(|c| (q.bounds, c.a)))
            .collect()
    })
}

fn frame(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}

/// The toast's ink each frame from its hide to its last drawn frame.
fn fade(cx: &mut TestAppContext) -> Vec<f32> {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    cx.update(|window, _| window.activate_window());
    frame(cx, 10);
    let before: Vec<Bounds<ScaledPixels>> = quads(cx).into_iter().map(|(b, _)| b).collect();
    ws.update_in(cx, |ws, window, cx| {
        let note = Toast::success("Fix the flaky test").title("Thread completed");
        ws.notify_attention(1, note, window, cx)
    });
    for _ in 0..30 {
        frame(cx, 10);
    }
    let card: Vec<Bounds<ScaledPixels>> = quads(cx)
        .into_iter()
        .filter(|(b, a)| *a > 0.5 && !before.contains(b))
        .map(|(b, _)| b)
        .collect();
    assert!(!card.is_empty(), "precondition: the toast is drawn");
    let ink = |cx: &mut VisualTestContext| {
        quads(cx)
            .into_iter()
            .filter(|(b, _)| card.contains(b))
            .map(|(_, a)| a)
            .fold(0., f32::max)
    };
    let shown = ink(cx);
    cx.executor().advance_clock(AUTOHIDE - Duration::from_millis(300));
    cx.run_until_parked();
    while cx.update(|window, cx| !toast::shown(window, cx).is_empty()) {
        cx.executor().advance_clock(Duration::from_millis(10));
        cx.run_until_parked();
    }
    let mut inks = Vec::new();
    frame(cx, 0);
    inks.push(ink(cx) / shown);
    for _ in 0..40 {
        frame(cx, 10);
        let i = ink(cx) / shown;
        if i == 0. {
            return inks;
        }
        inks.push(i);
    }
    panic!("STILL_DRAWN: the toast never went {inks:?}");
}

fn assert_fades(inks: &[f32]) {
    let between = inks.iter().filter(|i| **i > 0.05 && **i < 0.95).count();
    assert!(between >= 2, "JUMP: too few in-between frames {inks:?}");
    let last = *inks.last().expect("drawn while leaving");
    assert!(last < 0.3, "JUMP: gone from {last} in one frame {inks:?}");
}

#[gpui::test]
fn the_thread_completed_toast_fades_out(cx: &mut TestAppContext) {
    let inks = fade(cx);
    eprintln!("toast ink per 10 ms frame: {inks:?}");
    assert_fades(&inks);
}

#[gpui::test]
fn a_sixth_toast_fades_the_oldest_out(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (_ws, cx) = open_workspace(&f, cx);
    cx.update(|window, _| window.activate_window());
    for n in 1..=6 {
        cx.update(|window, cx| toast::push(window, Toast::info(format!("note {n}")), cx));
        frame(cx, 10);
    }
    assert_eq!(cx.update(|window, cx| toast::shown(window, cx)).len(), 5);
    let oldest = cx.debug_bounds("toast-1");
    assert!(oldest.is_some(), "VANISHED: the oldest went without fading out");
    for _ in 0..30 {
        frame(cx, 10);
    }
    assert!(cx.debug_bounds("toast-1").is_none(), "gone after its fade");
}
