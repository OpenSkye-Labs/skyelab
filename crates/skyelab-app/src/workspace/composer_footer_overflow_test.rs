//! #252 item 5: at about 1100 pt the composer footer dropped the machine chip to a bare icon. A low-priority chip now
//! shows its whole label or moves into the footer's "…" menu, never a bare icon (T3's "More composer controls").

use super::ThreadView;
use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;
use gpui::{Entity, Modifiers, VisualTestContext, px, size};

pub(super) const MACHINE: &str = "Workstation of the Design Team";

/// Draws a fresh frame after the one that measured the room, with a long machine name.
pub(super) fn redraw(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) {
    redraw_named(thread, MACHINE, cx);
}

/// [`redraw`] with the machine named `name`.
pub(super) fn redraw_named(thread: &Entity<ThreadView>, name: &'static str, cx: &mut VisualTestContext) {
    thread.update(cx, |t, cx| {
        t.composer.footer.machine = Some(name.into());
        cx.notify();
    });
    cx.run_until_parked();
    super::shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

pub(super) fn names(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

/// The "…" button's accessible name in view `id`'s footer, when it is drawn.
pub(super) fn more_name(cx: &mut VisualTestContext) -> Option<String> {
    names(cx)
        .into_iter()
        .find(|n| n.starts_with("More footer controls"))
}

/// Sets the sidebar and the tools panel open or closed.
pub(super) fn docks(
    ws: &Entity<super::Workspace>,
    sidebar: bool,
    tools: bool,
    cx: &mut VisualTestContext,
) {
    ws.update_in(cx, |ws, window, cx| {
        if ws.dock.read(cx).is_dock_open(DockPlacement::Right) != tools {
            ws.toggle(DockPlacement::Right, window, cx);
        }
        if ws.dock.read(cx).is_dock_open(DockPlacement::Left) != sidebar {
            ws.toggle(DockPlacement::Left, window, cx);
        }
    });
}

#[gpui::test]
fn the_machine_shows_its_name_or_moves_into_the_overflow(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the thread", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some())
    });
    cx.run_until_parked();
    super::side_chat_account_cut_test::with_meter(&thread, cx);
    let id = thread.entity_id();
    let mut moved = 0;
    for (sidebar, tools) in [(true, false), (false, false), (true, true)] {
        docks(&ws, sidebar, tools, cx);
        for w in (860..=1300).step_by(20) {
            cx.simulate_resize(size(px(w as f32), px(800.)));
            redraw(&thread, cx);
            let at = format!("{w} pt, sidebar {sidebar}, tools panel {tools}");
            let chip = cx.debug_bounds(Box::leak(format!("footer-machine-{id}").into_boxed_str()));
            let text = super::shown_text::shown("footer-machine-text");
            assert!(
                chip.is_none() || !text.is_empty(),
                "BARE_ICON: the machine chip draws without its name at {at}"
            );
            assert!(
                text.iter().all(|(t, _)| !crate::ui::shown_text::is_stub(t)),
                "STUB: the machine chip draws a stub of its name at {at}: {text:?}"
            );
            if chip.is_none() {
                moved += 1;
                let more = more_name(cx);
                assert!(
                    more.as_deref().is_some_and(|n| n.contains(MACHINE)),
                    "the machine is neither in the footer nor named by its \"…\" at {at}: {more:?}"
                );
            }
        }
    }
    assert!(moved > 0, "precondition: some widths have no room for the machine's name");
    // At the reporter's 1100 pt, with the sidebar and the tools panel open, the menu offers the machine.
    docks(&ws, true, true, cx);
    cx.simulate_resize(size(px(1100.), px(800.)));
    redraw(&thread, cx);
    let more = cx
        .debug_bounds(Box::leak(format!("footer-more-{id}").into_boxed_str()))
        .expect("the footer's \"…\" at 1100 pt");
    cx.simulate_click(more.center(), Modifiers::none());
    cx.run_until_parked();
    let names = names(cx);
    assert!(
        names.iter().any(|n| n == &format!("Switch machine ({MACHINE})")),
        "the \"…\" menu offers the machine: {names:?}"
    );
    // A wide window keeps the chip with its name and no "…".
    cx.simulate_keystrokes("escape");
    cx.simulate_resize(size(px(1940.), px(1290.)));
    redraw(&thread, cx);
    assert!(!super::shown_text::shown("footer-machine-text").is_empty(), "a wide window shows the name");
    assert_eq!(more_name(cx), None, "nothing overflows in a wide window");
}
