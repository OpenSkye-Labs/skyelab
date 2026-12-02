//! #211.3: the subagent banner above the composer names its buttons by the thread they act on, and its "Subagent
//! needs approval" text is a node. Bare "Details" and "Stop" read "Stop, Stop" with two banners shown.
#![cfg(unix)]

use super::delegation_test::{open, rig, start, wait_until};
use super::panels::Ask;
use crate::ui::test_support::snapshots;
use gpui::TestAppContext;
use gpui::accesskit::Role;

#[gpui::test]
fn the_banner_names_its_buttons_by_the_thread_and_its_text_is_a_node(cx: &mut TestAppContext) {
    let (rig, accounts, config) = rig();
    let (ws, cx) = open(&rig, accounts, config, cx);
    let parent = start(&ws, rig.work_a, &format!("delegate {} permit", rig.work_b), cx);
    wait_until(cx, "the child waits on its approval", |cx| {
        parent.read_with(cx, |p, _| matches!(&p.children[..], [c] if c.ask == Some(Ask::Approval)))
    });
    wait_until(cx, "the banner drawn", |cx| {
        parent.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        cx.debug_bounds("subagent-strip").is_some()
    });
    let title = parent.read_with(cx, |p, _| p.title());
    let snaps = cx.update(|window, _| snapshots(window));
    let named = |role: Role, name: &str| snaps.iter().any(|s| !s.hidden() && s.role() == Some(role) && s.label() == Some(name));
    assert!(named(Role::Label, "Subagent needs approval"), "the banner's text is a Label node");
    assert!(named(Role::Button, &format!("Details: {title}")), "Details names its thread");
    assert!(named(Role::Button, &format!("Stop subagents: {title}")), "Stop names its thread");
    let bare = snaps.iter().filter(|s| matches!(s.label(), Some("Details" | "Stop"))).count();
    assert_eq!(bare, 0, "no bare Details or Stop is left");
}
