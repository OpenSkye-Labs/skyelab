//! Acceptance (#103): a plan waiting on the user is one card that says so. Real Claude streams the ExitPlanMode call
//! before it asks (the fake's `plan tool`), and that call draws no row of its own: no raw tool name, no escaped plan,
//! no "running" while it waits and no "error" once the user stops the turn. No "Working for" ticks while it waits,
//! and the wait doesn't count once it is answered. A long plan collapses with Expand plan, as T3's card does.

use super::claude_folded_turns_test::{One, one_view, wait_until};
use super::thread_items::ItemsView as _;
use super::thread_model::Item;
use crate::ui::test_support::snapshots;
use gpui::{Modifiers, TestAppContext, VisualTestContext};
use skyelab_core::Provider;
use std::path::Path;

/// Asks the fake for a plan the way real Claude does and waits for its card.
fn waiting_plan(cx: &mut TestAppContext) -> (One, &mut VisualTestContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    one.view
        .update_in(cx, |v, window, cx| {
            v.mode = skyelab_agent::Mode::Default;
            v.submit_remote("plan tool", window, cx)
        })
        .expect("started");
    wait_until(cx, "the plan's ask", |cx| {
        one.view.read_with(cx, |v, _| {
            v.items.iter().any(|i| matches!(i, Item::Approval(a) if a.decision.is_none()))
        })
    });
    cx.run_until_parked();
    (one, cx)
}

/// Every accessible name drawn in the window.
fn names(cx: &mut VisualTestContext) -> Vec<String> {
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

/// How tall the ExitPlanMode call's own timeline row is drawn (tool rows don't reach the a11y snapshot).
fn call_row_height(one: &One, cx: &mut VisualTestContext) -> gpui::Pixels {
    cx.run_until_parked();
    one.view.read_with(cx, |v, _| {
        let ix = v
            .items
            .iter()
            .position(|i| matches!(i, Item::Tool(t) if t.name == "ExitPlanMode"))
            .expect("the fake streamed the call first, as real Claude does");
        v.own_list()
            .bounds_for_item(ix)
            .expect("the call's row is laid out")
            .size
            .height
    })
}

fn plan_id(one: &One, cx: &mut VisualTestContext) -> String {
    one.view.read_with(cx, |v, _| {
        v.items
            .iter()
            .find_map(|i| match i {
                Item::Approval(a) => Some(a.id.clone()),
                _ => None,
            })
            .expect("the plan's ask")
    })
}

#[gpui::test]
fn a_waiting_plan_is_one_card_that_says_it_waits(cx: &mut TestAppContext) {
    let (one, cx) = waiting_plan(cx);
    let row = call_row_height(&one, cx);
    assert!(row < gpui::px(1.), "RAW_PLAN_ROW: the call draws a row of its own ({row:?} tall)");
    assert!(
        cx.debug_bounds("plan-waiting").is_some(),
        "PLAN_NOT_WAITING: the card says it waits for the user"
    );
    assert!(
        cx.debug_bounds("working-for").is_none(),
        "WORKING_WHILE_WAITING: nothing runs while the plan waits"
    );
}

#[gpui::test]
fn the_wait_does_not_count_toward_working_for(cx: &mut TestAppContext) {
    let (one, cx) = waiting_plan(cx);
    let before = one.view.read_with(cx, |v, _| v.turn_started_ms).expect("the turn's start");
    std::thread::sleep(std::time::Duration::from_millis(1100)); // the user reads the plan
    let id = plan_id(&one, cx);
    one.view.update(cx, |v, cx| v.answer_plan(&id, false, cx));
    wait_until(cx, "the turn ends", |cx| one.view.read_with(cx, |v, _| !v.turn_running()));
    let after = one.view.read_with(cx, |v, _| v.turn_started_ms).expect("the turn's start");
    assert!(
        after - before >= 1000,
        "WAIT_COUNTED: the start moves past the wait (moved {} ms)",
        after - before
    );
}

#[gpui::test]
fn stopping_a_waiting_plan_reads_no_error(cx: &mut TestAppContext) {
    let (one, cx) = waiting_plan(cx);
    one.view.update_in(cx, |v, window, cx| v.interrupt_turn(window, cx));
    // Interrupt marks the turn ended at once; the agent's own end (the call's error result) comes after.
    wait_until(cx, "the agent ends the call as Claude does on a stop", |cx| {
        one.view.read_with(cx, |v, _| {
            v.items
                .iter()
                .any(|i| matches!(i, Item::Tool(t) if t.name == "ExitPlanMode" && t.is_error))
        })
    });
    let row = call_row_height(&one, cx);
    assert!(row < gpui::px(1.), "STOPPED_READS_ERROR: the call's row is drawn ({row:?} tall)");
    let settled = one.view.read_with(cx, |v, _| {
        v.items
            .iter()
            .any(|i| matches!(i, Item::Approval(a) if a.decision.is_some()))
    });
    assert!(settled, "the card settles in its place");
    let names = names(cx);
    assert!(
        names.iter().any(|n| n.starts_with("Plan: ")),
        "SETTLED_PLAN_GONE: the settled card still shows the plan it asked about: {names:?}"
    );
}

#[gpui::test]
fn a_long_plan_expands_and_collapses(cx: &mut TestAppContext) {
    let (_one, cx) = waiting_plan(cx);
    let names = names(cx);
    assert!(
        names.iter().any(|n| n == "Expand plan"),
        "PLAN_NO_EXPAND: a 30-line plan offers Expand plan: {names:?}"
    );
    assert!(cx.debug_bounds("plan-fade").is_some(), "a fade marks the cut");
    let collapsed = cx.debug_bounds("plan-card").expect("the card").size.height;
    let expand = cx.debug_bounds("plan-expand").expect("the Expand plan button");
    cx.simulate_click(expand.center(), Modifiers::none());
    let names = self::names(cx);
    let open = cx.debug_bounds("plan-card").expect("the card").size.height;
    assert!(open > collapsed, "the whole plan shows: {collapsed:?} -> {open:?}");
    assert!(names.iter().any(|n| n == "Collapse plan"), "{names:?}");
    assert!(cx.debug_bounds("plan-fade").is_none(), "an open plan has no cut");
}

#[gpui::test]
fn a_short_plan_shows_whole_with_no_toggle(cx: &mut TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    one.view
        .update_in(cx, |v, window, cx| {
            v.mode = skyelab_agent::Mode::Default;
            v.submit_remote("plan", window, cx)
        })
        .expect("started");
    wait_until(cx, "the plan's ask", |cx| {
        one.view.read_with(cx, |v, _| {
            v.items.iter().any(|i| matches!(i, Item::Approval(a) if a.decision.is_none()))
        })
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("plan-card").is_some(), "the card is drawn");
    assert!(cx.debug_bounds("plan-expand").is_none(), "a short plan has no toggle");
    assert!(cx.debug_bounds("plan-fade").is_none(), "a short plan has no cut");
}

#[gpui::test]
fn stop_while_a_plan_waits_reads_no_interrupted_call(cx: &mut TestAppContext) {
    // Stop kills the agent, so no result comes for the call; its row would read "interrupted".
    let (one, cx) = waiting_plan(cx);
    one.view
        .update_in(cx, |v, window, cx| v.stop(&super::thread::Stop, window, cx));
    wait_until(cx, "the agent is gone", |cx| {
        one.view.read_with(cx, |v, _| v.session.is_none())
    });
    let row = call_row_height(&one, cx);
    assert!(row < gpui::px(1.), "STOPPED_READS_INTERRUPTED: the call's row is drawn ({row:?} tall)");
    let settled = one.view.read_with(cx, |v, _| {
        v.items
            .iter()
            .any(|i| matches!(i, Item::Approval(a) if a.decision.is_some()))
    });
    assert!(settled, "the card settles in its place");
}

#[test]
fn find_lands_on_the_plan_card_not_its_hidden_call() {
    use super::thread_model::{ApprovalItem, ToolItem};
    let raw = serde_json::json!({"plan": "1. Teach the zebra parser"});
    let items = vec![
        Item::Prompt("plan tool".into()),
        Item::Tool(ToolItem {
            id: "toolu_x".into(),
            name: "ExitPlanMode".into(),
            input: raw.to_string(),
            raw: raw.clone(),
            result: None,
            is_error: false,
            edit_start: None,
        }),
        Item::Approval(ApprovalItem {
            id: "p-1".into(),
            tool: "ExitPlanMode".into(),
            summary: String::new(),
            input: raw.to_string(),
            raw,
            decision: None,
            rule: None,
        }),
    ];
    assert_eq!(
        super::thread_find::matches(&items, "zebra", &str::to_owned),
        vec![2],
        "HIDDEN_ROW_MATCH: find jumps only to rows that are drawn"
    );
}

fn plan_tool(id: &str, plan: &str) -> Item {
    let raw = serde_json::json!({ "plan": plan });
    Item::Tool(super::thread_model::ToolItem {
        id: id.into(),
        name: "ExitPlanMode".into(),
        input: raw.to_string(),
        raw,
        result: None,
        is_error: false,
        edit_start: None,
    })
}

fn plan_ask(plan: &str, decided: bool) -> Item {
    let raw = serde_json::json!({ "plan": plan });
    Item::Approval(super::thread_model::ApprovalItem {
        id: "p-1".into(),
        tool: "ExitPlanMode".into(),
        summary: String::new(),
        input: raw.to_string(),
        raw,
        decision: decided.then_some(skyelab_agent::Decision::AllowOnce),
        rule: None,
    })
}

#[test]
fn only_the_call_right_before_a_plan_card_is_hidden() {
    let items = vec![
        Item::Prompt("plan".into()),
        plan_tool("toolu_a", "a first plan that failed"),
        plan_tool("toolu_b", "the plan asked"),
        plan_ask("the plan asked", false),
    ];
    let hidden = |ix: usize| match &items[ix] {
        Item::Tool(t) => super::shell_card::plan_call(&items, t),
        _ => unreachable!("a tool row"),
    };
    assert!(hidden(2), "the asked plan's call is drawn by its card");
    assert!(!hidden(1), "EARLIER_PLAN_HIDDEN: an earlier plan call keeps its own row");
}

#[test]
fn an_older_turns_open_plan_does_not_hold_the_working_line() {
    let items = vec![
        Item::Prompt("plan".into()),
        plan_ask("a plan left open", false),
        Item::Prompt("never mind, do this instead".into()),
    ];
    assert!(
        !super::thread_rows::waits_in_turn(&items),
        "OLD_ASK_HOLDS: the new turn is working, not waiting"
    );
    let mut asked = items.clone();
    asked.push(plan_ask("a new plan", false));
    assert!(super::thread_rows::waits_in_turn(&asked), "this turn's ask waits");
}
