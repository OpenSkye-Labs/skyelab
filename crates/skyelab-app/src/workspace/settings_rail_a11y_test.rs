//! #188 item 4: with Settings open, the rail's Usage and Scheduled tasks buttons leave the accessibility tree (the
//! Settings section nav has the same names, so each read twice); the rest of the rail, Settings' own toggle
//! included, stays reachable beside the page.

use super::threads_test::{fixture, open_workspace, setup};
use super::*;
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::{TestAppContext, VisualTestContext};

fn nodes(cx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
}

/// The visible, not hidden nodes named `label`.
fn reachable<'a>(nodes: &'a [ElementSnapshot], label: &str) -> Vec<&'a ElementSnapshot> {
    nodes.iter().filter(|s| s.label() == Some(label) && s.visible() && !s.hidden()).collect()
}

#[gpui::test]
fn settings_leaves_no_rail_duplicate_in_the_tree(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    cx.dispatch_action(OpenSettings);
    let open = nodes(cx);
    let rail = cx.debug_bounds("rail").expect("the rail");
    // Settings' section nav names these too (its rows aren't kit test nodes, so only the rail's side is checked).
    for label in ["Usage", "Scheduled tasks"] {
        let in_rail: Vec<_> =
            reachable(&open, label).into_iter().filter(|s| rail.contains(&s.bounds().center())).collect();
        assert!(in_rail.is_empty(), "the rail's {label} is out of the tree under Settings: {in_rail:?}");
    }
    for label in ["Home", "Bots", "Pull requests", "Issues", "Settings"] {
        let found = reachable(&open, label);
        assert!(found.iter().any(|s| rail.contains(&s.bounds().center())), "the rail's {label} stays reachable");
    }

    // Closed again, the rail's buttons are back.
    ws.update_in(cx, |ws, window, cx| ws.close_settings(window, cx));
    let closed = nodes(cx);
    for label in ["Usage", "Scheduled tasks"] {
        assert_eq!(reachable(&closed, label).len(), 1, "{label} is the rail's again");
    }
}
