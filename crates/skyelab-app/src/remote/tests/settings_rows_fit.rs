//! #254: at 900 pt, Machines → This machine's sharing status (a short pill named by its whole text, its long part on a
//! line under it: sharing_status_details) stays inside its row; an allowed device on Sharing & access shows its name on one line and "user · code"
//! under it; Revoke is a destructive button.

use super::calls::sharing_workspace;
use super::*;
use crate::ui::test_support::snapshots;

#[gpui::test]
fn machines_status_and_allowed_device_rows_fit_at_900(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    let status = f.remote.read_with(cx, |r, _| r.status.label().to_string());
    assert!(status.contains("UTC"), "a long status: {status}");
    cx.simulate_resize(gpui::size(gpui::px(900.), gpui::px(720.)));
    // The Machines page needs a tailnet to list machines on.
    f.ws.update_in(cx, |ws, window, cx| {
        let tailnet = Arc::new(FakeTailnet::default());
        ws.set_environments(
            tailnet,
            None,
            skyelab_client::Options::default(),
            window,
            cx,
        )
    });

    cx.dispatch_action(crate::workspace::OpenSettingsSection {
        section: crate::settings::Section::Machines,
    });
    cx.run_until_parked();
    let chip = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(status.as_str()))
        .expect("Machines' sharing status is a node named by its whole text");
    let row = cx
        .debug_bounds("machines-sharing-row")
        .expect("the sharing row is drawn");
    let c = chip.bounds();
    assert!(
        c.right() <= row.right() + gpui::px(0.5) && c.left() >= row.left(),
        "the status {c:?} runs out of its row {row:?}"
    );

    cx.dispatch_action(crate::workspace::OpenSettingsSection {
        section: crate::settings::Section::Sharing,
    });
    cx.run_until_parked();
    let name = cx
        .debug_bounds("approved-name-nPhone")
        .expect("the device's name is drawn");
    let meta = cx
        .debug_bounds("approved-meta-nPhone")
        .expect("the device's user and code are drawn");
    assert!(
        meta.top() >= name.bottom() - gpui::px(0.5),
        "user · code {meta:?} shares a line with the name {name:?}"
    );
    assert_eq!(
        crate::remote::panel::REVOKE,
        crate::ui::Variant::DangerOutline,
        "Revoke reads as a destructive button (an outline since #286)"
    );
}
