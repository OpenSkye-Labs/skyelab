//! #251 item 6 (left by #257, styled by #260): each Devices row's buttons, listed through the real device tools over
//! the fake adb (one booted emulator) and a fake xcrun (the shared simctl fixture: one booted, one shut down). A
//! booted device reads Screenshot, Open URL…, Install app…, Shut down, in that order; Shut down is the one button with
//! the danger look, and quietly (a tint, never the solid fill); a shut-down simulator offers Boot alone, plain; every
//! button in the panel is named, and a device's buttons name their device.

use super::devices::HubSource;
use super::devices_tests::open;
use crate::ui::ActiveTheme as _;
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;
use gpui::accesskit::Role;
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, px, size};
use skyelab_devices::DeviceHub;
use std::path::Path;
use std::sync::Arc;

/// The fakes, each in a folder of its own (the fake adb logs next to itself).
fn hub(dir: &Path) -> DeviceHub {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-devices/tests/fixtures");
    let adb = dir.join("adb/adb");
    std::fs::create_dir_all(adb.parent().expect("adb dir")).expect("mkdir");
    std::fs::copy(fixtures.join("fake-adb.sh"), &adb).expect("copy the fake adb");
    let xcrun = dir.join("xcrun/xcrun");
    std::fs::create_dir_all(xcrun.parent().expect("xcrun dir")).expect("mkdir");
    let list = fixtures.join("simctl_list.json");
    std::fs::write(
        &xcrun,
        format!(
            "#!/bin/sh\n[ \"$*\" = \"simctl list devices --json\" ] && exec cat '{}'\necho \"fake-xcrun: $*\" >&2\nexit 1\n",
            list.display()
        ),
    )
    .expect("write the fake xcrun");
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(&xcrun, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    DeviceHub {
        xcrun: Some(xcrun),
        adb: Some(adb),
        emulator: None,
    }
}

fn click_label(cx: &mut VisualTestContext, starts: &str) {
    let at = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.role() == Some(Role::Button) && s.label().is_some_and(|l| l.starts_with(starts)))
        .unwrap_or_else(|| panic!("a button {starts:?}"))
        .bounds()
        .center();
    cx.simulate_click(at, gpui::Modifiers::none());
    cx.run_until_parked();
}

/// Whether a quad inside `b` is filled or edged with the danger color (any strength), and whether it is the solid fill.
fn danger_look(cx: &mut VisualTestContext, b: Bounds<Pixels>) -> (bool, bool) {
    cx.update(|window, cx| {
        let (danger, scale) = (cx.theme().danger, window.scale_factor());
        let hue = |c: gpui::Hsla| c.a > 0. && (c.h, c.s, c.l) == (danger.h, danger.s, danger.l);
        let mut look = (false, false);
        for q in window.painted_quads() {
            let at = q.bounds;
            let center = gpui::point(
                px((at.origin.x.0 + at.size.width.0 / 2.) / scale),
                px((at.origin.y.0 + at.size.height.0 / 2.) / scale),
            );
            if !b.contains(&center) {
                continue;
            }
            let fill = q.background.as_solid();
            look.0 |= fill.is_some_and(hue) || hue(q.border_color);
            look.1 |= fill == Some(danger);
        }
        look
    })
}

#[gpui::test]
fn each_rows_buttons_order_danger_and_names(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("tempdir");
    let (ws, _, cx) = open(cx, Arc::new(HubSource(hub(dir.path()))));
    cx.simulate_resize(size(px(1940.), px(1290.)));
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |dock, cx| dock.set_dock_size(DockPlacement::Right, px(291.), window, cx))
    });
    cx.run_until_parked();
    // Shut-down simulators fold away while one runs (#260): open the group to reach their Boot.
    click_label(cx, "Shut down (");

    let snaps = cx.update(|window, _| snapshots(window));
    let panel = snaps
        .iter()
        .find(|s| s.role() == Some(Role::Group) && s.label() == Some("Devices"))
        .expect("the Devices panel")
        .bounds();
    let buttons: Vec<(Bounds<Pixels>, String)> = snaps
        .iter()
        .filter(|s| s.role() == Some(Role::Button) && panel.contains(&s.bounds().center()))
        .map(|s| (s.bounds(), s.label().unwrap_or_default().trim().to_owned()))
        .collect();
    let unnamed = buttons.iter().filter(|(_, n)| n.is_empty()).count();
    assert_eq!(unnamed, 0, "UNNAMED: {unnamed} Devices button(s) without a name: {buttons:?}");
    for device in ["Test Phone A", "Test Phone B", "Fake_Pixel"] {
        let row = snaps
            .iter()
            .find(|s| s.role() == Some(Role::Group) && s.label() == Some(device))
            .unwrap_or_else(|| panic!("{device}'s row"))
            .bounds();
        let vague: Vec<&str> = buttons
            .iter()
            .filter(|(b, n)| row.contains(&b.center()) && !n.ends_with(device))
            .map(|(_, n)| n.as_str())
            .collect();
        assert!(vague.is_empty(), "NO_DEVICE: buttons in {device}'s row that don't name it: {vague:?}");
    }

    let row = |cx: &mut VisualTestContext, device: &str| -> Vec<(String, bool, bool)> {
        let mut mine: Vec<_> = buttons.iter().filter(|(_, n)| n.ends_with(device)).cloned().collect();
        // Reading order: line by line, left to right (a row wraps at the panel's width).
        mine.sort_by_key(|(b, _)| (f32::from(b.top()).round() as i64, f32::from(b.left()) as i64));
        mine.into_iter()
            .map(|(b, n)| {
                let (danger, solid) = danger_look(cx, b);
                (n, danger, solid)
            })
            .collect()
    };
    // The booted simulator (xcrun) and the booted emulator (adb).
    for device in ["Test Phone B", "Fake_Pixel"] {
        let got = row(cx, device);
        let names: Vec<&str> = got.iter().map(|(n, ..)| n.as_str()).collect();
        assert_eq!(
            names,
            [
                format!("Screenshot {device}"),
                format!("Open URL on {device}"),
                format!("Install app on {device}"),
                format!("Shut down {device}"),
            ],
            "ORDER: {device}'s buttons"
        );
        let danger: Vec<&str> = got.iter().filter(|(_, d, _)| *d).map(|(n, ..)| n.as_str()).collect();
        assert_eq!(danger, [format!("Shut down {device}")], "DANGER: which of {device}'s buttons look destructive");
        assert!(got.iter().all(|(_, _, solid)| !solid), "LOUD: a solid red button in {device}'s row: {got:?}");
    }
    let off = row(cx, "Test Phone A");
    assert_eq!(off, [("Boot Test Phone A".to_owned(), false, false)], "a shut-down simulator offers a plain Boot");
}
