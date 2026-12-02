//! Acceptance (bottom bars redesign): the status bar's sharing item is one short word, with the host, port and
//! certificate kept for its tooltip and name; at 900 and 1100 pt with long names every item fits and none is cut to a
//! stub (#163, #184); each item is a button with a name and a tooltip. The bar has no account: the composer shows it.
//! The Tab walk is `workspace::bottom_bar_test` (it needs the app's root window).

use super::calls::{Fixture, sharing_workspace, sharing_workspace_named};
use super::*;
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::{Bounds, Modifiers, Pixels, px, size};

const ACCOUNT: &str = "Acme Platform Team";
const PROJECT: &str = "a-rather-long-project-name-from-the-monorepo";
const HOST: &str = "a-very-long-machine-name-for-the-build-farm.tail1234.ts.net";

fn redraw(cx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    Workspace::clear_shown_text();
    crate::ui::shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
}

fn by_id(snaps: &[ElementSnapshot], id: &str) -> ElementSnapshot {
    snaps
        .iter()
        .find(|s| s.path().last() == Some(&gpui::ElementId::Name(id.into())))
        .cloned()
        .unwrap_or_else(|| panic!("the status bar draws {id}"))
}

fn share_on(f: &Fixture, host: &str, cx: &mut VisualTestContext) -> String {
    f.remote.update(cx, |r, cx| {
        r.status = Status::Sharing {
            name: host.into(),
            port: 7287,
            cert_until: "2099-01-01 00:00 UTC".into(),
        };
        cx.notify();
    });
    f.remote.read_with(cx, |r, _| r.status.label().to_string())
}

fn hover_shows(at: gpui::Point<Pixels>, tip: &str, cx: &mut VisualTestContext) -> bool {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    let shown = cx
        .debug_bounds(Box::leak(format!("tooltip: {tip}").into_boxed_str()))
        .is_some();
    cx.simulate_mouse_move(gpui::point(px(1.), px(1.)), None, Modifiers::none());
    cx.run_until_parked();
    shown
}

#[gpui::test]
fn sharing_reads_as_one_word_with_the_details_in_its_name_and_tooltip(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, PathBuf::from("/bin/false"), cx);
    cx.simulate_resize(size(px(1400.), px(800.)));
    let full = share_on(&f, NODE_NAME, cx);
    let snaps = redraw(cx);
    let (drawn, _) = Workspace::shown_status_text("status-remote").expect("its text is drawn");
    assert_eq!(
        drawn, "Sharing",
        "the bar shows the status, not the address"
    );
    let item = by_id(&snaps, "status-remote");
    let name = item.label().expect("named");
    for part in [NODE_NAME, "7287", "certificate valid until 2099"] {
        assert!(name.contains(part), "its name {name:?} lacks {part:?}");
    }
    for id in ["status-path", "status-remote"] {
        if let Some((text, _)) = Workspace::shown_status_text(id) {
            assert!(!text.contains(NODE_NAME), "{id} draws the host: {text:?}");
        }
    }
    assert!(
        hover_shows(
            item.bounds().center(),
            &format!("Remote: {full}. Opens Sharing & access."),
            cx
        ),
        "hovering Sharing shows no tooltip with the details"
    );
}

#[gpui::test]
fn the_bar_fits_at_900_and_1100_with_long_names(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace_named(true, PathBuf::from("/bin/false"), ACCOUNT, PROJECT, cx);
    share_on(&f, HOST, cx);
    for width in [900., 1100.] {
        cx.simulate_resize(size(px(width), px(700.)));
        let snaps = redraw(cx);
        let bar: Bounds<Pixels> = by_id(&snaps, "status-bar").bounds();
        for id in [
            "status-path",
            "status-terminal",
            "status-devices",
            "status-remote",
        ] {
            let b = by_id(&snaps, id).bounds();
            assert!(
                b.left() >= bar.left() - px(0.5)
                    && b.right() <= bar.right() + px(0.5)
                    && b.size.width > px(4.),
                "{width}: {id} {b:?} isn't inside the status bar {bar:?}"
            );
        }
        for id in ["status-path", "status-remote"] {
            let (text, _) = Workspace::shown_status_text(id)
                .unwrap_or_else(|| panic!("{width}: {id}'s text is drawn"));
            assert!(
                !crate::ui::shown_text::is_stub(&text),
                "{width}: {id} is cut to a stub: {text:?}"
            );
        }
        assert!(
            snaps
                .iter()
                .all(|s| s.path().last() != Some(&gpui::ElementId::Name("status-account".into()))),
            "{width}: the status bar still draws an account chip"
        );
    }
}

#[gpui::test]
fn every_bar_item_is_a_named_button_with_a_tooltip(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, PathBuf::from("/bin/false"), cx);
    cx.simulate_resize(size(px(1400.), px(800.)));
    let full = share_on(&f, NODE_NAME, cx);
    let snaps = redraw(cx);
    let folder = by_id(&snaps, "status-path");
    let folder_name = folder.label().expect("the folder is named").to_string();
    assert!(folder_name.starts_with("Folder: "), "{folder_name}");
    let short = folder_name.trim_start_matches("Folder: ").to_string();
    let want = [
        (folder_name.clone(), format!("{short}. Open in editor")),
        ("Terminal".into(), "Toggle terminal".into()),
        (
            "Devices".into(),
            "iOS Simulators and Android emulators".into(),
        ),
        (
            format!("Remote: {full}"),
            format!("Remote: {full}. Opens Sharing & access."),
        ),
    ];
    for (name, tip) in &want {
        let item = snaps
            .iter()
            .find(|s| s.label() == Some(name.as_str()) && s.visible())
            .unwrap_or_else(|| panic!("an item named {name:?}"));
        assert_eq!(
            item.role(),
            Some(gpui::accesskit::Role::Button),
            "{name} is a button"
        );
        assert!(
            hover_shows(item.bounds().center(), tip, cx),
            "{name} shows no tooltip {tip:?}"
        );
    }
}

/// The sharing item is a Tab stop like the bar's other buttons (this window has no root Tab binding, so step the
/// window's own focus order).
#[gpui::test]
fn the_sharing_item_is_a_tab_stop(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, PathBuf::from("/bin/false"), cx);
    cx.simulate_resize(size(px(1400.), px(800.)));
    let full = share_on(&f, NODE_NAME, cx);
    redraw(cx);
    let want = format!("Remote: {full}");
    let mut seen = Vec::new();
    for _ in 0..200 {
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        let name = cx
            .update(|window, _| crate::ui::test_support::focused_node(window))
            .and_then(|n| n.label().map(str::to_owned))
            .unwrap_or_default();
        if name.starts_with(&want) {
            return;
        }
        seen.push(name);
    }
    panic!("Tab never reached {want:?}: {seen:?}");
}
