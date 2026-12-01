//! Acceptance (#185, an escape of #173): at the reporter's 900 pt window with the sidebar open, the tools sheet
//! reopened from the header's button leaves the sidebar as the user set it, and the keys land on a control a screen
//! reader can name (the shown tab), not on the panel's bare container.

use super::side_chat::SideAsk;
use super::thread::ThreadViewEvent;
use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::accesskit::Role;
use gpui::{Entity, Modifiers, VisualTestContext, px, size};

type Ws = Entity<super::Workspace>;

/// Sidebar open, tools panel open, tools panel floating.
fn state(ws: &Ws, cx: &mut VisualTestContext) -> (bool, bool, bool) {
    ws.read_with(cx, |ws, cx| {
        let d = ws.dock.read(cx);
        (d.is_dock_open(DockPlacement::Left), d.is_dock_open(DockPlacement::Right), d.is_overlay())
    })
}

/// Esc, then past the sheet's fade-out, which still covers the header while it plays.
fn close(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("escape");
    for _ in 0..120 {
        cx.executor().advance_clock(std::time::Duration::from_millis(16));
        if cx.update(|window, cx| window.simulate_next_frame(cx)) == 0 {
            break;
        }
        cx.run_until_parked();
    }
    cx.run_until_parked();
}

/// The reporter's step 2: the header's Toggle tools panel button.
fn click_header_toggle(cx: &mut VisualTestContext) {
    let button = cx.debug_bounds("toggle-right").expect("the header's Toggle tools panel");
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
}

/// The focused node with a role and a name inside the sheet.
fn named_focus(ws: &Ws, cx: &mut VisualTestContext) -> Option<ElementSnapshot> {
    let w = ws.read_with(cx, |ws, cx| ws.dock.read(cx).dock_size(DockPlacement::Right)).expect("the sheet's width");
    let mut sheet = cx.debug_bounds("dock-overlay").expect("the sheet");
    sheet.origin.x = sheet.right() - w;
    sheet.size.width = w;
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| sheet.contains(&s.bounds().center()) && s.role().is_some() && s.label().is_some())
        .find(|s| s.focused() == Some(true))
}

/// The default layout (sidebar open) at 900 pt, the sheet closed with Esc; `side` adds a side chat first, so the dock
/// has several tabs as the reporter's did.
fn closed_sheet_at_900<'a>(
    f: &super::worktree_thread_test::Fixture,
    side: bool,
    cx: &'a mut gpui::TestAppContext,
) -> (Ws, &'a mut VisualTestContext) {
    let (ws, thread, cx) = open_thread(f, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    // The app's own bounds observer, which fits (and floats) the panel on a resize.
    let settings = f._tmp.path().join("settings.toml");
    ws.update_in(cx, |ws, window, cx| ws.restore_layout(Some(settings), None, window, cx));
    if side {
        send(cx);
        wait_until(cx, "the parent's turn ends", |cx| {
            thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
        });
        thread.update(cx, |_, cx| cx.emit(ThreadViewEvent::Side(SideAsk::New(None))));
        wait_until(cx, "the side chat tab", |cx| ws.read_with(cx, |ws, _| ws.side_chats.len() == 1));
    }
    ws.update_in(cx, |ws, window, cx| {
        if !ws.dock.read(cx).is_dock_open(DockPlacement::Left) {
            ws.toggle(DockPlacement::Left, window, cx);
        }
    });
    cx.run_until_parked();
    // Narrowing floats an open panel as a sheet (#173); the reporter closed it with Esc.
    cx.simulate_resize(size(px(900.), px(800.)));
    cx.run_until_parked();
    if state(&ws, cx).1 {
        close(cx);
    }
    assert_eq!(state(&ws, cx), (true, false, false), "precondition: sidebar open, sheet closed");
    (ws, cx)
}

#[gpui::test]
fn the_header_button_opens_the_sheet_without_closing_the_sidebar(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, cx) = closed_sheet_at_900(&f, true, cx);
    click_header_toggle(cx);
    let (left, right, sheet) = state(&ws, cx);
    assert!(right && sheet, "precondition: the panel opened as a sheet at 900");
    assert!(left, "SIDEBAR_CLOSED: opening the sheet closed the sidebar");
    let focused = named_focus(&ws, cx);
    assert!(
        focused.as_ref().is_some_and(|s| s.role() == Some(Role::Tab) && s.selected() == Some(true)),
        "FOCUS_NOT_ON_TAB: the sheet's shown tab doesn't have the keys; focused: {:?}",
        focused.map(|s| (s.role(), s.label().map(str::to_owned)))
    );
    close(cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    cx.run_until_parked();
    assert!(state(&ws, cx).0, "SIDEBAR_CLOSED: still closed after the sheet closed and the window widened");
}

#[gpui::test]
fn a_lone_panel_sheet_puts_the_keys_on_a_named_control(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, cx) = closed_sheet_at_900(&f, false, cx);
    click_header_toggle(cx);
    assert_eq!(state(&ws, cx), (true, true, true), "SIDEBAR_CLOSED or no sheet");
    assert!(named_focus(&ws, cx).is_some(), "FOCUS_NOWHERE: no named control in the sheet has the keys");
}
