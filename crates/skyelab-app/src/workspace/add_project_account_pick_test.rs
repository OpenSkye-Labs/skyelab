//! Acceptance (#80): Add project's "Which account does … run on?" opens with no account highlighted, so Enter binds
//! nothing; only a deliberate pick binds (as #30 made Settings → Folder bindings).

use super::add_project_rig::{choose, keys, rig, shown, type_in};
use gpui::TestAppContext;

#[gpui::test]
fn the_account_question_highlights_no_account(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, |_, _| {});
    rig.open_add(cx);
    type_in("~/code/api", cx);
    keys("enter", cx);
    let s = shown(cx);
    assert_eq!(s.page.as_deref(), Some("Which account does api run on?"));
    assert_eq!(s.selected, None, "no account is the default: {s:?}");

    keys("enter", cx);
    let api = rig.home.join("code/api");
    assert!(rig.projects(cx).is_empty(), "Enter with nothing highlighted adds nothing");
    assert_eq!(rig.bound_to(&api), None, "and binds nothing");

    choose("HOME", cx);
    rig.wait_project(&api, cx);
    assert_eq!(rig.bound_to(&api).as_deref(), Some("home"), "a pick binds");
}
