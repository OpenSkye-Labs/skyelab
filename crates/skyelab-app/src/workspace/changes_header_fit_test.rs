//! #83: at the tools panel's narrow width (~288 px) the Changes header keeps its folder name whole enough to read,
//! and Refresh is still a named button. Its "Changes" title went in #251: the tab above already says it.

use super::changes_names_fit_test::narrow_changes;
use crate::ui::test_support::snapshots;
use gpui::TestAppContext;

#[gpui::test]
fn a_narrow_changes_header_keeps_refresh(cx: &mut TestAppContext) {
    let (_dir, _view, cx) = narrow_changes(&["src/main.rs"], cx);
    let refresh = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.visible())
        .any(|s| s.label() == Some("Refresh changes"));
    assert!(refresh, "REFRESH_GONE: no button named Refresh");
}
