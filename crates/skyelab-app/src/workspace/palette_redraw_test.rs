//! The workspace stays cached under a drawn dialog (`cached_workspace.rs`).

use super::palette_test::setup;
use super::threads_test::test_backend;
use super::*;
use crate::palette::OPEN_PALETTE_KEY;
use gpui::{TestAppContext, VisualTestContext};

/// A workspace window built as `windows.rs` builds one.
fn window(cx: &mut TestAppContext) -> &mut VisualTestContext {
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
        super::cached_workspace::workspace_root(view, window, cx)
    });
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    cx
}

#[gpui::test]
fn typing_in_the_palette_does_not_render_the_workspace(cx: &mut TestAppContext) {
    let cx = window(cx);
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

#[gpui::test]
fn a_fading_dialog_keeps_the_workspace_cached(cx: &mut TestAppContext) {
    let cx = window(cx);
    cx.update(|window, cx| crate::ui::open_dialog(window, cx, |d, _, _| d.title("Fades")));
    cx.run_until_parked();
    cx.update(crate::ui::close_dialog);
    cx.run_until_parked();
    assert!(
        cx.update(|window, cx| crate::ui::dialog_drawn(window, cx)),
        "the dialog is still fading out"
    );
    crate::debug_renders::take_test_count("Workspace");
    // Test frames don't run the fade animation; a notify of Root stands in for each of its frames.
    let root = cx.update(|window, _| window.root::<crate::ui::window_root::WindowRoot>());
    let root = root.flatten().expect("the window's root");
    for _ in 0..5 {
        root.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }
    assert_eq!(
        crate::debug_renders::take_test_count("Workspace"),
        0,
        "FADE_OUT_RENDERS_WORKSPACE"
    );
}
