//! Typing in the command palette renders the palette, not the workspace under it: the window's workspace shell keeps
//! the workspace cached while a dialog is drawn (`cached_workspace.rs`, #144).

use super::palette_test::setup;
use super::threads_test::test_backend;
use super::*;
use crate::palette::OPEN_PALETTE_KEY;
use gpui::{TestAppContext, VisualTestContext};

#[gpui::test]
fn typing_in_the_palette_does_not_render_the_workspace(cx: &mut TestAppContext) {
    setup(cx);
    let home = tempfile::tempdir().expect("tempdir").keep();
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|cx| {
            Workspace::new(
                home,
                None,
                AccountsConfig::default(),
                None,
                test_backend(),
                window,
                cx,
            )
        });
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        // As real windows are built (windows.rs): the root over the workspace shell.
        let shell = cx.new(|_| super::cached_workspace::CachedWorkspace(view.into(), false));
        crate::ui::window_root(shell.into(), window, cx)
    });
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    cx.simulate_keystrokes(OPEN_PALETTE_KEY);
    cx.run_until_parked();
    assert!(cx.update(crate::ui::has_active_dialog), "the palette opened");
    crate::debug_renders::take_test_count("Workspace");
    crate::debug_renders::take_test_count("Palette");
    for key in ["s", "e", "t", "t"] {
        cx.simulate_input(key);
        cx.run_until_parked();
    }
    assert!(
        crate::debug_renders::take_test_count("Palette") >= 4,
        "each key redrew the palette"
    );
    assert_eq!(
        crate::debug_renders::take_test_count("Workspace"),
        0,
        "PALETTE_KEY_RENDERS_WORKSPACE"
    );
}
