//! #260 item 4: a tab that may close shows a close × (on the shown tab, and on hover), named "Close <tab>", a button
//! that closes that tab; a tab that may not close has none.

use super::DockPlacement;
use super::dock_tab_fade_test::{select, strip};
use crate::test_support::snapshots;
use gpui::{Modifiers, Role, TestAppContext, px};

#[gpui::test]
fn a_closable_tab_closes_from_its_x(cx: &mut TestAppContext) {
    let (area, ids, vcx) = strip(cx, &["Doc one", "Doc two", "Alpha three"], px(600.));
    select(&area, ids[1], vcx);
    let closes: Vec<_> = vcx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| {
            s.role() == Some(Role::Button) && s.label().is_some_and(|l| l.starts_with("Close "))
        })
        .map(|s| (s.label().unwrap_or_default().to_owned(), s.bounds()))
        .collect();
    let names: Vec<&str> = closes.iter().map(|(n, _)| n.as_str()).collect();
    assert!(
        names.contains(&"Close Doc one") && names.contains(&"Close Doc two"),
        "NO_CLOSE: {names:?}"
    );
    assert!(
        !names.contains(&"Close Alpha three"),
        "an unclosable tab has a close: {names:?}"
    );

    let (_, at) = closes
        .iter()
        .find(|(n, _)| n == "Close Doc two")
        .expect("the shown tab's close");
    vcx.simulate_click(at.center(), Modifiers::none());
    vcx.run_until_parked();
    let left = area.read_with(vcx, |a, _| {
        a.tabs(DockPlacement::Right).map_or(0, |g| g.panels.len())
    });
    assert_eq!(left, 2, "CLOSE_DEAD: the × didn't close its tab");
}

/// The live check saw "Cha…s" in a roomy strip: the × must not take the title's room.
#[gpui::test]
fn a_closable_tab_keeps_its_whole_title(cx: &mut TestAppContext) {
    let _ = strip(cx, &["Doc one", "Doc two"], px(600.));
    for name in ["Doc one", "Doc two"] {
        let drawn = crate::shown_text::shown(&format!("tab-title:{name}"));
        assert_eq!(
            drawn.first().map(|(t, _)| t.as_str()),
            Some(name),
            "TITLE_CUT: {drawn:?}"
        );
    }
}
