//! Acceptance (criterion 8): with no accounts Providers shows an empty state whose button opens the add dialog; the
//! inline add form is gone.

use super::{AddStep, rig};
use gpui::TestAppContext;

#[gpui::test]
fn no_accounts_shows_an_empty_state_that_opens_the_dialog(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&[], 1200., 900., cx);
    assert!(
        cx.debug_bounds("account-form").is_none(),
        "the inline form still shows"
    );
    assert!(cx.debug_bounds("providers-empty").is_some());
    let empty = rig::bounds(cx, "providers-empty");
    let add = rig::tree(cx)
        .into_iter()
        .find(|s| s.label() == Some("Add account"))
        .expect("the empty state offers Add account");
    assert!(empty.contains(&add.bounds().center()));
    rig::click(cx, "providers-empty-add");
    assert!(cx.update(crate::ui::has_active_dialog));
    assert_eq!(
        rig.view.read_with(cx, |v, _| v.add_step()),
        Some(AddStep::Provider)
    );
}
