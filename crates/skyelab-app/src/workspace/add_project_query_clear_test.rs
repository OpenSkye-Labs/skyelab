//! #80: typing on the account question and deleting it again must not put the highlight back on the first account,
//! or Enter binds the folder to it.

use super::add_project_rig::{keys, rig, shown, type_in};
use gpui::TestAppContext;

#[gpui::test]
fn clearing_the_query_highlights_no_account_again(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, |_, _| {});
    rig.open_add(cx);
    type_in("~/code/api", cx);
    keys("enter", cx);
    assert_eq!(shown(cx).page.as_deref(), Some("Which account does api run on?"));
    type_in("w", cx);
    assert!(shown(cx).selected.is_some(), "a query highlights its best match");
    keys("backspace", cx);
    let s = shown(cx);
    assert_eq!(s.page.as_deref(), Some("Which account does api run on?"), "still on the page");
    assert_eq!(s.query, "");
    assert_eq!(s.selected, None, "QUERY_CLEAR_REHIGHLIGHTED_FIRST: {s:?}");
    keys("enter", cx);
    assert_eq!(rig.bound_to(&rig.home.join("code/api")), None, "Enter binds nothing");
}
