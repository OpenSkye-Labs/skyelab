//! Acceptance (#31): a bound folder that isn't a project yet is offered under Add project's Recent, and adding it
//! skips the "Which account" page (it already resolves).

use super::add_project_rig::{choose, dialog_open, rig, shown};
use gpui::TestAppContext;

#[gpui::test]
fn a_bound_folder_is_offered_under_recent_and_added_on_its_account(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, |_, _| {});
    let bound = rig.home.join("bound");
    rig.open_add(cx);
    let s = shown(cx);
    assert!(
        s.rows
            .iter()
            .any(|r| r.0 == "Recent" && r.1 == "bound" && r.2.ends_with("~/bound")),
        "{s:?}"
    );
    choose("bound", cx);
    rig.wait_project(&bound, cx);
    assert!(!dialog_open(cx), "no account page: the folder already resolves");
    assert_eq!(rig.bound_to(&bound).as_deref(), Some("work"));
    assert_eq!(rig.saved().bindings.len(), 1, "nothing bound again");
}
