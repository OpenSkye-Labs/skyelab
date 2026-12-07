//! The queue above the composer (T3's queued messages): each waiting message with Send now, Edit and Remove; Resume
//! once a stop paused it; and the keys that send the oldest one now (⌘⇧↩, ⌃↩) or edit the newest (⌥↑).

use super::composer_queue::SendMode;
use super::composer_state::{EditQueued, SendAlternate, SendQueuedNow, Submit};
use super::thread::ThreadView;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::{Button, Icon, SkyeIcon, h_flex, v_flex};
use crate::workspace::thread_extras::prefs;
use gpui::{AnyElement, Context, Focusable as _, SharedString, Window, div, prelude::*};

impl ThreadView {
    /// Whether the composer holds something a send would take: text (a live chip's marker is text) or files. A chip
    /// whose marker was deleted stays only for Undo, so it isn't a draft.
    fn has_draft(&self, cx: &gpui::App) -> bool {
        !self.prompt.read(cx).value().trim().is_empty() || !self.composer.attachments.is_empty()
    }

    /// Sends queued message `id` now: into the running turn as a steer, or as the next turn when none runs (resuming a
    /// stopped agent). A command can't go into a turn, so it moves to the front instead.
    pub(in crate::workspace) fn send_queued_now(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(text) = (self.composer.queue.iter())
            .find(|q| q.id == id)
            .map(|q| q.text.clone())
        else {
            return;
        };
        if !self.turn_running() {
            // Sent as the composer sends it (its account check, a resume), so the draft has to be out of the way.
            if self.has_draft(cx) {
                self.composer.notice = Some("Send or clear your draft first.".into());
                return cx.notify();
            }
            let rows = self.items.len();
            if let Some(q) = self.composer.queue.take(id) {
                // shortcut: sent again through the composer, so its bubble shows the text without the queued chips.
                self.sent.drop_held(id);
                self.set_prompt(q.text, window, cx);
                self.composer.attachments = q.attachments;
                self.submit(Submit::Send, window, cx);
            }
            // A message handed to the agent counts its turn off this thread, so `turn_running` can't say so yet:
            // draining now would send the next one into that turn.
            let handed = (self.items.iter().skip(rows))
                .any(|i| matches!(i, crate::workspace::thread_model::Item::Prompt(_)));
            // A command run here (`/model`, `/clear`) starts no turn: what waits behind it goes on, or after `/clear`
            // waits for Resume in the new session.
            if !handed && !self.turn_running() && !self.starting {
                match text.trim() {
                    "/clear" => self.composer.queue.paused = true,
                    _ => self.after_turn(cx),
                }
            }
            return cx.notify();
        }
        if super::composer_queue::mode(true, true, &text) == SendMode::Queue {
            self.composer.queue.move_front(id);
            return cx.notify();
        }
        let account = match self.send_account() {
            Ok(account) => account,
            Err(why) => return self.end_refused(why, cx),
        };
        if !account.provider.steers() {
            let name = account.provider.label();
            self.composer.notice = Some(
                format!("{name} can't steer a running turn; it will send when this turn ends.")
                    .into(),
            );
            return cx.notify();
        }
        if let Some(q) = self.composer.queue.take(id)
            && !self.follow_up_queued(
                q.id,
                q.text.clone(),
                q.attachments.clone(),
                true,
                &account,
                cx,
            )
        {
            self.composer.queue.put_back(q); // not taken: it stays first in line
        }
        cx.notify();
    }

    /// Resume on a paused queue: it drains again, starting with the oldest message now when no turn runs.
    pub(in crate::workspace) fn resume_queue(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A draft in the way refuses the send (`send_queued_now`): the queue stays paused, Resume with it.
        if !self.turn_running() && self.has_draft(cx) && !self.composer.queue.is_empty() {
            self.composer.notice = Some("Send or clear your draft first.".into());
            return cx.notify();
        }
        self.composer.queue.paused = false;
        if !self.turn_running()
            && let Some(id) = self.composer.queue.first()
        {
            self.send_queued_now(id, window, cx);
        }
        cx.notify();
    }

    /// Edit: the message and its files go back into the composer; a draft there is stashed first, not lost.
    pub(in crate::workspace) fn edit_queued(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.composer.queue.iter().any(|q| q.id == id) {
            return;
        }
        if self.has_draft(cx) {
            self.stash_prompt(&super::composer_stash::StashPrompt, window, cx);
        }
        if let Some(q) = self.composer.queue.take(id) {
            self.sent.drop_held(id);
            self.set_prompt(q.text, window, cx);
            self.composer.attachments.extend(q.attachments);
            self.focus_prompt(window, cx);
        }
        cx.notify();
    }

    pub(in crate::workspace) fn remove_queued(&mut self, id: u64, cx: &mut Context<Self>) {
        self.composer.queue.take(id);
        self.sent.drop_held(id);
        cx.notify();
    }

    /// Cmd/Ctrl-Enter in the prompt (the field passes it on after its own handling): while a turn runs, the follow-up
    /// setting's opposite. When the send shortcut needs this key to send the text at all, it is the plain send, and
    /// Shift adds the opposite (T3's rule). An empty prompt sends the oldest queued message now.
    pub(in crate::workspace) fn send_alternate(
        &mut self,
        _: &SendAlternate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.card_follows = false;
        let text = self.prompt.read(cx).value();
        if !self.has_draft(cx)
            && let Some(id) = self.composer.queue.first()
        {
            return self.send_queued_now(id, window, cx);
        }
        let plain_enter_sends = prefs::get(cx).send_shortcut.enter_sends(&text);
        let how = match self.turn_running() && plain_enter_sends {
            true => Submit::Alternate,
            false => Submit::Send,
        };
        self.submit(how, window, cx);
    }

    /// ⌘⇧↩ (and ⌃↩ on macOS): the oldest queued message now. In a prompt whose send needs Cmd/Ctrl-Enter, while a
    /// turn runs, it is the opposite follow-up action instead.
    pub(in crate::workspace) fn send_queued_key(
        &mut self,
        _: &SendQueuedNow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self.prompt.read(cx).value();
        let typing = self.prompt.read(cx).focus_handle(cx).is_focused(window);
        if typing
            && self.turn_running()
            && self.has_draft(cx)
            && !prefs::get(cx).send_shortcut.enter_sends(&text)
            && window.modifiers().shift
        {
            return self.submit(Submit::Alternate, window, cx);
        }
        match self.composer.queue.first() {
            Some(id) => self.send_queued_now(id, window, cx),
            None => cx.propagate(),
        }
    }

    /// ⌥↑ at the start of the prompt: the most recently queued message, to edit.
    pub(in crate::workspace) fn edit_queued_key(
        &mut self,
        _: &EditQueued,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.composer.queue.last() {
            Some(id) if self.prompt.read(cx).cursor() == 0 => self.edit_queued(id, window, cx),
            _ => cx.propagate(),
        }
    }

    /// Messages waiting for the running turn: dashed, unfilled bubbles (a turn not sent yet), each with Send now, Edit
    /// and Remove; a paused queue says so, with Resume.
    pub(in crate::workspace) fn render_queue(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.composer.queue.is_empty() {
            return None;
        }
        let running = self.turn_running();
        let paused = self.composer.queue.paused;
        let theme = cx.theme();
        let meta = || {
            h_flex()
                .gap_1()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
        };
        let resume = paused.then(|| {
            meta()
                .debug_selector(|| "queue-paused".into())
                .child(Icon::new(SkyeIcon::Square).size_3())
                .child("Queue paused")
                .child(
                    Button::new("queue-resume")
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(SkyeIcon::Play))
                        .label("Resume")
                        .tooltip("Send the queued messages, oldest first")
                        .on_click(cx.listener(|this, _, window, cx| this.resume_queue(window, cx))),
                )
        });
        let (oldest, newest) = (self.composer.queue.first(), self.composer.queue.last());
        let rows = self.composer.queue.iter().map(|q| {
            let id = q.id;
            let shown = super::composer_state::shown_prompt(&q.text, &q.attachments);
            let waits = match (paused, running) {
                (true, _) => "Paused",
                (false, true) => "Sends when the agent finishes",
                (false, false) => "Waiting to send",
            };
            // The key sends the oldest only, so only its row names it.
            let key = match Some(id) == oldest {
                true => format!(" ({})", ui::keys("⌘⇧↩")),
                false => String::new(),
            };
            let send_tip = match running {
                true => format!("Send into the current turn now{key}"),
                false => format!("Send it now{key}"),
            };
            // Every row has the same buttons: the message's first words tell them apart.
            let first = crate::workspace::timeline_text::first_words(&q.text);
            let edit_tip = match Some(id) == newest {
                true => format!("Edit in the composer ({})", ui::keys("⌥↑")),
                false => "Edit in the composer".to_owned(),
            };
            v_flex()
                .items_end()
                .gap_1()
                .max_w(gpui::relative(0.8))
                .child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(ui::RADIUS_XL)
                        .border_1()
                        .border_dashed()
                        .border_color(theme.muted_foreground.opacity(0.4))
                        .text_size(ui::BODY)
                        .text_color(theme.muted_foreground)
                        .line_clamp(3)
                        .child(shown),
                )
                .child(
                    meta()
                        .child(Icon::new(SkyeIcon::Clock).size_3())
                        .child(waits)
                        .child(
                            Button::new(SharedString::from(format!("send-queued-{id}")))
                                .ghost()
                                .xsmall()
                                .label("Send now")
                                .accessibility_label(format!("Send now: {first}"))
                                .tooltip(send_tip)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.send_queued_now(id, window, cx)
                                })),
                        )
                        .child(
                            Button::new(SharedString::from(format!("edit-queued-{id}")))
                                .ghost()
                                .xsmall()
                                .label("Edit")
                                .accessibility_label(format!("Edit queued: {first}"))
                                .tooltip(edit_tip)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.edit_queued(id, window, cx)
                                })),
                        )
                        .child(
                            Button::new(SharedString::from(format!("unqueue-{id}")))
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(SkyeIcon::X))
                                .accessibility_label(format!("Remove queued: {first}"))
                                .tooltip("Remove from the queue")
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.remove_queued(id, cx)),
                                ),
                        ),
                )
        });
        Some(
            v_flex()
                .w_full()
                .items_end()
                .gap_2()
                .pb_2()
                .children(resume)
                .children(rows)
                .into_any_element(),
        )
    }
}
