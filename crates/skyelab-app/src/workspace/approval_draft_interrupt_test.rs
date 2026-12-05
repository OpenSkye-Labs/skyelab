//! #289.2: the cards dropped their Interrupt, so the composer keeps one beside Send while an ask waits with a draft
//! typed (Send would decline the ask and redirect the agent, not stop it).

use super::approval_one_interrupt_test::{interrupts, waiting};
use gpui::TestAppContext;
use skyelab_agent::Mode;

#[gpui::test]
fn a_waiting_approval_with_a_draft_still_offers_interrupt(cx: &mut TestAppContext) {
    let (one, cx) = waiting("permit", Mode::Default, cx);
    one.view.update_in(cx, |v, window, cx| {
        v.prompt
            .update(cx, |p, cx| p.set_value("and run lint after", window, cx));
    });
    assert_eq!(interrupts(cx), 1, "NO_STOP_CONTROL");
}
