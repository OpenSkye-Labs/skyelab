//! The branch picker's guard: a folder's checkout never changes under its agent's live work, and the refusal's Stop.

use super::BranchPicker;
use gpui::{Context, Window};

impl BranchPicker {
    /// The folder's checkout must not change under the agent's live work: a running turn, or work it runs between
    /// turns (a background command, a subagent, an open approval). A plain idle agent runs nothing.
    pub(super) fn refuse_while_running(&mut self, cx: &mut Context<Self>) -> bool {
        let (turn, background) = self.owner.upgrade().map_or((false, false), |o| {
            let o = o.read(cx);
            (o.working(), o.holds_background_work())
        });
        (self.offers_stop, self.refused_turn) = (turn || background, turn);
        let refusal = match (turn, background) {
            (true, _) => "Stop the turn before switching branches.",
            (false, true) => {
                "The agent's background work is still running. Stop the agent before switching branches."
            }
            (false, false) => return false,
        };
        self.error = Some(refusal.into());
        cx.notify();
        true
    }

    /// The refusal's Stop, for what it refused: the turn (the agent stays; one still starting is stopped), or the agent
    /// with its background work. Nothing when that already ended by itself.
    pub(in crate::workspace) fn stop_turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let turn = self.refused_turn;
        if let Some(owner) = self.owner.upgrade() {
            owner.update(cx, |t, cx| {
                if turn && t.turn_running() {
                    t.interrupt(&super::super::thread::Interrupt, window, cx)
                } else if (turn && t.working()) || (!turn && t.holds_background_work()) {
                    t.stop(&super::super::thread::Stop, window, cx)
                }
            });
        }
        (self.error, self.offers_stop) = (None, false);
        cx.notify();
    }
}
