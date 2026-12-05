//! #289.2: while an ask waits (a Bash approval, a plan, a question), the only Interrupt is the composer's: the card
//! draws none. The cards once drew their own beside Deny, styled like it, with nothing telling the two apart.

use super::claude_folded_turns_test::{one_view, wait_until};
use super::thread_model::Item;
use crate::ui::test_support::snapshots;
use gpui::TestAppContext;
use gpui::accesskit::Role;
use skyelab_agent::Mode;
use skyelab_core::Provider;
use std::path::Path;

/// Interrupt buttons beyond the composer's (which shows only while the view counts the turn as running).
fn card_interrupts(prompt: &str, mode: Mode, cx: &mut TestAppContext) -> usize {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    one.view.update(cx, |v, _| v.mode = mode);
    one.view
        .update_in(cx, |v, window, cx| v.submit_remote(prompt, window, cx))
        .expect("started");
    wait_until(cx, "the ask", |cx| {
        one.view.read_with(cx, |v, _| v.items.iter().any(|i| matches!(i, Item::Approval(_))))
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let composer = usize::from(one.view.read_with(cx, |v, _| v.turn_running()));
    let all = cx
        .update(|window, _| snapshots(window))
        .iter()
        .filter(|s| !s.hidden() && s.role() == Some(Role::Button))
        .filter(|s| s.label().is_some_and(|l| l.starts_with("Interrupt")))
        .count();
    all - composer
}

#[gpui::test]
fn a_waiting_approval_draws_no_interrupt(cx: &mut TestAppContext) {
    assert_eq!(card_interrupts("permit", Mode::Default, cx), 0);
}

#[gpui::test]
fn a_waiting_plan_draws_no_interrupt(cx: &mut TestAppContext) {
    assert_eq!(card_interrupts("plan", Mode::Plan, cx), 0);
}

#[gpui::test]
fn a_waiting_question_draws_no_interrupt(cx: &mut TestAppContext) {
    assert_eq!(card_interrupts("question", Mode::Default, cx), 0);
}
