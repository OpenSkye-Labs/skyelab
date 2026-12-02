//! #211.4: the approval card's state ("Waiting for approval", or "Not answered" once its agent is gone) and the plan
//! card's "Waiting for approval" are Label nodes: a text search found only the cards' buttons. "Not answered" is the
//! same `body_text` call's other branch; a test can't reach it (a stop withdraws the ask).

use super::claude_folded_turns_test::{One, one_view, wait_until};
use super::thread_model::Item;
use crate::ui::test_support::snapshots;
use gpui::accesskit::Role;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_agent::Mode;
use skyelab_core::Provider;
use std::path::Path;

fn start<'a>(prompt: &str, mode: Mode, cx: &'a mut TestAppContext) -> (One, &'a mut VisualTestContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    one.view.update(cx, |v, _| v.mode = mode);
    one.view
        .update_in(cx, |v, window, cx| v.submit_remote(prompt, window, cx))
        .expect("started");
    wait_until(cx, "the ask", |cx| {
        one.view.read_with(cx, |v, _| v.items.iter().any(|i| matches!(i, Item::Approval(_))))
    });
    (one, cx)
}

fn has_label(cx: &mut VisualTestContext, text: &str) -> bool {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
        .iter()
        .any(|s| !s.hidden() && s.role() == Some(Role::Label) && s.label() == Some(text))
}

#[gpui::test]
fn a_pending_approval_says_so_in_the_tree(cx: &mut TestAppContext) {
    let (_one, cx) = start("permit", Mode::Default, cx);
    assert!(has_label(cx, "Waiting for approval"));
}

#[gpui::test]
fn a_pending_plan_says_so_in_the_tree(cx: &mut TestAppContext) {
    let (_one, cx) = start("plan it", Mode::Plan, cx);
    wait_until(cx, "the plan card", |cx| cx.debug_bounds("plan-card").is_some());
    assert!(has_label(cx, "Waiting for approval"));
}
