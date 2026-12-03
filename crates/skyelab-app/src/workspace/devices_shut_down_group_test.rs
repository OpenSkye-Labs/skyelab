//! #260 item 5: shut-down simulators are one-line rows (name, Boot) in a collapsible "Shut down (N)" group: closed
//! while a device runs, open when none does, and with a filter once it holds more than eight.

use super::devices::DeviceSource;
use super::devices_names_test::opened;
use super::devices_tests::open;
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;
use gpui::accesskit::Role;
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
use skyelab_devices::{Device, DeviceKind, DeviceState, Listing, Platform};
use std::sync::Arc;

fn node(cx: &mut VisualTestContext, role: Role, label: &str) -> Option<crate::ui::test_support::ElementSnapshot> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.role() == Some(role) && s.label() == Some(label))
}

fn click(cx: &mut VisualTestContext, role: Role, label: &str) {
    let at = node(cx, role, label).unwrap_or_else(|| panic!("{label} is drawn")).bounds().center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn shut_down_devices_fold_into_one_group_while_one_runs(cx: &mut TestAppContext) {
    let cx = opened(cx);
    let group = node(cx, Role::Button, "Shut down (3)").expect("NO_GROUP: no Shut down (3) disclosure");
    assert_eq!(group.expanded(), Some(false), "CLOSED: the group starts closed while a device runs");
    assert!(node(cx, Role::Button, "Boot iPhone 17 Pro").is_none(), "a closed group draws its rows");

    click(cx, Role::Button, "Shut down (3)");
    assert_eq!(node(cx, Role::Button, "Shut down (3)").and_then(|g| g.expanded()), Some(true));
    let row = node(cx, Role::Group, "iPhone 17 Pro").expect("the shut-down row").bounds();
    let boot = node(cx, Role::Button, "Boot iPhone 17 Pro").expect("its Boot").bounds();
    assert!(row.size.height < px(44.), "ONE_LINE: a shut-down row is {:?} tall", row.size.height);
    assert!(row.contains(&boot.center()), "Boot sits in the row");
    // A disclosure header at the row's start, as wide as its label: stretched, it read as a centered button.
    let header = node(cx, Role::Button, "Shut down (3)").expect("the group").bounds();
    assert!(header.size.width + px(40.) < row.size.width, "STRETCHED: {header:?} in a {row:?} row");
}

/// Twelve shut-down simulators and nothing running.
struct Many;

const MANY: [&str; 12] = [
    "iPhone 16", "iPhone 16 Plus", "iPhone 16 Pro", "iPhone 16 Pro Max", "iPhone 16e", "iPhone 17",
    "iPhone 17 Pro", "iPhone Air", "iPad (A16)", "iPad Air 13-inch (M3)", "iPad mini (A17 Pro)", "iPad Pro 11-inch (M5)",
];

impl DeviceSource for Many {
    fn list(&self) -> Listing {
        let ios = MANY
            .iter()
            .enumerate()
            .map(|(i, name)| Device {
                id: format!("M{i}"),
                name: (*name).into(),
                platform: Platform::Ios,
                os_version: Some("iOS 27.0".into()),
                state: DeviceState::Shutdown,
                kind: DeviceKind::Simulator,
            })
            .collect();
        Listing { ios: Ok(ios), android: Ok(Vec::new()) }
    }
    fn boot(&self, _: &Device) -> anyhow::Result<()> {
        Ok(())
    }
    fn shutdown(&self, _: &Device) -> anyhow::Result<()> {
        Ok(())
    }
    fn install(&self, _: &Device, _: &std::path::Path) -> anyhow::Result<()> {
        Ok(())
    }
    fn open_url(&self, _: &Device, _: &str) -> anyhow::Result<()> {
        Ok(())
    }
    fn input(&self, _: &Device, _: &skyelab_devices::Input) -> anyhow::Result<()> {
        Ok(())
    }
    fn screenshot(&self, _: &Device) -> anyhow::Result<Vec<u8>> {
        anyhow::bail!("no screenshots in this fake")
    }
}

#[gpui::test]
fn a_long_shut_down_group_opens_with_a_filter(cx: &mut TestAppContext) {
    let (ws, _, cx) = open(cx, Arc::new(Many));
    cx.simulate_resize(size(px(1940.), px(1290.)));
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |dock, cx| dock.set_dock_size(DockPlacement::Right, px(291.), window, cx))
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let group = node(cx, Role::Button, "Shut down (12)").expect("the group");
    assert_eq!(group.expanded(), Some(true), "OPEN: nothing runs, so the group starts open");
    let boots = |cx: &mut VisualTestContext| {
        cx.update(|window, _| snapshots(window))
            .into_iter()
            .filter(|s| s.role() == Some(Role::Button) && s.label().is_some_and(|l| l.starts_with("Boot ")))
            .count()
    };
    assert_eq!(boots(cx), 12);
    let filter = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("Filter shut-down devices"))
        .expect("NO_FILTER: twelve shut-down devices and no filter");
    cx.simulate_click(filter.bounds().center(), Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes("m i n i");
    cx.run_until_parked();
    assert_eq!(boots(cx), 1, "FILTER_DEAD: \"mini\" leaves one row");
    assert!(node(cx, Role::Button, "Boot iPad mini (A17 Pro)").is_some());
}

/// A shut-down device an agent held or the user took back keeps its "Take back" / "Let agents use" row.
#[gpui::test]
fn a_shut_down_device_keeps_its_hold_row(cx: &mut TestAppContext) {
    let cx = opened(cx);
    cx.update(|_, cx| super::device_agent::DeviceClaims::take_back("A2", true, cx));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    click(cx, Role::Button, "Shut down (3)");
    assert!(
        node(cx, Role::Button, "Let agents use iPhone 17 Pro").is_some(),
        "NO_HOLD: the shut-down row dropped its Let agents use"
    );
}
