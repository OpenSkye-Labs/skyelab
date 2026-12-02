//! Acceptance (#235): pressing the status bar's Sharing item opens Settings → Sharing & access with the keys on its
//! "Share this machine on my tailnet" switch, not on the Settings dialog.

use super::calls::sharing_workspace;
use super::*;
use crate::ui::test_support::{focused_node, snapshots};

pub(super) fn click_sharing(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let item = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.path().last() == Some(&gpui::ElementId::Name("status-remote".into())))
        .expect("the status bar draws Sharing");
    cx.simulate_click(item.bounds().center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

pub(super) fn focused_switch(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| focused_node(window))
        .is_some_and(|n| {
            n.path().last() == Some(&gpui::ElementId::Name("share-on-tailnet".into()))
                && n.label() == Some("Share this machine on my tailnet")
        })
}

#[gpui::test]
fn sharing_from_the_status_bar_focuses_its_switch(cx: &mut TestAppContext) {
    let (_f, cx) = sharing_workspace(true, fake_bin(), cx);
    cx.update(|window, _| window.activate_window());
    click_sharing(cx);
    let now = cx
        .update(|window, _| focused_node(window).map(|n| (n.role(), n.label().map(str::to_owned))));
    assert!(focused_switch(cx), "NOT_ON_SWITCH: the focus is on {now:?}");
}
