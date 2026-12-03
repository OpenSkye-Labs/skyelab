//! Acceptance (#125): what an open modal covers is out of the accessibility tree, so no assistive tool can press it.
//! Settings hides the workspace including the rail and status bar; a dialog hides the window under it, Settings
//! included; the modal itself stays reachable.

use super::threads_test::{fixture, open_workspace, setup};
use super::*;
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::{TestAppContext, VisualTestContext};

fn nodes(cx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
}

/// Whether the drawn node named `label` is hidden; panics with every name when there is none.
fn hidden(nodes: &[ElementSnapshot], label: &str) -> bool {
    let found: Vec<_> = nodes
        .iter()
        .filter(|s| s.label() == Some(label) && s.visible())
        .collect();
    assert!(
        !found.is_empty(),
        "NO_NODE {label:?} in {:?}",
        nodes.iter().filter_map(|s| s.label()).collect::<Vec<_>>()
    );
    found.iter().all(|s| s.hidden())
}

#[gpui::test]
fn settings_and_dialogs_hide_what_they_cover(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (_ws, cx) = open_workspace(&f, cx);
    let before = nodes(cx);
    assert!(!hidden(&before, "Toggle sidebar"), "nothing is hidden with no modal");
    assert!(before.iter().all(|s| !s.hidden()), "NOTHING_HIDDEN");

    cx.dispatch_action(OpenSettings);
    let with_settings = nodes(cx);
    assert!(hidden(&with_settings, "Toggle sidebar"), "BEHIND_SETTINGS: the workspace");
    assert!(hidden(&with_settings, "Terminal"), "BEHIND_SETTINGS: the status bar's Terminal");
    assert!(hidden(&with_settings, "Home"), "BEHIND_SETTINGS: the rail");
    assert!(!hidden(&with_settings, "Search settings"), "SETTINGS_REACHABLE");
    let backdrop_hidden = |nodes: &[ElementSnapshot]| {
        nodes.iter().find(|s| s.label() == Some("Dismiss dialog"))
            .expect("the backdrop is drawn").hidden()
    };
    assert!(!backdrop_hidden(&with_settings));

    cx.update(|window, cx| {
        crate::ui::open_dialog(window, cx, |d, _, _| d.title("Probe").child("probe"))
    });
    let with_dialog = nodes(cx);
    assert!(hidden(&with_dialog, "Search settings"), "UNDER_DIALOG: Settings");
    assert!(backdrop_hidden(&with_dialog), "UNDER_DIALOG: backdrop");
    assert!(hidden(&with_dialog, "Home"), "UNDER_DIALOG: the rail");
    assert!(!hidden(&with_dialog, "Close Probe"), "DIALOG_REACHABLE");

    // A second dialog hides the first.
    cx.update(|window, cx| {
        crate::ui::open_dialog(window, cx, |d, _, _| d.title("Second").child("second"))
    });
    let stacked = nodes(cx);
    assert!(hidden(&stacked, "Close Probe"), "LOWER_DIALOG");
    assert!(!hidden(&stacked, "Close Second"), "TOP_DIALOG");
}
