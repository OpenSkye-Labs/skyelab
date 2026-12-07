//! Interrupting the running turn, and stopping (killing and reaping) the agent.

use super::{Interrupt, Stop, ThreadView, lock};
use anyhow::Context as _;
use gpui::{AppContext as _, Context, Window};
use std::sync::atomic::Ordering;

impl ThreadView {
    pub(in crate::workspace) fn interrupt(
        &mut self,
        _: &Interrupt,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.remote.is_some() {
            return self.remote_interrupt(cx);
        }
        if let Some(session) = self.session.clone() {
            self.in_background(cx, move || lock(&session)?.interrupt());
            if self.turn_running() {
                self.interrupt_pending(cx);
            }
        }
    }

    pub(in crate::workspace) fn stop(&mut self, _: &Stop, _: &mut Window, cx: &mut Context<Self>) {
        // Remote: the other machine interrupts.
        if self.remote.is_some() {
            return self.remote_interrupt(cx);
        }
        self.stop_requested = true;
        // While starting, the start task sees the flag and kills the new session.
        if !self.starting {
            self.kill(cx);
        }
        cx.notify();
    }

    /// Kills the agent. The pump keeps storing what it already printed, then `ended` runs.
    pub(super) fn kill(&mut self, cx: &mut Context<Self>) {
        let (Some(session), Some(thread)) = (self.session.clone(), &self.thread) else {
            return;
        };
        let (store, id) = (self.backend.store.clone(), thread.id);
        let cut = self.turn_running();
        self.composer.queue.paused |= cut;
        let status = super::teardown::ended_status(cut || self.marked_interrupted());
        // Now, so the stream's `ended` (it may run first) keeps it.
        if let Some(t) = &mut self.thread {
            t.status = status.into();
        }
        self._task = Some(cx.spawn(async move |this, cx| {
            let stopped = cx
                .background_spawn(async move {
                    lock(&session)?.kill().context("stopping the agent")?;
                    lock(&store)?.set_thread_status(id, status)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(e) = stopped {
                    return this.show_error(e, cx);
                }
                this.session = None; // killed and reaped, so dropping it doesn't wait
                // Stopped mid-turn: its end checkpoint is queued now, before a resume can start the next turn.
                if this.turns.swap(0, Ordering::SeqCst) > 0 {
                    this.checkpoint_turn_end(cx);
                }
                this.finish(cx); // stores cut-off text first
                if cut {
                    this.save_now(super::teardown::cut_off(this.turn_started_ms), cx);
                }
            });
        }));
    }
}
