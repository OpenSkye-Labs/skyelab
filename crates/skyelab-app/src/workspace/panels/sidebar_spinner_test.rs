//! Acceptance (#120): a working row's status icon is the turning `ui::Spinner`, in both row kinds, and turning it
//! re-renders no view (the window moves the glyph). A settled row draws no spinner.

use super::super::{Sidebar, SidebarItem, SidebarSection};
use crate::ui::Status;
use gpui::{TestAppContext, VisualTestContext};

fn sidebar<'a>(
    cx: &'a mut TestAppContext,
    status: Option<Status>,
    project: Option<&'static str>,
) -> &'a mut VisualTestContext {
    cx.update(|cx| {
        crate::settings::init(cx);
        cx.set_reduce_motion(false);
    });
    let item = SidebarItem {
        id: "thread-1".into(),
        label: "Fix it".into(),
        selected: false,
        action: Box::new(crate::workspace::NewThread),
        status,
        updated_ms: Some(1_800_000_000_000),
        account: None,
        project: project.map(Into::into),
    };
    let section = SidebarSection {
        title: "Threads".into(),
        items: vec![item],
        empty_title: "".into(),
        empty_hint: "".into(),
        button: None,
        foldable: false,
    };
    let (_, cx) = cx.add_window_view(|window, cx| {
        let mut s = Sidebar::new(vec![section], window, cx);
        s.rows_changed(cx);
        s
    });
    cx.run_until_parked();
    cx
}

/// Draws 30 frames without moving the clock (so the per-second tick stays quiet) and counts the sidebar's renders.
fn renders_over_frames(cx: &mut VisualTestContext) -> u64 {
    crate::debug_renders::take_test_count("Sidebar");
    for _ in 0..30 {
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    }
    crate::debug_renders::take_test_count("Sidebar")
}

#[gpui::test]
fn a_working_thread_row_turns_its_spinner(cx: &mut TestAppContext) {
    let cx = sidebar(cx, Some(Status::Running), Some("alpha"));
    assert!(cx.debug_bounds("spinner").is_some(), "STILL_ICON");
    assert_eq!(renders_over_frames(cx), 0, "SPINNER_REDRAWS_THE_SIDEBAR");
}

#[gpui::test]
fn a_starting_plain_row_turns_its_spinner(cx: &mut TestAppContext) {
    let cx = sidebar(cx, Some(Status::Starting), None);
    assert!(cx.debug_bounds("spinner").is_some(), "STILL_ICON");
    assert_eq!(renders_over_frames(cx), 0, "SPINNER_REDRAWS_THE_SIDEBAR");
}

#[gpui::test]
fn a_failed_row_shows_no_spinner(cx: &mut TestAppContext) {
    let cx = sidebar(cx, Some(Status::Failed), Some("alpha"));
    assert!(cx.debug_bounds("spinner").is_none());
}
