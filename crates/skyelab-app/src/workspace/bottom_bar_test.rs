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
    let bar = cx.debug_bounds("status-bar").expect("the status bar");
    let center = cx.debug_bounds("center").expect("the center pane");
    assert!(
        (center.bottom() - bar.top()).abs() <= gpui::px(0.5),
        "the hidden drawer still takes room: the center ends at {:?}, the bar starts at {:?}",
        center.bottom(),
        bar.top()
    );
    let strip = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.visible() && !s.hidden() && s.bounds().size.height > gpui::px(0.))
        .find(|s| s.label() == Some("Show terminal"));
    assert!(
        strip.is_none(),
        "a 'Show terminal' strip is still drawn: {:?}",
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
    let tip = cx.debug_bounds("tooltip: Toggle terminal").expect("the tooltip");
    let key = Box::leak(format!("kbd:{}", keys::TOGGLE_BOTTOM_KEY).into_boxed_str());
    let key = cx.debug_bounds(key).expect("the tooltip shows the toggle key");
    assert!(
        key.top() < tip.bottom() && key.bottom() > tip.top() && key.left() >= tip.right(),
        "the toggle key {key:?} isn't beside the tooltip {tip:?}"
    );

    cx.simulate_click(item.bounds().center(), Modifiers::none());
    cx.run_until_parked();
    assert!(terminal_open(&r, cx), "a click on Terminal opens the drawer");
    let item = by_id("status-terminal", cx).expect("still drawn");
    assert_eq!(item.checked(), Some(true), "it reads on while the drawer shows");

    cx.simulate_click(item.bounds().center(), Modifiers::none());
    cx.run_until_parked();
    assert!(!terminal_open(&r, cx), "a second click hides it");

    cx.simulate_keystrokes(keys::TOGGLE_BOTTOM_KEY);
    cx.run_until_parked();
    assert!(terminal_open(&r, cx), "the toggle key opens the drawer");
    assert_eq!(by_id("status-terminal", cx).and_then(|s| s.checked()), Some(true));
}

#[gpui::test]
fn the_folder_is_a_button_that_opens_it_in_the_editor(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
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
    for _ in 0..2 {
        super::focus_rig::press(cx, "tab");
        walked.push(super::focus_rig::named(cx));
    }
    assert_eq!(
        walked,
        [folder.as_str(), "Terminal", "Devices"],
        "Tab walks the status bar out of order"
    );
}

#[gpui::test]
fn the_folder_button_opens_its_folder_with_no_project_selected(cx: &mut TestAppContext) {
    super::threads_test::setup(cx);
    let f = super::threads_test::fixture(true);
    let (ws, cx) = super::threads_test::open_workspace(&f, cx);
    ws.update(cx, |ws, _| ws.page = center::Page::Welcome);
    let folder = ws.read_with(cx, |ws, _| {
        assert!(ws.project.is_none(), "precondition: no project selected");
        ws.folder.clone()
    });

    let dir = tempfile::tempdir().expect("tempdir");
    let marker = dir.path().join("opened");
    let editor = dir.path().join("fake-editor.sh");
    std::fs::write(
        &editor,
        format!("#!/bin/sh\nprintf '%s' \"$1\" > '{}'\n", marker.display()),
    )
    .expect("script");
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&editor, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    let settings = dir.path().join("settings.toml");
    std::fs::write(&settings, format!("editor = {:?}\n", editor.display().to_string()))
        .expect("settings");
    ws.update(cx, |ws, _| ws.layout.path = Some(settings));

    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let item = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.path().last() == Some(&gpui::ElementId::Name("status-path".into())))
        .expect("the bar draws the folder");
    assert_eq!(item.role(), Some(gpui::accesskit::Role::Button));
    cx.simulate_click(item.bounds().center(), Modifiers::none());
    // The shell's `>` makes the file before printf writes it: wait for its text.
    super::threads_test::wait_until(cx, "the bar's folder to open in the editor", |_| {
        std::fs::metadata(&marker).is_ok_and(|m| m.len() > 0)
    });
    let opened = std::fs::read_to_string(&marker).expect("marker");
    assert_eq!(std::path::PathBuf::from(opened.trim()), folder, "it opened another folder");
}

fn account_nodes(cx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.visible() && !s.hidden())
        .filter(|s| s.label().is_some_and(|l| l.starts_with("Account: ")))
        .collect()
}

#[gpui::test]
fn the_account_shows_once_in_the_composer(cx: &mut TestAppContext) {
    use super::threads_test::{fixture, open_workspace, project_thread, setup, type_and_send, wait_done};
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    let draft = account_nodes(cx);
    assert_eq!(
        draft.iter().map(|s| s.label()).collect::<Vec<_>>(),
        [Some("Account: Acme Team")],
        "a draft names its account once, in its composer"
    );
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    let shown = account_nodes(cx);
    assert_eq!(shown.len(), 1, "the account is named more than once: {:?}", shown.iter().map(|s| s.bounds()).collect::<Vec<_>>());
    let footer = cx.debug_bounds("composer-footer").expect("the composer's footer");
    assert!(
        footer.contains(&shown[0].bounds().center()),
        "the one account chip {:?} isn't the composer's {footer:?}",
        shown[0].bounds()
    );
    assert!(cx.debug_bounds("thread-header-account").is_none(), "the header still draws an account");
    assert!(by_id("status-account", cx).is_none(), "the status bar still draws an account");
}

#[gpui::test]
fn a_thread_on_another_account_than_its_folder_shows_its_own(cx: &mut TestAppContext) {
    use super::threads_test::{fixture, open_workspace, project_thread, setup, type_and_send, wait_done};
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    // The folder stays bound to Acme Team; the thread ran under another account (bound before a rebind).
    thread.update(cx, |v, cx| {
        let mut other = v.config.accounts[0].clone();
        other.id = "home".into();
        other.label = "Home Team".into();
        v.config.accounts.push(other);
        v.thread.as_mut().expect("the sent thread").account_id = "home".into();
        cx.notify();
    });
    let shown = account_nodes(cx);
    assert_eq!(
        shown.iter().map(|s| s.label()).collect::<Vec<_>>(),
        [Some("Account: Home Team")],
        "the composer must name the thread's own account, not the folder's"
    );
}
