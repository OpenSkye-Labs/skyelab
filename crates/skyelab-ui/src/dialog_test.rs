//! Own UI kit, stage 1 (.agent/plans/2026-11-27-own-ui-kit.md), criterion 2: a dialog is one `Role::Dialog` node named
//! by its title, and its ✕ is named after it, never plain "Close" (the window's own button). Also the test window the
//! other dialog tests share.

use gpui::{Entity, TestAppContext, VisualTestContext, accesskit};

pub(super) use super::test_support::{Behind, dialogs, open, settle, tree, window};

pub(super) fn behind_focused(behind: &Entity<Behind>, vcx: &mut VisualTestContext) -> bool {
    vcx.update(|window, cx| behind.read(cx).focus.is_focused(window))
}

#[gpui::test]
fn a_dialog_is_named_by_its_title_and_so_is_its_close_button(cx: &mut TestAppContext) {
    let (_, vcx) = window(cx);
    open(vcx, "Rename thread");

    assert_eq!(
        dialogs(vcx),
        ["Rename thread"],
        "one dialog node, named by its title"
    );
    let buttons: Vec<String> = tree(vcx)
        .iter()
        .filter(|s| s.role() == Some(accesskit::Role::Button))
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    assert!(
        buttons.iter().any(|b| b == "Close Rename thread"),
        "the ✕ is named after the dialog: {buttons:?}"
    );
    assert!(
        !buttons.iter().any(|b| b == "Close"),
        "no button in a dialog is named plain \"Close\": {buttons:?}"
    );
}
