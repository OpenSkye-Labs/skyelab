//! Sending from the composer while an agent runs: the account check a queued message needs, the queue and its
//! Steer, giving a refused message back, and Interrupt's "Stopping…" state.

use super::composer_queue::{self, SendMode};
use super::composer_state::Submit;
use super::thread::ThreadView;
use gpui::{Context, SharedString, Window};
use skyelab_agent::Attachment;
use skyelab_core::Account;

/// How long Interrupt waits for the turn to end before it can be pressed again (and Force stop shows), as T3's.
const INTERRUPT_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
impl ThreadView {
    /// The account a send to the running agent may go to now: the thread's own, still allowed in its folder. `Err` is
    /// the can't-continue notice's reason.
    pub(in crate::workspace) fn send_account(&self) -> Result<Account, SharedString> {
        self.run_account().map_err(Into::into)
    }

    /// The composer's files for a send; an outside sender's message never takes them, only the files it brought.
    pub(in crate::workspace) fn take_attachments(&mut self, external: bool) -> Vec<Attachment> {
        if external {
            std::mem::take(&mut self.composer.external_attachments)
        } else {
            self.composer.pasted = None;
            std::mem::take(&mut self.composer.attachments)
        }
    }

    /// An interrupt was sent (the composer's Interrupt, ⌘. or the palette): "Stopping…" shows until the turn ends, or
    /// for [`INTERRUPT_WAIT`], after which Interrupt works again and Force stop shows.
    pub(in crate::workspace) fn interrupt_pending(&mut self, cx: &mut Context<Self>) {
        self.composer.queue.paused = true; // the user stopped the turn: what's queued waits for Resume (T3's)
        let n = self.composer.interrupting.map_or(1, |n| n + 1);
        self.composer.interrupting = Some(n);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(INTERRUPT_WAIT).await;
            let _ = this.update(cx, |this, cx| {
                if this.composer.interrupting == Some(n) && this.turn_running() {
                    this.composer.interrupting = None;
                    this.composer.stalled = true;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// A turn ended: refresh the footer, and when no turn is left, send the next queued message.
    pub(in crate::workspace) fn after_turn(&mut self, cx: &mut Context<Self>) {
        self.refresh_footer(cx);
        if !self.turn_running() {
            self.composer.interrupting = None;
            self.composer.stalled = false;
        }
        if self.turn_running() || self.session.is_none() {
            return;
        }
        // A stopped turn paused the queue; Resume or the next send drains it again.
        if self.composer.queue.is_empty() || self.composer.queue.paused {
            return;
        }
        let account = match self.send_account() {
            Ok(account) => account,
            Err(why) => return self.end_refused(why, cx), // the queue stays as it is
        };
        // Cursor runs one turn per process; `ended()` drains queued prompts by resuming cleanly.
        if account.provider == skyelab_core::Provider::Cursor {
            return;
        }
        // A queued `/clear` ends this session; what waits behind it goes to the next one, on Resume.
        if self
            .composer
            .queue
            .iter()
            .next()
            .is_some_and(|q| q.text == "/clear")
        {
            self.composer.queue.pop();
            self.composer.queue.paused = true;
            return self.clear_session(cx);
        }
        if let Some(next) = self.composer.queue.pop()
            && !self.follow_up_queued(
                next.id,
                next.text.clone(),
                next.attachments.clone(),
                false,
                &account,
                cx,
            )
        {
            self.composer.queue.put_back(next);
        }
        cx.notify();
    }

    pub(in crate::workspace) fn turn_running(&self) -> bool {
        if let Some(r) = &self.remote {
            return r.running;
        }
        self.session.is_some() && self.turns.load(std::sync::atomic::Ordering::SeqCst) > 0
    }

    /// What a send of `text` does now: Settings → Chat's follow-up behavior, or its opposite for `Alternate`. A
    /// provider that can't steer queues it here instead, where Resume and the queue's controls reach it.
    pub(in crate::workspace) fn send_mode(
        &self,
        how: Submit,
        text: &str,
        provider: skyelab_core::Provider,
        cx: &gpui::App,
    ) -> SendMode {
        let steers = crate::workspace::thread_extras::prefs::get(cx).follow_up
            == skyelab_core::FollowUp::Steer;
        let steer = match how {
            Submit::External => return SendMode::Now,
            Submit::Steer => true,
            Submit::Send => steers,
            Submit::Alternate => !steers,
        };
        composer_queue::mode(self.turn_running(), steer && provider.steers(), text)
    }

    /// Puts a message the agent refused back into the composer, once it is empty (the user may be typing anew).
    pub(in crate::workspace) fn restore_draft(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Called after each `set_value` that clears the prompt (it emits no Change): the cleared chips aren't deleted
        // ones, so their files stay.
        self.renote_chip_files(cx);
        if self.composer.restore.is_none()
            || !self.prompt.read(cx).value().is_empty()
            || !self.composer.attachments.is_empty()
        {
            return;
        }
        if let Some((text, attachments)) = self.composer.restore.take() {
            self.set_prompt(text, window, cx);
            self.composer.attachments = attachments;
        }
    }

    /// Holds `text` and the attachments for after the running turn, shown in the queue above the composer.
    pub(in crate::workspace) fn queue_prompt(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let attachments = std::mem::take(&mut self.composer.attachments);
        let id = self.composer.queue.push(text.clone(), attachments);
        self.sent.hold(&text, id);
        self.prompt.update(cx, |p, cx| p.set_value("", window, cx));
        self.restore_draft(window, cx); // set_value emits no Change
        // The queue takes room under the messages: keep the end of the thread in view above it.
        self.own_list().scroll_to_end();
        cx.notify();
    }

    /// Sends the prompt (and its attachments, unless `how` is external): starts or resumes the agent, or follows up
    /// on a running one, where a send during a turn queues and a steer goes into it.
    pub(in crate::workspace) fn submit(
        &mut self,
        how: super::composer_state::Submit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use super::composer_queue::SendMode;
        let external = how == super::composer_state::Submit::External;
        if !external {
            self.end_dictation(cx); // a send from another device leaves this Mac's dictation alone
            self.composer.attach_error = None;
        }
        // A docked question takes the composer's text as its answer: Send is its Next (a steer or `/side` still go).
        if how == super::composer_state::Submit::Send
            && self.dock_step().is_some()
            && crate::workspace::side_chat::side_question(self.prompt.read(cx).value().trim())
                .is_none()
        {
            return self.advance_question(window, cx);
        }
        // The caps once more before anything is taken: a read or a stash restore that finished late may have passed
        // them, and a send the agent refuses would clear the composer first.
        if !external && let Some(why) = self.over_caps() {
            self.composer.notice = Some(why.into());
            return cx.notify();
        }
        // Another machine's thread goes to that machine (`thread_remote.rs`).
        if self.remote.is_some() {
            return self.remote_submit(how, window, cx);
        }
        let text = self.prompt.read(cx).value().trim().to_string();
        let has_files = match external {
            true => !self.composer.external_attachments.is_empty(),
            false => !self.composer.attachments.is_empty(), // a live chip is in the text
        };
        if (text.is_empty() && !has_files) || self.read_only || self.starting {
            return;
        }
        // T3's `/model`, `/plan` and `/default` act here and send nothing.
        if !external && !self.is_side_chat() && self.local_command(&text, window, cx) {
            self.prompt.update(cx, |p, cx| p.set_value("", window, cx));
            self.restore_draft(window, cx); // set_value emits no Change
            return cx.notify();
        }
        // `/side <question>` (or `/btw`) asks it in a side chat instead (not from a side chat itself).
        if let Some(question) = crate::workspace::side_chat::side_question(&text)
            && !external
            && !self.is_side_chat()
        {
            if let Some(why) = self.side_refusal() {
                self.composer.notice = Some(why.into()); // the question stays in the composer
                return cx.notify();
            }
            self.prompt.update(cx, |p, cx| p.set_value("", window, cx));
            self.restore_draft(window, cx); // set_value emits no Change
            use crate::workspace::side_chat::SideAsk;
            return cx.emit(crate::workspace::thread::ThreadViewEvent::Side(
                // Chips stay with this composer; the side chat reads their names.
                SideAsk::New(question.map(|q| super::composer_inline::unmarked(&q, false))),
            ));
        }
        // Over the provider's limit: refused here, with the text kept, rather than by the agent mid-turn.
        if let Some(why) = skyelab_core::prompt::over_limit(&self.with_contexts(&text, external)) {
            self.composer.notice = Some(why.into());
            cx.notify();
            return;
        }
        // A running agent keeps the account it started with: a send re-checks the folder, and a binding that moved
        // ends the agent, as a resume would be refused. The text stays in the composer.
        // `/clear` is still ending the old agent: a send now would go to it, not to a new session.
        if self.session.is_some() && self.new_session {
            self.composer.notice = Some("Starting a new session; send again in a moment.".into());
            return cx.notify();
        }
        if self.session.is_some()
            && let Err(why) = self.send_account()
        {
            return self.end_refused(why, cx);
        }
        // The thread's own account, a delegated or outside start's, or a new thread's default: checked in this folder.
        let resolved = self.run_account();
        // Files the account's agent can't take stay in the composer, before anything is sent or cleared.
        if !external
            && let Some(why) = resolved
                .as_ref()
                .ok()
                .and_then(|a| super::composer_state::unfit(a, &self.composer.attachments))
        {
            self.composer.notice = Some(why.into());
            cx.notify();
            return;
        }
        self.composer.menu = None;
        // A new send continues a paused queue, as Resume does: one that starts the next turn takes its place and it
        // drains after, and one sent while the stopped turn winds down lets it drain once that turn ends.
        self.composer.queue.paused = false;
        if !external {
            self.own_list().scroll_to_end(); // your own send brings the end back into view, and follows it again
        }
        if self.session.is_none()
            && let Some(thread) = self.thread.clone()
        {
            let held = self.held_chips();
            let text = self.take_contexts(text, external); // before the files: their chips read as their names
            let attachments = self.take_attachments(external);
            self.resume(text, attachments, thread, resolved, window, cx);
            if self.resume_refused.is_some() && !external {
                self.put_back_chips(held); // kept with the unsent text
            }
            return;
        }
        let account = match resolved {
            Ok(account) => account,
            Err(why) => {
                self.error = Some(why.into());
                cx.notify();
                return;
            }
        };
        self.needs_binding = false;
        self.error = None;
        // A message while a permission ask is docked declines it and goes into the turn instead (the composer says so).
        let mut how = how;
        if !external
            && let Some(ask) = self
                .dock()
                .filter(|a| a.tool != skyelab_agent::QUESTION_TOOL)
                .map(|a| a.id.clone())
        {
            self.answer(&ask, skyelab_agent::Decision::Deny, cx);
            how = super::composer_state::Submit::Steer;
        }
        if self.session.is_some() {
            // Cursor runs one turn per process and cannot accept mid-turn steers or stdin follow-ups:
            // queue any non-steer send (including during the post-Result/pre-EOF window) so `ended()` resumes with it.
            if account.provider == skyelab_core::Provider::Cursor {
                if how == super::composer_state::Submit::Steer {
                    self.composer.notice = Some(
                        "Cursor can't steer a running turn; send normally to queue it for the next turn."
                            .into(),
                    );
                    cx.notify();
                    return;
                }
                let text = self.take_contexts(text, external);
                if external {
                    let files = self.take_attachments(true);
                    self.composer.queue.push(text, files);
                    self.prompt.update(cx, |p, cx| p.set_value("", window, cx));
                    if let Some(reply) = self.on_sent.take() {
                        let _ = reply.send(Ok(()));
                    }
                    cx.notify();
                    return;
                }
                return self.queue_prompt(text, window, cx);
            }
            let mode = self.send_mode(how, &text, account.provider, cx);
            let held = self.held_chips();
            let text = self.take_contexts(text, external);
            if mode == SendMode::Queue {
                return self.queue_prompt(text, window, cx);
            }
            let attachments = self.take_attachments(external);
            if self.follow_up(text, attachments, mode == SendMode::Steer, &account, cx) {
                self.prompt.update(cx, |p, cx| p.set_value("", window, cx));
                self.restore_draft(window, cx); // set_value emits no Change
            } else if !external {
                self.put_back_chips(held); // refused: the prompt stays, so do they
            }
            return;
        }
        // Several models: the workspace starts them all, the draft running the first.
        if self.comparing() && !external {
            return cx.emit(super::thread::ThreadViewEvent::Compare(Box::new(account)));
        }
        let text = self.take_contexts(text, external); // before the files: their chips read as their names
        let attachments = self.take_attachments(external);
        self.launch(text, attachments, account, None, window, cx);
    }

    /// A message from another device or an agent: sent now, as text only, never queued behind a turn and never with
    /// this tab's own attachments.
    pub(in crate::workspace) fn submit_external(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit(Submit::External, window, cx);
    }
}

impl ThreadView {
    /// Runs `text` when it is one of SkyeLab's own commands with no argument: `/model` opens the model picker,
    /// `/plan` and `/default` switch the permission mode, `/clear` starts a new session (T3's slash commands). False
    /// for anything else.
    pub(in crate::workspace) fn local_command(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match text {
            "/model" => {
                if self.composer.picker.is_none() {
                    self.toggle_picker(window, cx);
                }
            }
            "/plan" => self.set_mode(skyelab_agent::Mode::Plan, cx),
            "/default" => self.set_mode(skyelab_agent::Mode::Default, cx),
            // While a turn runs it waits in the queue, as T3's commands do (`after_turn` runs it).
            "/clear" if self.remote.is_some() || !self.turn_running() => self.clear_session(cx),
            // Cursor's queue resumes the old session when its turn ends, so it can't hold a `/clear`.
            "/clear" if self.provider() == Some(skyelab_core::Provider::Cursor) => {
                self.composer.notice =
                    Some("Cursor runs one turn at a time; send /clear once this turn ends.".into());
            }
            _ => return false,
        }
        true
    }
}
