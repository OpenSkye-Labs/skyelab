//! Acceptance (#97): every new control of the Files tab is a named control with a role, and pressing it works.

use super::tree_view_test::{open, paths, project};
use crate::test_wait::wait_until;
use crate::ui::test_support::snapshots;
use gpui::accesskit::Role;
use gpui::{TestAppContext, VisualTestContext};

fn role_of(cx: &mut VisualTestContext, name: &str) -> Option<Role> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(name) || s.placeholder() == Some(name))
        .and_then(|s| s.role())
}

#[gpui::test]
fn the_header_controls_are_named_and_pressable(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_tmp, root) = project();
    let (o, cx) = open(root, cx);
    assert_eq!(role_of(cx, "Refresh files"), Some(Role::Button), "REFRESH");
    assert_eq!(
        role_of(cx, "Expand all folders"),
        Some(Role::Button),
        "EXPAND"
    );
    assert_eq!(role_of(cx, "Filter files"), Some(Role::TextInput), "FILTER");

    // ui::Button answers an accessibility press as a click (button_test.rs); the click must run Expand all.
    super::tree_filter_test::click(cx, "Expand all folders");
    wait_until(cx, "EXPAND_PRESS: Expand all runs", |cx| {
        paths(&o, cx).contains(&"src/lib/mod.rs".to_string())
    });
}
