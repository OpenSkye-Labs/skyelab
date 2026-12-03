//! #254: at 900 × 720 the Settings nav runs past its bottom edge ("Connected apps" cut in half, Privacy and About
//! below it) and a page's foot (Accounts' Add account card) sits below the fold. Both say so with a fade at the edge that
//! hides content, and a scrolled nav fades its top instead.

use super::threads_test::{fixture, open_workspace, setup};
use super::*;
use crate::settings::Section;
use gpui::{TestAppContext, point, px, size};

#[gpui::test]
fn a_clipped_settings_nav_and_body_show_a_scroll_cue(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    cx.simulate_resize(size(px(900.), px(720.)));
    cx.dispatch_action(OpenSettingsSection {
        section: Section::Accounts,
    });
    cx.run_until_parked();
    let nav = cx.debug_bounds("settings-nav").expect("the nav is drawn");
    let about = cx
        .debug_bounds("settings-nav-about")
        .expect("About is laid out");
    assert!(
        about.bottom() > nav.bottom(),
        "the test needs About below the nav's edge: {about:?} in {nav:?}"
    );
    let fade = cx
        .debug_bounds("settings-nav-fade-bottom")
        .expect("nothing says the nav goes on below its edge");
    // A fade over the gap between groups says nothing: it must dim a row the edge cuts or nears.
    let dims_a_row = Section::ALL.iter().any(|s| {
        cx.debug_bounds(format!("settings-nav-{}", s.key()).leak())
            .is_some_and(|row| row.bottom() > fade.top() && row.top() < nav.bottom())
    });
    assert!(dims_a_row, "the fade {fade:?} covers no visible row");
    // Wherever the edge falls, past the group gap (16) and the nav's bottom padding (12) a row starts: a 24 px fade
    // covered only that gap at the reporter's 900 × 720 on macOS's fonts.
    assert!(
        fade.size.height > gpui::px(16. + 12.),
        "the fade {fade:?} can sit wholly in the gap between groups"
    );
    assert!(
        cx.debug_bounds("settings-nav-fade-top").is_none(),
        "a nav at its top fades nothing above"
    );
    // Every page scrolls in the same body: one that runs past the fold (Appearance's cards; Accounts' Add account card
    // with a few accounts) says so at its foot.
    assert!(
        cx.debug_bounds("settings-body-fade-bottom").is_none(),
        "this fixture's Accounts page fits: no fade over nothing"
    );
    cx.dispatch_action(OpenSettingsSection {
        section: Section::Appearance,
    });
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("settings-body-fade-bottom").is_some(),
        "nothing says the Appearance page goes on below the fold"
    );

    let settings = ws.read_with(cx, |ws, _| ws.settings.clone().expect("settings"));
    settings.read_with(cx, |s, _| {
        let scroll = s.nav_scroll.clone();
        scroll.set_offset(point(px(0.), -scroll.max_offset().y));
    });
    settings.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("settings-nav-fade-top").is_some(),
        "a scrolled nav fades its top"
    );
    assert!(
        cx.debug_bounds("settings-nav-fade-bottom").is_none(),
        "a nav at its end fades nothing below"
    );
}
