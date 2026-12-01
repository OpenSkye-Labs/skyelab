use super::palette_test::{open, setup};
use super::threads_test::test_backend;
use crate::palette::OPEN_PALETTE_KEY;
use gpui::{Modifiers, Role, TestAppContext, VisualTestContext};

fn click_into_theme_page(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(OPEN_PALETTE_KEY);
    cx.run_until_parked();
    cx.simulate_input("change theme");
    cx.run_until_parked();
    let row = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| {
            s.role() == Some(Role::MenuItem)
                && s.visible()
                && s.selected() == Some(true)
                && s.label().is_some_and(|l| l.to_lowercase().contains("change theme"))
        })
        .expect("PRECONDITION the Change theme row is drawn");
    cx.simulate_click(row.bounds().center(), Modifiers::none());
    cx.run_until_parked();
    let shown = cx
        .update(|_, cx| crate::palette::shown(cx))
        .expect("PRECONDITION the palette is open");
    assert!(shown.page.is_some(), "PRECONDITION the click opened the page: {shown:?}");
}

#[gpui::test]
fn escape_after_a_click_goes_back(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| crate::ui::install_theme(cx).expect("themes load"));
    let (_ws, cx) = open(test_backend(), cx);
    click_into_theme_page(cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        cx.update(crate::ui::has_active_dialog),
        "ESCAPE_CLOSED_THE_PALETTE: on a page opened by a click it must go back to the root"
    );
    let shown = cx.update(|_, cx| crate::palette::shown(cx)).expect("the palette is open");
    assert_eq!(shown.page, None, "back at the root");
}

#[gpui::test]
fn arrows_after_a_click_move_the_highlight(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| crate::ui::install_theme(cx).expect("themes load"));
    let (_ws, cx) = open(test_backend(), cx);
    click_into_theme_page(cx);
    let at = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| crate::palette::shown(cx)).expect("the palette is open").selected
    };
    let before = at(cx);
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    assert_ne!(at(cx), before, "ARROWS_DEAD_AFTER_CLICK");
}

/// #201.3: the palette's card has no heading, so it carries its own accessible name, not the layer's "Dialog".
#[gpui::test]
fn the_palette_dialog_is_named(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| crate::ui::install_theme(cx).expect("themes load"));
    let (_ws, cx) = open(test_backend(), cx);
    cx.simulate_keystrokes(crate::palette::OPEN_PALETTE_KEY);
    cx.run_until_parked();
    let names: Vec<String> = cx.update(|window, _| {
        crate::ui::test_support::snapshots(window)
            .iter()
            .filter(|s| s.role() == Some(Role::Dialog))
            .map(|s| s.label().unwrap_or_default().to_owned())
            .collect()
    });
    assert_eq!(names, ["Command palette"], "BARE_NAME: the palette's dialog is named {names:?}");
}
