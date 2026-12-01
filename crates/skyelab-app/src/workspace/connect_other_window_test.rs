//! #124: the Connect dialog that made a client asks about it itself, in whichever window shows it: no approval prompt
//! stacks in the hub, an unrelated hub dialog stays, and another client's call leaves the Connect dialog alone.

use super::outside_harness::open;
use super::outside_ui::open_connect;
use super::*;
use gpui::{AnyWindowHandle, VisualTestContext};

fn labels(window: &mut gpui::Window) -> Vec<String> {
    let mut d: Vec<String> = crate::ui::test_support::snapshots(window)
        .into_iter()
        .filter(|s| s.role() == Some(gpui::Role::Dialog))
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    d.sort();
    d
}

/// The dialogs drawn in `h` (the test's own window read directly, another through its handle).
fn dialogs_in(h: AnyWindowHandle, cx: &mut VisualTestContext) -> Vec<String> {
    let own = cx.update(|window, _| window.window_handle()) == h;
    if own {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        return cx.update(|window, _| labels(window));
    }
    cx.update(|_, app| h.update(app, |_, window, _| window.refresh()).expect("window open"));
    cx.run_until_parked();
    cx.update(|_, app| h.update(app, |_, window, _| labels(window)).expect("window open"))
}

fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.executor().advance_clock(crate::ui::motion::FADE_OUT * 2);
    cx.run_until_parked();
}

#[gpui::test]
fn the_connect_dialog_asks_in_its_own_window(cx: &mut gpui::TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    let hub = cx.update(|window, _| window.window_handle());
    cx.dispatch_action(NewWindow);
    cx.run_until_parked();
    let other = cx
        .update(|_, cx| window_handles(cx))
        .into_iter()
        .find(|h| *h != hub)
        .expect("a second window");

    crate::ui::test_support::open(cx, "Rename project");
    cx.update(|_, app| {
        other
            .update(app, |_, window, app| open_connect(window, app))
            .expect("window open")
    });
    cx.run_until_parked();
    let id = o.connect_app("Claude Code", "work", cx);
    cx.update(|_, cx| {
        cx.set_global(super::outside_ui::JustConnected(Some((
            id.clone(),
            skyelab_core::outside_clients::Kind::ClaudeCode,
        ))))
    });
    o.ws.update_in(cx, |ws, window, cx| ws.outside_hello(&id, "claude-code", window, cx));
    settle(cx);

    let hub_dialogs = dialogs_in(hub, cx);
    assert!(
        hub_dialogs.iter().any(|d| d == "Rename project"),
        "UNRELATED_CLOSED: {hub_dialogs:?}"
    );
    assert!(
        !hub_dialogs.iter().any(|d| d.starts_with("Allow")),
        "PROMPT_STACKED: {hub_dialogs:?}"
    );
    assert_eq!(dialogs_in(other, cx), ["Use SkyeLab in another app"], "CONNECT_CLOSED");
}

#[gpui::test]
fn another_clients_call_leaves_the_connect_dialog_alone(cx: &mut gpui::TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    let older = o.connect_app("Claude Code", "work", cx);
    cx.update(open_connect);
    cx.run_until_parked();
    o.ws.update_in(cx, |ws, window, cx| ws.outside_hello(&older, "claude-code", window, cx));
    settle(cx);
    let hub = cx.update(|window, _| window.window_handle());
    let d = dialogs_in(hub, cx);
    assert!(
        d.iter().any(|d| d == "Use SkyeLab in another app"),
        "PICKS_LOST: an older client's call closed the Connect dialog: {d:?}"
    );
}
