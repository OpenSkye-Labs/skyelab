//! #124: Settings → Connected apps redraws a client's row when its state changes (its first call, Allow), with no
//! other input, and its status pill is a node of its own, not only the row's description.

use super::outside_harness::open;
use super::outside_mcp::OutsidePrompt;
use super::outside_ui::AllowOutsideApp;
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::{TestAppContext, VisualTestContext, accesskit::Role};
use skyelab_core::outside_clients::Kind;

/// The tree as last drawn: no refresh, so only a redraw the change caused shows it.
fn drawn(cx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
}

fn row_state(id: &str, cx: &mut VisualTestContext) -> (Option<String>, Vec<String>) {
    let snaps = drawn(cx);
    let row = format!("outside-app-{id}");
    let desc = snaps
        .iter()
        .find(|s| s.path().last() == Some(&row.clone().into()))
        .and_then(|s| s.description().map(str::to_owned));
    // The pill's own node: the row's description is a Label node too (#157).
    let pill = format!("outside-app-state-{id}");
    let pills = snaps
        .iter()
        .filter(|s| s.role() == Some(Role::Label) && s.path().last() == Some(&pill.clone().into()))
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    (desc, pills)
}

#[gpui::test]
fn the_row_redraws_on_its_clients_call_and_allow(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    o.ws.update_in(cx, |ws, window, cx| {
        ws.open_settings_at(crate::settings::Section::ConnectedApps, window, cx)
    });
    let id = o.ws.update(cx, |ws, cx| {
        ws.connect_outside_app("Terminal (skyelab CLI)", Kind::Cli, "work", cx)
            .expect("client made")
    });
    cx.update(|window, _| window.refresh());
    let (desc, pills) = row_state(&id, cx);
    assert!(desc.is_some_and(|d| d.starts_with("Not connected yet")));
    assert_eq!(pills, ["Not connected yet"], "PILL_NODE: the status pill isn't in the tree");

    // No prompt dialog for it (closed earlier this run), so only the row can show the call.
    cx.update(|_, cx| {
        cx.default_global::<OutsidePrompt>()
            .dismissed
            .insert(id.clone())
    });
    let _bridge = o.bridge(Some(&id));
    super::outside_harness::wait_until(cx, "the call seen", |cx| {
        cx.read(|cx| cx.try_global::<OutsidePrompt>().is_some_and(|p| p.seen.contains(&id)))
    });
    let (desc, _) = row_state(&id, cx);
    assert!(desc.as_deref().is_some_and(|d| d.starts_with("Waiting")), "STALE_WAITING: {desc:?}");

    o.ws.update_in(cx, |ws, window, cx| {
        ws.allow_outside_app(&AllowOutsideApp { id: id.clone() }, window, cx)
    });
    let (desc, pills) = row_state(&id, cx);
    assert!(desc.as_deref().is_some_and(|d| d.starts_with("Allowed")), "STALE_ALLOWED: {desc:?}");
    assert_eq!(pills, ["Allowed"]);
}
