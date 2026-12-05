//! #286: the composer's machine menu is a menu to assistive tech (a Menu of MenuItems, not bare buttons under the
//! window), an online device not added shows its short name with no "Online · not added" under that heading (its full
//! MagicDNS name was cut mid-domain), and each row's status dot sits left of its name, as in Settings → Machines.

use super::env_harness::*;
use super::*;
use crate::ui::test_support::snapshots;
use gpui::{TestAppContext, VisualTestContext, accesskit::Role};

const LAPTOP: &str = "laptop.example.ts.net";

#[gpui::test]
fn the_machine_menu_is_a_menu_with_short_device_names_and_dots_on_the_left(
    cx: &mut TestAppContext,
) {
    let tailnet = FakeTailnet {
        peers: vec![node("nLaptop", LAPTOP, ME, true, &[])],
        ..FakeTailnet::default()
    };
    let remote = remote_side(FakeTailnet::default());
    let (ws, _local, cx) = local_workspace(Arc::new(tailnet), None, remote.options(), cx);
    cx.dispatch_action(env_picker::ToggleEnvironments);
    let picker = ws.read_with(cx, |ws, _| ws.env_picker().expect("picker"));
    wait_until(cx, "the online device", |cx| {
        picker.read_with(cx, |p, _| !p.peers.is_empty())
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    let snaps = cx.update(|window, _| snapshots(window));
    let menu = snaps
        .iter()
        .find(|s| s.role() == Some(Role::Menu) && s.label() == Some("Machines"))
        .expect("the machine menu is a Menu named Machines");
    let items: Vec<_> = snaps
        .iter()
        .filter(|s| s.path().starts_with(menu.path()) && s.path().len() > menu.path().len())
        .filter(|s| s.role() == Some(Role::MenuItem))
        .filter_map(|s| s.label())
        .collect();
    assert!(
        items.iter().any(|l| l.contains(LAPTOP)),
        "the device is a MenuItem in the menu, named by its full name: {items:?}"
    );
    assert!(
        items.iter().any(|l| l.starts_with("Manage machines")),
        "Manage machines… is a MenuItem too: {items:?}"
    );

    let shown = crate::ui::shown_text::shown(&format!("env-name-{LAPTOP}"));
    assert_eq!(
        shown.first().map(|(t, _)| t.as_str()),
        Some("laptop"),
        "the short name, never cut mid-domain"
    );
    let at = |what: &str, cx: &mut VisualTestContext| {
        cx.debug_bounds(Box::leak(format!("{what}-{LAPTOP}").into_boxed_str()))
    };
    assert!(
        at("env-status", cx).is_none(),
        "no \"Online · not added\" under the Online, not added heading"
    );
    let (dot, name) = (
        at("env-dot", cx).expect("the row's status dot"),
        at("env-name", cx).expect("the row's name"),
    );
    assert!(
        dot.right() <= name.left(),
        "the dot {dot:?} sits left of the name {name:?}"
    );
}
