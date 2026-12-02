//! Acceptance (bottom bars redesign): one bar at the bottom. The hidden terminal leaves no strip of its own, the
//! status bar's Terminal item opens and closes it, and the folder is a button named by its path that opens it in the
//! editor.

use super::manage_harness::{Rig, rig};
use super::*;
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::{Modifiers, TestAppContext, VisualTestContext};

fn by_id(id: &str, cx: &mut VisualTestContext) -> Option<ElementSnapshot> {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.path().last() == Some(&gpui::ElementId::Name(id.into())))
}

fn terminal_open(r: &Rig, cx: &mut VisualTestContext) -> bool {
    r.ws.read_with(cx, |ws, cx| {
        ws.dock.read(cx).is_dock_open(DockPlacement::Bottom)
    })
}

fn hover_shows(at: gpui::Point<gpui::Pixels>, tip: &str, cx: &mut VisualTestContext) -> bool {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    cx.debug_bounds(Box::leak(format!("tooltip: {tip}").into_boxed_str()))
        .is_some()
}

#[gpui::test]
fn the_hidden_terminal_leaves_no_strip(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    assert!(!terminal_open(&r, cx), "precondition: the drawer starts hidden");
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("drawer-collapsed").is_none(),
        "the hidden drawer still draws its own strip above the status bar"
    );
    let extent = r.ws.read_with(cx, |ws, cx| {
        ws.dock.read(cx).dock_size(DockPlacement::Bottom)
    });
    let bar = cx.debug_bounds("status-bar").expect("the status bar");
    let dock = cx.debug_bounds("dock-area").map(|d| d.bottom());
    if let Some(bottom) = dock {
        assert!(
            bottom <= bar.top() + gpui::px(0.5),
            "the dock area {bottom:?} runs under the status bar {bar:?}"
        );
    }
    let strip = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.visible() && !s.hidden() && s.bounds().size.height > gpui::px(0.))
        .find(|s| s.label() == Some("Show terminal"));
    assert!(
        strip.is_none(),
        "a 'Show terminal' strip is still drawn: {:?} (bottom dock size {extent:?})",
        strip.map(|s| s.bounds())
    );
}

#[gpui::test]
fn the_status_bars_terminal_item_toggles_the_drawer(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let item = by_id("status-terminal", cx).expect("the status bar draws a Terminal item");
    assert_eq!(item.label(), Some("Terminal"));
    assert_eq!(item.role(), Some(gpui::accesskit::Role::Button));
    assert_eq!(item.checked(), Some(false), "it reads off while the drawer is hidden");
    assert!(
        hover_shows(item.bounds().center(), "Toggle terminal", cx),
        "hovering the Terminal item shows no tooltip"
    );

    cx.simulate_click(item.bounds().center(), Modifiers::none());
    cx.run_until_parked();
    assert!(terminal_open(&r, cx), "a click on Terminal opens the drawer");
    let item = by_id("status-terminal", cx).expect("still drawn");
    assert_eq!(item.checked(), Some(true), "it reads on while the drawer shows");

    cx.simulate_click(item.bounds().center(), Modifiers::none());
    cx.run_until_parked();
    assert!(!terminal_open(&r, cx), "a second click hides it");

    // The key does the same, and the item follows it.
    cx.simulate_keystrokes(keys::TOGGLE_BOTTOM_KEY);
    cx.run_until_parked();
    assert!(terminal_open(&r, cx), "the toggle key opens the drawer");
    assert_eq!(by_id("status-terminal", cx).and_then(|s| s.checked()), Some(true));
}

#[gpui::test]
fn the_folder_is_a_button_that_opens_it_in_the_editor(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    // A fake editor: it writes the folder it was asked to open.
    let dir = tempfile::tempdir().expect("tempdir");
    let marker = dir.path().join("opened");
    let editor = dir.path().join("fake-editor.sh");
    std::fs::write(
        &editor,
        format!("#!/bin/sh\nprintf '%s' \"$1\" > '{}'\n", marker.display()),
    )
    .expect("script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&editor, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    let settings = dir.path().join("settings.toml");
    std::fs::write(&settings, format!("editor = {:?}\n", editor.display().to_string()))
        .expect("settings");
    r.ws.update(cx, |ws, _| ws.layout.path = Some(settings));

    let shown = r.ws.read_with(cx, |ws, _| ws.folder.clone());
    let short = crate::ui::short_path(&shown, dirs::home_dir().as_deref()).to_string();
    let name = shown
        .file_name()
        .expect("a folder name")
        .to_string_lossy()
        .into_owned();
    let item = by_id("status-path", cx).expect("the status bar draws the folder");
    assert_eq!(item.role(), Some(gpui::accesskit::Role::Button), "the folder is a button");
    assert_eq!(item.label(), Some(format!("Folder: {short}").as_str()));
    Workspace::clear_shown_text();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let (drawn, _) = Workspace::shown_status_text("status-path").expect("its text is drawn");
    assert_eq!(drawn, name, "the bar draws the folder's name, not its whole path");
    assert!(
        hover_shows(item.bounds().center(), &format!("{short}. Open in editor"), cx),
        "hovering the folder shows no tooltip with its path"
    );

    cx.simulate_click(item.bounds().center(), Modifiers::none());
    super::threads_test::wait_until(cx, "the editor to open", |_| marker.exists());
    let opened = std::fs::read_to_string(&marker).expect("marker");
    let want = r.ws.read_with(cx, |ws, _| {
        ws.project.as_ref().map(|p| p.path.clone())
    });
    assert_eq!(
        Some(std::path::PathBuf::from(opened.trim())),
        want,
        "the click opened another folder"
    );
}

#[gpui::test]
fn tab_walks_the_bar_in_order(cx: &mut TestAppContext) {
    let (r, cx) = super::focus_rig::rig_with_threads(1, cx);
    let shown = r.ws.read_with(cx, |ws, _| ws.folder.clone());
    let folder = format!(
        "Folder: {}",
        crate::ui::short_path(&shown, dirs::home_dir().as_deref())
    );
    super::focus_rig::press_until(cx, "tab", |n| n == folder);
    let mut walked = vec![folder.clone()];
    for _ in 0..3 {
        super::focus_rig::press(cx, "tab");
        walked.push(super::focus_rig::named(cx));
    }
    assert_eq!(
        walked,
        [folder.as_str(), "Terminal", "Devices", "Account: Acme Team"],
        "Tab walks the status bar out of order"
    );
}
