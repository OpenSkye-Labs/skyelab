//! Acceptance (#200, an escape of #173): narrowing the window to the sheet width while Settings (or a dialog) is open
//! keeps it open, and the tools panel doesn't float over the workspace until it closes. Then it floats and takes the
//! keys, as any narrowing does with nothing modal open.

use super::worktree_thread_test::{fixture, open_thread_with};
use super::*;
use crate::ui::dock::DockPlacement;
use gpui::{Entity, VisualTestContext, px, size};

type Ws = Entity<Workspace>;

/// Settings open, tools panel open, tools panel floating.
fn state(ws: &Ws, cx: &mut VisualTestContext) -> (bool, bool, bool) {
    ws.read_with(cx, |ws, cx| {
        let d = ws.dock.read(cx);
        (ws.settings_open, d.is_dock_open(DockPlacement::Right), d.is_overlay())
    })
}

/// The reporter's steps 1 and 2 at 1100 pt: tools panel open inline, sidebar open.
fn panel_inline_at_1100<'a>(
    f: &worktree_thread_test::Fixture,
    cx: &'a mut gpui::TestAppContext,
) -> (Ws, &'a mut VisualTestContext) {
    let (ws, _, cx) = open_thread_with(f, true, cx);
    cx.update(|window, _| window.activate_window()); // Settings closes on focus-out only in the active window
    cx.simulate_resize(size(px(1940.), px(1290.)));
    // The app's own bounds observer, which fits (and floats) the panel on a resize.
    let settings = f._tmp.path().join("settings.toml");
    ws.update_in(cx, |ws, window, cx| ws.restore_layout(Some(settings), None, window, cx));
    ws.update_in(cx, |ws, window, cx| {
        for at in [DockPlacement::Left, DockPlacement::Right] {
            if !ws.dock.read(cx).is_dock_open(at) {
                ws.toggle(at, window, cx);
            }
        }
    });
    cx.simulate_resize(size(px(1100.), px(800.)));
    cx.run_until_parked();
    (ws, cx)
}

#[gpui::test]
fn narrowing_to_the_sheet_width_keeps_settings_open(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, cx) = panel_inline_at_1100(&f, cx);
    cx.dispatch_action(OpenSettings);
    cx.run_until_parked();
    assert_eq!(state(&ws, cx), (true, true, false), "precondition: Settings over the inline panel");
    cx.simulate_resize(size(px(900.), px(800.)));
    cx.run_until_parked();
    let (settings, _, sheet) = state(&ws, cx);
    assert!(settings, "SETTINGS_CLOSED: narrowing to the sheet width closed Settings");
    assert!(!sheet, "SHEET_UNDER_MODAL: the panel floated while Settings was open");
    // Settings closes: the inline panel now floats, as any narrowing does, and takes the keys.
    ws.update_in(cx, |ws, window, cx| ws.close_settings(window, cx));
    cx.run_until_parked();
    assert_eq!(state(&ws, cx), (false, true, true), "NO_SHEET_AFTER: the panel stayed inline at 900");
    let in_panel = ws.update_in(cx, |ws, window, cx| {
        ws.dock_focus(DockPlacement::Right, window, cx).is_some_and(|(_, inside)| inside)
    });
    assert!(in_panel, "the sheet didn't take the keys once Settings closed");
}

#[gpui::test]
fn narrowing_to_the_sheet_width_keeps_a_dialogs_keys(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, cx) = panel_inline_at_1100(&f, cx);
    let input = cx.update(|window, cx| {
        let input = cx.new(|cx| crate::ui::TextInput::new(window, cx));
        let field = input.clone();
        crate::ui::open_dialog(window, cx, move |d, _, _| d.child(field.clone()));
        input.read(cx).focus_handle(cx).focus(window, cx);
        input
    });
    cx.run_until_parked();
    cx.simulate_resize(size(px(900.), px(800.)));
    cx.run_until_parked();
    assert!(!state(&ws, cx).2, "SHEET_UNDER_MODAL: the panel floated under the dialog");
    let kept = cx.update(|window, cx| input.read(cx).focus_handle(cx).is_focused(window));
    assert!(kept, "DIALOG_LOST_KEYS: the resize took the keys out of the dialog");
    cx.update(crate::ui::close_dialog);
    cx.run_until_parked();
    assert!(state(&ws, cx).2, "NO_SHEET_AFTER: the panel stayed inline at 900 after the dialog closed");
}
