//! #247: with several simulators listed, the Devices panel docked at its default width (~291 pt) in the reporter's
//! 1940 × 1290 window cut every name to "iPhone…" / "iPad…" while the version and state chips kept their width, and
//! its buttons read as a flat "Boot, Boot, Shutdown, Screenshot…" with no device in any name.

use super::devices::DeviceSource;
use super::devices_tests::open;
use crate::ui::dock::DockPlacement;
use crate::ui::shown_text;
use crate::ui::test_support::{name_problems, snapshots};
use gpui::accesskit::Role;
use gpui::{TestAppContext, px, size};
use skyelab_devices::{Device, DeviceKind, DeviceState, Listing, Platform};
use std::sync::Arc;

/// Real simulator names, booted and shut down, sharing their "iPhone 17" / "iPad" prefixes.
const DEVICES: &[(&str, &str, DeviceState)] = &[
    ("A1", "iPhone 17 Pro Max", DeviceState::Booted),
    ("A2", "iPhone 17 Pro", DeviceState::Shutdown),
    ("A3", "iPhone 17e", DeviceState::Shutdown),
    ("A4", "iPad Pro 13-inch (M5)", DeviceState::Booted),
    ("A5", "iPad Air 11-inch (M3)", DeviceState::Shutdown),
    ("A6", "iPad mini (A17 Pro)", DeviceState::Booting),
];

pub(super) struct Sims;

impl DeviceSource for Sims {
    fn list(&self) -> Listing {
        let ios = DEVICES
            .iter()
            .map(|(id, name, state)| Device {
                id: (*id).into(),
                name: (*name).into(),
                platform: Platform::Ios,
                os_version: Some("iOS 27.0".into()),
                state: *state,
                kind: DeviceKind::Simulator,
            })
            .collect();
        Listing {
            ios: Ok(ios),
            android: Ok(Vec::new()),
        }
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

pub(super) fn opened(cx: &mut TestAppContext) -> &mut gpui::VisualTestContext {
    let (ws, _, cx) = open(cx, Arc::new(Sims));
    cx.simulate_resize(size(px(1940.), px(1290.)));
    // The tools panel's width in the report (and the other fit tests): ~291 pt.
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |dock, cx| {
            dock.set_dock_size(DockPlacement::Right, px(291.), window, cx)
        })
    });
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx
}

/// [`opened`], with the shut-down group opened too (#260 folds it while a device runs).
pub(super) fn opened_all(cx: &mut TestAppContext) -> &mut gpui::VisualTestContext {
    let cx = opened(cx);
    let at = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.role() == Some(Role::Button) && s.label().is_some_and(|l| l.starts_with("Shut down (")))
        .expect("the shut-down group")
        .bounds()
        .center();
    cx.simulate_click(at, gpui::Modifiers::none());
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx
}

#[gpui::test]
fn names_stay_whole_at_the_default_panel_width(cx: &mut TestAppContext) {
    let cx = opened_all(cx);
    let panel = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.role() == Some(Role::Group) && s.label() == Some("Devices"))
        .expect("the Devices panel is drawn")
        .bounds();
    assert!(
        panel.size.width < px(300.),
        "precondition: docked at its default width, got {:?}",
        panel.size.width
    );
    let cut: Vec<String> = DEVICES
        .iter()
        .filter_map(|(id, name, _)| {
            let drawn = shown_text::shown(&format!("device-name:{id}"));
            (drawn.first().map(|(t, _)| t.as_str()) != Some(*name))
                .then(|| format!("{name:?} drew {drawn:?}"))
        })
        .collect();
    assert!(cut.is_empty(), "names cut at the default width: {cut:#?}");
}

#[gpui::test]
fn rows_and_actions_name_their_device(cx: &mut TestAppContext) {
    let cx = opened_all(cx);
    let snaps = cx.update(|window, _| snapshots(window));
    let named = |role: Role, label: &str| {
        snaps
            .iter()
            .any(|s| s.role() == Some(role) && s.label() == Some(label))
    };
    for (_, name, _) in DEVICES {
        assert!(named(Role::Group, name), "the row is a group named {name:?}");
    }
    for label in [
        "Boot iPhone 17 Pro",
        "Boot iPad Air 11-inch (M3)",
        "Shut down iPhone 17 Pro Max",
        "Shut down iPad mini (A17 Pro)",
        "Screenshot iPad Pro 13-inch (M5)",
        "Open URL on iPhone 17 Pro Max",
        "Install app on iPad Pro 13-inch (M5)",
    ] {
        assert!(named(Role::Button, label), "a button named {label:?}");
    }
    let bare: Vec<_> = snaps
        .iter()
        .filter_map(|s| s.label())
        .filter(|l| matches!(*l, "Boot" | "Shutdown" | "Shut down" | "Screenshot"))
        .collect();
    assert!(bare.is_empty(), "actions without their device: {bare:?}");
    let problems = name_problems(&snaps);
    assert!(problems.is_empty(), "{problems:#?}");
}
