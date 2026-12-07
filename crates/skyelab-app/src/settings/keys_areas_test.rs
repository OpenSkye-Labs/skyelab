//! #254: Keybindings lists its commands under the area they act in (Composer, Timeline, Sidebar, Panels, Terminal…),
//! from one table that names every listed action; bound commands first inside each area; search keeps rows under their
//! own heading and draws no heading for an area with no match.

use super::keys::{Area, area};
use super::*;
use gpui::TestAppContext;

fn setup(cx: &mut TestAppContext) {
    cx.update(|cx| {
        init(cx);
        crate::ui::bind_keys(cx);
        crate::keymap::init(None, cx);
    });
}

#[gpui::test]
fn every_listed_action_has_an_area(cx: &mut TestAppContext) {
    setup(cx);
    let missing: Vec<String> = cx.update(|cx| {
        cx.all_action_names()
            .iter()
            .filter(|n| crate::palette::listed(n))
            .filter(|n| area(n).is_none())
            .map(|n| n.to_string())
            .collect()
    });
    assert!(missing.is_empty(), "no area for {missing:?}");
    assert_eq!(area("skyelab::SendPrompt"), Some(Area::Composer));
    assert_eq!(area("skyelab::FindInThread"), Some(Area::Timeline));
    // #329: a message's action, listed beside Fork (no default key: it needs the message it acts on).
    assert_eq!(area("skyelab::EditFromHere"), Some(Area::Timeline));
    assert_eq!(area("skyelab::ToggleSidebar"), Some(Area::Sidebar));
    assert_eq!(area("skyelab::ToggleRightPanel"), Some(Area::Panels));
    assert_eq!(area("skyelab::NewTerminal"), Some(Area::Terminal));
}

#[gpui::test]
fn rows_go_by_area_then_bound_first_then_a_to_z(cx: &mut TestAppContext) {
    setup(cx);
    let rows = cx.update(|cx| keys::rows(cx));
    let order = |a: Area| Area::ALL.iter().position(|x| *x == a).expect("listed area");
    assert!(
        rows.windows(2).all(|w| {
            let (a, b) = (&w[0], &w[1]);
            (order(a.area), a.binds.is_empty(), a.name())
                <= (order(b.area), b.binds.is_empty(), b.name())
        }),
        "rows are not area, then bound first, then A–Z"
    );
}

/// The heading of `area` is drawn above `action`'s row, and the next drawn heading (if any) below it.
fn under(cx: &mut gpui::VisualTestContext, action: &str, area: Area) {
    let row = cx
        .debug_bounds(Box::leak(format!("key-name:{action}").into_boxed_str()))
        .unwrap_or_else(|| panic!("{action} is drawn"));
    let mut head = |a: Area| {
        cx.debug_bounds(Box::leak(
            format!("keys-area-{}", a.title()).into_boxed_str(),
        ))
    };
    let own = head(area).unwrap_or_else(|| panic!("the {} heading is drawn", area.title()));
    assert!(
        own.bottom() <= row.top(),
        "{action} is above its {} heading",
        area.title()
    );
    let next = Area::ALL
        .iter()
        .skip_while(|a| **a != area)
        .skip(1)
        .find_map(|a| head(*a));
    if let Some(next) = next {
        assert!(
            row.bottom() <= next.top(),
            "{action} is under the next area's heading"
        );
    }
}

#[gpui::test]
fn the_page_draws_headings_and_search_keeps_rows_in_their_area(cx: &mut TestAppContext) {
    setup(cx);
    let (view, cx) = cx.add_window_view(|window, cx| {
        Settings::new(None, AccountsConfig::default(), None, window, cx)
    });
    cx.simulate_resize(gpui::size(gpui::px(1940.), gpui::px(1290.)));
    view.update(cx, |v, cx| {
        v.section = Section::Keys;
        v.refresh_keys(cx);
    });
    cx.run_until_parked();
    under(cx, "skyelab::SendPrompt", Area::Composer);

    let search = view.read_with(cx, |v, _| v.keys_search.clone());
    search.update_in(cx, |s, window, cx| s.focus(window, cx));
    cx.simulate_input("terminal");
    cx.run_until_parked();
    let areas: Vec<Area> = view.read_with(cx, |v, _| v.keys.iter().map(|r| r.area).collect());
    assert!(
        areas.contains(&Area::Terminal) && areas.iter().any(|a| *a != Area::Terminal),
        "the search spans areas: {areas:?}"
    );
    under(cx, "skyelab::NewTerminal", Area::Terminal);
    for a in Area::ALL {
        let drawn = cx
            .debug_bounds(Box::leak(
                format!("keys-area-{}", a.title()).into_boxed_str(),
            ))
            .is_some();
        assert_eq!(
            drawn,
            areas.contains(a),
            "the {} heading is drawn: {drawn}",
            a.title()
        );
    }
}
