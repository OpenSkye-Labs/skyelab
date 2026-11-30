//! The UI Gallery opens in a window of its own whose root view is our `WindowRoot` showing the gallery (the palette entry that opens it is
//! `workspace::palette_gallery_test`).

use gpui::TestAppContext;

#[gpui::test]
fn the_gallery_opens_in_its_own_window(cx: &mut TestAppContext) {
    super::test_support::setup(cx);
    let before = cx.update(|cx| cx.windows().len());
    let handle = cx
        .update(super::gallery::open)
        .expect("the gallery window opens");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.windows().len()), before + 1);
    let gallery = handle
        .update(
            cx,
            |root: &mut super::window_root::WindowRoot, window, _| {
                // The window's root is ours, with nothing around it, and it shows the gallery.
                window
                    .root::<super::window_root::WindowRoot>()
                    .flatten()
                    .is_some()
                    && root
                        .content()
                        .clone()
                        .downcast::<super::gallery::UiGallery>()
                        .is_ok()
            },
        )
        .expect("window alive");
    assert!(gallery, "the window's root view is the gallery");
}

/// The loading button's spinner turns only under the pointer: an open, idle gallery asks for no animation frames.
#[gpui::test]
fn the_loading_spinner_turns_only_while_hovered(cx: &mut TestAppContext) {
    super::test_support::setup(cx);
    let handle = cx
        .update(super::gallery::open)
        .expect("the gallery window opens");
    cx.run_until_parked();
    let frames = |cx: &mut TestAppContext| {
        handle
            .update(cx, |_, window, _| window.refresh())
            .expect("window alive");
        cx.run_until_parked();
        handle
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .expect("window alive")
    };
    assert_eq!(frames(cx), 0, "an idle gallery animates nothing");

    let mut vcx = gpui::VisualTestContext::from_window(handle.into(), cx);
    assert!(
        vcx.debug_bounds("spinner").is_none(),
        "idle, the glyph stands still"
    );
    let at = vcx
        .debug_bounds("g-loading")
        .expect("the loading button is drawn")
        .center();
    vcx.simulate_mouse_move(at, None, gpui::Modifiers::none());
    vcx.run_until_parked();
    // The spinner turns in the scene, so it asks for no view frames; it is drawn only while hovered.
    assert!(
        vcx.debug_bounds("spinner").is_some(),
        "the hovered spinner turns"
    );
}
