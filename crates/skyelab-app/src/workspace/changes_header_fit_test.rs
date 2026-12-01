//! #83: at the tools panel's narrow width (~288 px) the Changes header still reads "Changes", and Refresh is still
//! a named button.

use super::changes_names_fit_test::{narrow_changes, shown_fitting};
use crate::ui::test_support::snapshots;
use gpui::TestAppContext;

#[gpui::test]
fn a_narrow_changes_header_keeps_its_title(cx: &mut TestAppContext) {
    let (_dir, _view, cx) = narrow_changes(&["src/main.rs"], cx);
    let title = shown_fitting(cx, "changes-title");
    assert_eq!(title, "Changes", "TITLE_CUT: the header shows {title:?}");
    let refresh = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.visible())
        .any(|s| s.label() == Some("Refresh changes"));
    assert!(refresh, "REFRESH_GONE: no button named Refresh");
}
