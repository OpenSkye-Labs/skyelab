//! Acceptance (criterion 3): a list row is the provider tile with the account's color dot once, the name and one
//! status line; it carries no Log in, Edit or Remove of its own and reads as one selectable control.

use super::rig;
use crate::workspace::login_status::Status;
use gpui::TestAppContext;
use gpui::accesskit::Role;

#[gpui::test]
fn a_row_is_one_named_control_with_a_status_line(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["one", "two"], 1200., 900., cx);
    rig::set_login(
        &rig,
        "one",
        Status::SignedIn(Some("me@example.com".into())),
        cx,
    );
    rig::set_login(&rig, "two", Status::SignedOut, cx);
    let tree = rig::tree(cx);
    for (id, selected) in [("one", true), ("two", false)] {
        let row_box = rig::bounds(cx, rig::sel(format!("providers-row-{id}")));
        let row = tree
            .iter()
            .find(|s| s.label() == Some(&format!("Acct {id}")) && s.selected().is_some())
            .unwrap_or_else(|| panic!("row {id} isn't a selectable control named by its account"));
        assert_eq!(row.selected(), Some(selected), "row {id} selected state");
        let inside: Vec<_> = tree
            .iter()
            .filter(|s| s.role() == Some(Role::Button) && row_box.contains(&s.bounds().center()))
            .filter_map(|s| s.label())
            .collect();
        assert!(
            !inside.iter().any(|l| l.starts_with("Log in")
                || l.starts_with("Edit")
                || l.starts_with("Remove")),
            "row {id} carries its own actions: {inside:?}"
        );
        assert!(
            cx.debug_bounds(rig::sel(format!("providers-row-dot-{id}")))
                .is_some(),
            "row {id} draws the account's color dot"
        );
    }
    let status = |id: &str, cx: &mut gpui::VisualTestContext| {
        let b = rig::bounds(cx, rig::sel(format!("login-status-{id}")));
        let row = rig::bounds(cx, rig::sel(format!("providers-row-{id}")));
        assert!(row.contains(&b.center()), "{id}'s status is on its row");
    };
    status("one", cx);
    status("two", cx);
    // The status reads with the row (its description), so two rows checking at once don't share a name.
    let tree = rig::tree(cx);
    let said = |id: &str| {
        tree.iter()
            .find(|s| s.label() == Some(&format!("Acct {id}")) && s.selected().is_some())
            .and_then(|s| s.description().map(str::to_owned))
    };
    assert_eq!(said("one").as_deref(), Some("Signed in as me@example.com"));
    assert_eq!(said("two").as_deref(), Some("Not signed in"));
    // The warning dot marks a row that needs attention, never a healthy one.
    assert!(cx.debug_bounds("providers-row-alert-two").is_some());
    assert!(cx.debug_bounds("providers-row-alert-one").is_none());
}
