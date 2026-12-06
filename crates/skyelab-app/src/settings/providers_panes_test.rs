//! Acceptance (criterion 2): at a wide window Providers is two panes, the list left of the selected account's
//! detail (T3's `17rem | 1fr`); the first account starts selected and a row click shows its account.

use super::rig;
use gpui::TestAppContext;

fn detail_name(cx: &mut gpui::VisualTestContext) -> Option<String> {
    let tree = rig::tree(cx);
    let detail = rig::bounds(cx, "providers-detail");
    tree.iter()
        .find(|s| {
            s.role() == Some(gpui::accesskit::Role::Heading)
                && detail.contains(&s.bounds().center())
        })
        .and_then(|s| s.label().map(str::to_owned))
}

#[gpui::test]
fn list_sits_left_of_the_detail_and_a_click_selects(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["one", "two", "three"], 1200., 900., cx);
    let list = rig::bounds(cx, "providers-list");
    let detail = rig::bounds(cx, "providers-detail");
    assert!(
        detail.left() >= list.right() - gpui::px(0.5),
        "the detail isn't beside the list: list {list:?}, detail {detail:?}"
    );
    let w = f32::from(list.size.width);
    assert!((260.0..=290.0).contains(&w), "list width {w}");
    assert_eq!(
        detail_name(cx).as_deref(),
        Some("Acct one"),
        "first account selected"
    );
    rig::click(cx, "providers-row-three");
    assert_eq!(detail_name(cx).as_deref(), Some("Acct three"));
    assert_eq!(
        rig.view
            .read_with(cx, |v, _| v.selected_account_id())
            .as_deref(),
        Some("three")
    );
}
