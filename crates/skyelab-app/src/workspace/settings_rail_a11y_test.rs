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
fn settings_hides_rail_destinations(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    cx.dispatch_action(OpenSettings);
    let open = nodes(cx);
    let rail = cx.debug_bounds("rail").expect("the rail");
    for label in ["Home", "Bots", "Pull requests", "Issues", "Usage", "Scheduled tasks", "Settings"] {
        let found = reachable(&open, label);
        assert!(!found.iter().any(|s| rail.contains(&s.bounds().center())), "the rail's {label} must be hidden");
    }

    // Closed again, the rail's buttons are back.
    ws.update_in(cx, |ws, window, cx| ws.close_settings(window, cx));
    let closed = nodes(cx);
    for label in ["Usage", "Scheduled tasks"] {
        assert_eq!(reachable(&closed, label).len(), 1, "{label} is the rail's again");
    }
}
