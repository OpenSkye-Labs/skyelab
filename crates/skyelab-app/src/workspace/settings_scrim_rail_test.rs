//! Acceptance (#159): with Settings open, the dimmed backdrop also covers the status bar under the left rail, and a
//! click there closes Settings like the rest of the backdrop.

use super::threads_test::{fixture, open_workspace, setup};
use super::*;
use crate::settings::Section;
use gpui::{Modifiers, TestAppContext, point, px};

#[gpui::test]
fn the_backdrop_covers_the_status_bar_under_the_rail(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    cx.dispatch_action(OpenSettingsSection {
        section: Section::Diffs,
    });
    cx.run_until_parked();
    let bar = cx.debug_bounds("status-bar").expect("status bar drawn");
    let strip = cx
        .debug_bounds("settings-backdrop")
        .expect("UNDIMMED: no backdrop over the status bar under the rail");
    assert_eq!(strip.origin.x, px(0.));
    assert!(strip.size.width >= crate::ui::RAIL_W, "{strip:?}");
    assert!(strip.top() < bar.top(), "the backdrop starts above the status bar");
    assert_eq!(strip.bottom(), bar.bottom());

    let corner = point(crate::ui::RAIL_W / 2., bar.bottom() - px(4.));
    cx.simulate_click(corner, Modifiers::none());
    cx.run_until_parked();
    assert!(!ws.read_with(cx, |ws, _| ws.settings_open), "a click there closes Settings");
    assert!(cx.debug_bounds("settings-backdrop").is_none());
}
