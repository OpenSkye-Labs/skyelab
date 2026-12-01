//! Acceptance (#157, #156): the status bar's Remote button is named by what it shows, Allowed devices' Revoke names
//! its device, and on Sharing & access the long status chip stays clear of the on/off switch.

use super::calls::sharing_workspace;
use super::*;
use crate::ui::test_support::{ElementSnapshot, snapshots};

fn all(cx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    cx.update(|window, _| snapshots(window))
}

fn by_id(snaps: &[ElementSnapshot], id: &str) -> Option<ElementSnapshot> {
    snaps
        .iter()
        .find(|s| s.path().last() == Some(&gpui::ElementId::Name(id.into())))
        .cloned()
}

#[gpui::test]
fn the_remote_button_says_what_it_shows(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    for _ in 0..2 {
        cx.run_until_parked();
        let shown = f.remote.read_with(cx, |r, _| r.status.label().to_string());
        let button = by_id(&all(cx), "status-remote").expect("the Remote button is drawn");
        assert_eq!(
            button.label(),
            Some(format!("Remote: {shown}").as_str()),
            "the Remote button's name doesn't match what it shows"
        );
        f.remote.update(cx, |r, cx| r.toggle(cx)); // and again with sharing off
    }
}

#[gpui::test]
fn sharing_page_names_each_revoke_and_keeps_the_chip_off_the_switch(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    let status = f.remote.read_with(cx, |r, _| r.status.label().to_string());
    assert!(status.starts_with("Sharing on "), "{status}");
    cx.simulate_resize(gpui::size(gpui::px(1100.), gpui::px(760.)));
    cx.dispatch_action(crate::workspace::OpenSettingsSection {
        section: crate::settings::Section::Sharing,
    });
    cx.run_until_parked();
    let snaps = all(cx);
    assert!(
        snaps
            .iter()
            .any(|s| s.label() == Some("Revoke: phone.example.ts.net")),
        "Allowed devices' Revoke doesn't name its device"
    );
    let switch = by_id(&snaps, "share-on-tailnet").expect("the sharing switch is drawn");
    let chip = snaps
        .iter()
        .find(|s| s.label() == Some(status.as_str()))
        .expect("the status chip is a node named by the full status");
    let (c, s) = (chip.bounds(), switch.bounds());
    let overlap = c.left() < s.right()
        && s.left() < c.right()
        && c.top() < s.bottom()
        && s.top() < c.bottom();
    assert!(!overlap, "the chip {c:?} runs under the switch {s:?}");
    assert!(
        c.right() <= s.left(),
        "the chip {c:?} ends past the switch's left edge {s:?}"
    );
}
