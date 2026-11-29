//! #53: Settings opens with an empty search and the full section list, never a leftover search beside another page.

use super::*;
use gpui::TestAppContext;

#[gpui::test]
fn settings_reopens_without_the_last_search(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    cx.dispatch_action(OpenSettings);
    cx.run_until_parked();
    let settings = ws.read_with(cx, |ws, _| ws.settings.clone()).expect("settings view");
    let search = settings.read_with(cx, |s, _| s.search_input.clone());
    search.update_in(cx, |s, window, cx| s.set_value("permission", window, cx));
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, cx| ws.close_settings(window, cx));
    cx.run_until_parked();
    cx.dispatch_action(OpenSettings);
    cx.run_until_parked();
    assert_eq!(
        search.read_with(cx, |s, _| s.value().to_string()),
        "",
        "STALE_SEARCH: Settings reopened with the last search"
    );
}
