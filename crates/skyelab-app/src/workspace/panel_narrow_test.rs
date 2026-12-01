//! Acceptance (#173): narrowing the window never closes the tools panel. Where it can't sit beside the thread it
//! floats over it, and widening puts it back beside it at the width the user gave it, which is also the one saved.
//! Driven through the app's own bounds observer and save (`restore_layout`), with resizes only.

use super::Workspace;
use super::layout::ToggleRightPanel;
use super::threads_test::{fixture, open_workspace, setup};
use crate::ui::dock::DockPlacement;
use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// (open, floating, width) of the right panel.
fn right(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> (bool, bool, gpui::Pixels) {
    ws.read_with(cx, |ws, cx| {
        let dock = ws.dock.read(cx);
        (
            dock.is_dock_open(DockPlacement::Right),
            dock.is_overlay(),
            dock.dock_size(DockPlacement::Right).unwrap_or_default(),
        )
    })
}

fn resize(cx: &mut VisualTestContext, w: f32, h: f32) {
    cx.simulate_resize(size(px(w), px(h)));
    cx.run_until_parked();
}

/// The right panel width the window saved, once the debounced save has run.
fn saved_width(path: &Path, cx: &mut VisualTestContext) -> i32 {
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    let saved = skyelab_core::AppSettings::load(path).expect("settings load");
    saved.saved_windows().first().expect("one window").right_panel_width
}

fn settings_path(f: &super::threads_test::Fixture) -> PathBuf {
    f.project_dir.parent().expect("root").join("settings.toml")
}

#[gpui::test]
fn narrowing_then_widening_keeps_the_panel_and_its_width(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let path = settings_path(&f);
    let (ws, cx) = open_workspace(&f, cx);
    resize(cx, 1940., 1290.);
    ws.update_in(cx, |ws, window, cx| ws.restore_layout(Some(path.clone()), None, window, cx));
    if !right(&ws, cx).0 {
        cx.dispatch_action(ToggleRightPanel);
    }
    cx.run_until_parked();
    let (open, floating, start) = right(&ws, cx);
    assert!(open && !floating, "the panel starts beside the thread");
    assert!(start > px(400.), "a wide panel to begin with: {start:?}");

    // Room beside the thread, less than the panel's width: it gives way, and the save keeps the user's width.
    resize(cx, 1300., 1000.);
    let (open, floating, w) = right(&ws, cx);
    assert!(open && !floating && w < start, "narrower beside the thread at 1300: {w:?}");
    assert_eq!(saved_width(&path, cx), f32::from(start) as i32, "the saved width is the user's");

    // The reporter's steps: 1100, then 900. No room beside the thread: it floats, still open.
    for (w, h) in [(1100., 800.), (900., 800.)] {
        resize(cx, w, h);
        let (open, floating, _) = right(&ws, cx);
        assert!(open, "the panel stays open at {w}");
        assert!(floating, "and floats over the thread at {w}");
    }

    resize(cx, 1940., 1290.);
    assert_eq!(right(&ws, cx), (true, false, start), "back beside the thread at its width");
    assert_eq!(saved_width(&path, cx), f32::from(start) as i32);
}

#[gpui::test]
fn relaunch_narrow_then_widen_gets_the_saved_width(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let path = settings_path(&f);
    let (ws, cx) = open_workspace(&f, cx);
    // Room beside the thread, but less than the saved width: restored narrower.
    resize(cx, 1300., 800.);
    let saved = skyelab_core::WindowLayout {
        right_panel_open: true,
        right_panel_width: 560,
        ..Default::default()
    };
    ws.update_in(cx, |ws, window, cx| {
        ws.restore_layout(Some(path.clone()), Some(&saved), window, cx)
    });
    cx.run_until_parked();
    let (open, _, w) = right(&ws, cx);
    assert!(open && w < px(560.), "restored open and narrower at 1300: {w:?}");
    resize(cx, 1940., 1290.);
    assert_eq!(right(&ws, cx), (true, false, px(560.)), "the saved width once there is room");
}

#[gpui::test]
fn opening_on_a_narrow_window_floats_the_panel(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    resize(cx, 760., 640.);
    // The sidebar already hidden: nothing left to make room.
    ws.update_in(cx, |ws, window, cx| {
        if ws.dock.read(cx).is_dock_open(DockPlacement::Left) {
            ws.toggle(DockPlacement::Left, window, cx);
        }
    });
    cx.dispatch_action(ToggleRightPanel);
    cx.run_until_parked();
    let (open, floating, _) = right(&ws, cx);
    assert!(open && floating, "it floats instead of squeezing the thread");
}
