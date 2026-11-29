//! #33: at the default window size with the tools panel open (the thread page at its 360 px minimum), the header
//! keeps the project name and truncates the title first, the composer's buttons and footer stay inside the composer,
//! and the Changes tab is titled "Changes".

use super::script_form_fit::{by_id, inside};
use super::thread_worktree::OpenChanges;
use super::*;
use crate::workspace::layout::ToggleRightPanel;
use gpui::{px, size};

#[gpui::test]
fn a_narrow_thread_page_keeps_its_header_and_composer(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    let id = thread.read_with(cx, |t, _| t.thread.as_ref().expect("row").id);
    ws.update_in(cx, |ws, window, cx| {
        ws.rename_thread(
            id,
            "Explain the parser's error recovery and how it resyncs after a bad token".into(),
            window,
            cx,
        )
    });
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    if !ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(crate::ui::dock::DockPlacement::Right)) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }

    let center = ws.read_with(cx, |ws, cx| {
        px(1200.)
            - crate::ui::RAIL_W
            - ws.dock_width(crate::ui::dock::DockPlacement::Left, cx)
            - ws.dock_width(crate::ui::dock::DockPlacement::Right, cx)
    });
    assert!(
        center >= super::dock_fit::MIN_CENTER,
        "CENTER_SQUEEZED: opening a tool left the thread {center:?}, under its minimum"
    );
    let project = by_id(cx, "thread-header-project").expect("project name");
    let natural = cx.update(|window, _| {
        let mut style = window.text_style();
        style.font_weight = gpui::FontWeight::MEDIUM; // the breadcrumb's weight
        let run = style.to_run(4);
        window
            .text_system()
            .shape_line("demo".into(), crate::ui::BODY.to_pixels(window.rem_size()), &[run], None)
            .width
    });
    assert!(
        project.size.width + px(1.) >= natural,
        "PROJECT_CUT: the header cut the project name to {project:?} (needs {natural:?})"
    );
    let title = cx.debug_bounds("thread-header-title").expect("title");
    assert!(title.size.width >= px(40.), "TITLE_GONE: {title:?}");

    let composer = by_id(cx, "composer-card").expect("composer");
    let send = by_id(cx, "composer-send").expect("send");
    assert!(inside(composer, send), "SEND_SPILLS: {send:?} outside {composer:?}");
    let footer = by_id(cx, "composer-footer").expect("footer");
    assert!(
        footer.right() <= composer.right() + px(0.5),
        "FOOTER_CUT: {footer:?} past {composer:?}"
    );

    let changes = ws
        .read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()))
        .expect("changes tab");
    assert_eq!(changes.read_with(cx, |c, _| c.title()).as_ref(), "Changes", "LONG_TAB");
}
