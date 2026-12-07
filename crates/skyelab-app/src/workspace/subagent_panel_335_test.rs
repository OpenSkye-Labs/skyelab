//! Acceptance (#335, subagent card): clicking a subagent card opens its own read-only timeline (what it was asked,
//! its calls, its report) in a right-panel tab, as T3 does; the card's chevron still opens the calls in place.

use super::subagent::{SubagentItem, SubagentStatus};
use super::thread_model::{Item, ToolItem};
use crate::ui::dock::{DockPlacement, PanelId};
use crate::workspace::worktree_thread_test::{fixture, open_thread};
use gpui::{Modifiers, MouseButton, Pixels, Point, VisualTestContext};

fn subagent() -> Item {
    let mut s = SubagentItem::new(
        "agent-1",
        "Agent",
        &serde_json::json!({ "subagent_type": "Explore", "description": "Find the parser" }),
    );
    s.status = SubagentStatus::Done;
    s.summary = Some("The parser is in parse.rs.".into());
    s.tools.push(ToolItem {
        id: "g1".into(),
        name: "Grep".into(),
        input: "\"pattern\": \"fn parse\"".into(),
        raw: serde_json::json!({ "pattern": "fn parse" }),
        result: Some("parse.rs".into()),
        is_error: false,
        edit_start: None,
    });
    Item::Subagent(s)
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn node(cx: &mut VisualTestContext, label: &str) -> Option<gpui::Bounds<Pixels>> {
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(label) && s.visible())
        .map(|s| s.bounds())
}

#[gpui::test]
fn the_card_opens_the_subagent_in_a_right_panel_tab(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    thread.update(cx, |v, cx| {
        v.items = vec![Item::Prompt("look".into()), subagent()].into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("subagent-panel").is_none(),
        "no tab before the click"
    );
    let card = node(cx, "Subagent Explore, Find the parser").expect("CARD: the subagent card");
    click(cx, card.center());
    let panel = ws
        .read_with(cx, |ws, _| ws.subagent_panel.clone())
        .expect("NO_PANEL: the card made the subagent tab");
    let (docked, open) = ws.read_with(cx, |ws, cx| {
        let d = ws.dock.read(cx);
        (
            d.panel(PanelId::from(panel.entity_id())).is_some(),
            d.is_dock_open(DockPlacement::Right),
        )
    });
    assert!(
        docked && open,
        "TAB: in the open right dock ({docked}, {open})"
    );
    let tab = panel.read_with(cx, crate::ui::dock::Panel::tab_name);
    assert_eq!(tab.as_deref(), Some("Subagent · Explore"));
    assert!(cx.debug_bounds("subagent-panel").is_some(), "the tab draws");
    assert!(
        cx.debug_bounds("subagent-calls").is_none(),
        "the card stays folded"
    );

    let calls = node(cx, "Calls in place").expect("CHEVRON: the card keeps its in-place toggle");
    click(cx, calls.center());
    assert!(
        cx.debug_bounds("subagent-calls").is_some(),
        "INLINE: the chevron opens the calls in place"
    );
}
