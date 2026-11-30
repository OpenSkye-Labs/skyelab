//! Acceptance (#49): the details card's clock moves a running child's elapsed time every second, and redraws only
//! once a minute when nothing runs.
#![cfg(unix)] // the fake agents are shell scripts

use super::Workspace;
use super::layout::ToggleThreadDetails;
use super::thread_details::ChildLink;
use super::threads_test::{
    fixture, open_workspace, project_thread, setup, type_and_send, wait_done,
};
use crate::ui::Status;
use gpui::{Entity, TestAppContext, VisualTestContext};
use std::time::Duration;

fn renders(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> usize {
    ws.read_with(cx, |ws, cx| ws.details.read(cx).renders)
}

#[gpui::test]
fn a_running_child_ticks_the_card_each_second(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    // Tall enough that the card's Subagents rows are on screen, where the a11y tree lists them.
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(1600.)));
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();
    let set = |status, ask, cx: &mut VisualTestContext| {
        thread.update(cx, |t, cx| {
            t.children = vec![ChildLink {
                id: 99,
                title: "child".into(),
                status,
                started_ms: 1,
                ask,
                ended_ms: None,
                cost_usd: None,
            }];
            cx.notify();
        });
        cx.run_until_parked();
    };
    set(Status::Running, None, cx);
    let before = renders(&ws, cx);
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(renders(&ws, cx) > before, "a running child's seconds move");
    // Waiting on an approval, its row still says how long it has run ("Approval · 12s").
    set(Status::Running, Some(super::panels::Ask::Approval), cx);
    let before = renders(&ws, cx);
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(renders(&ws, cx) > before, "a waiting child's seconds move too");
    let names: Vec<String> = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    assert!(
        names.iter().any(|n| n.starts_with("child, Approval · ")),
        "{names:?}"
    );

    set(Status::Idle, None, cx);
    let names: Vec<String> = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    assert!(
        names.iter().any(|n| n == "child, Done"),
        "a finished child is listed in the card itself, under Subagents: {names:?}"
    );
    assert!(
        !names.iter().any(|n| n.contains("Previous agents")),
        "a spawned child is no previous agent: {names:?}"
    );
    let before = renders(&ws, cx);
    for _ in 0..3 {
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
    assert_eq!(renders(&ws, cx), before, "nothing runs: no redraw each second");
}
