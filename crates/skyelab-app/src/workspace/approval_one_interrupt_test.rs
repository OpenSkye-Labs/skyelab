//! #289.2: while an ask waits (a Bash approval, a plan, a question), the only Interrupt is the composer's; the card
//! draws none beside its Deny.

use super::claude_folded_turns_test::{One, one_view, wait_until};
use super::thread_model::Item;
use crate::ui::test_support::snapshots;
use gpui::accesskit::Role;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_agent::Mode;
use skyelab_core::Provider;
use std::path::Path;

/// A view whose running turn waits on the ask `prompt` makes the fake raise. The fake replays a canned turn, whose
/// result (it names no prompt) answers the first prompt sent, so a warm-up goes first and the ask comes in a turn of
/// its own. The warm-up is one the fake never answers itself: a reply of its own (`turn`) is a second result for the
/// same prompt, and if it arrived after the ask's prompt was sent it ended the ask's turn instead (#304's flake).
pub(super) fn waiting<'a>(
    prompt: &str,
    mode: Mode,
    cx: &'a mut TestAppContext,
) -> (One, &'a mut VisualTestContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    // Slow replies, as on a loaded CI runner: a `turn` warm-up then fails every run, not one in many.
    let (one, cx) = one_view(cx, Provider::Claude, bin, Some(".fake-slow-replies"));
    one.view.update(cx, |v, _| v.mode = mode);
    for p in ["warm up", prompt] {
        // Wait for the last prompt's own Done, not just "no turn running": right after a send the session may not
        // be up yet, so that check passes early and the ask's prompt is folded into the first turn.
        wait_until(cx, "the last prompt answered", |cx| {
            one.view.read_with(cx, |v, _| {
                let answered = v
                    .items
                    .iter()
                    .rposition(|i| matches!(i, Item::Prompt(_)))
                    .is_none_or(|at| v.items[at..].iter().any(|i| matches!(i, Item::Done { .. })));
                answered && !v.turn_running()
            })
        });
        one.view
            .update_in(cx, |v, window, cx| v.submit_remote(p, window, cx))
            .expect("sent");
    }
    wait_until(cx, "the ask, in a running turn", |cx| {
        one.view.read_with(cx, |v, _| {
            v.turn_running() && v.items.iter().any(|i| matches!(i, Item::Approval(a) if a.decision.is_none()))
        })
    });
    (one, cx)
}

/// The Interrupt controls on screen: kit buttons named so, and the composer's Stop circle (drawn by hand, so it is
/// found by its debug selector).
pub(super) fn interrupts(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let buttons = cx
        .update(|window, _| snapshots(window))
        .iter()
        .filter(|s| !s.hidden() && s.role() == Some(Role::Button))
        .filter(|s| s.label().is_some_and(|l| l.starts_with("Interrupt")))
        .count();
    buttons + usize::from(cx.debug_bounds("composer-stop").is_some())
}

#[gpui::test]
fn a_waiting_approval_has_one_interrupt(cx: &mut TestAppContext) {
    let (_one, cx) = waiting("permit", Mode::Default, cx);
    assert_eq!(interrupts(cx), 1);
}

#[gpui::test]
fn a_waiting_plan_has_one_interrupt(cx: &mut TestAppContext) {
    let (_one, cx) = waiting("plan", Mode::Plan, cx);
    assert_eq!(interrupts(cx), 1);
}

#[gpui::test]
fn a_waiting_question_has_one_interrupt(cx: &mut TestAppContext) {
    let (_one, cx) = waiting("question", Mode::Default, cx);
    assert_eq!(interrupts(cx), 1);
}
