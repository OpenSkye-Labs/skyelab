//! Resuming an ended thread's agent session, only under the account on its row.

use super::ThreadView;
use super::launch::BUSY_ELSEWHERE;
use crate::ui;
use crate::workspace::lock;
use gpui::{Context, SharedString, Window};
use skyelab_core::Account;
use skyelab_store::Thread;

impl ThreadView {
    /// Continues an ended thread's `claude` session, only under the account on its row: the
    /// session's files live in that account's config dir.
    pub(in crate::workspace) fn resume(
        &mut self,
        text: String,
        attachments: Vec<skyelab_agent::Attachment>,
        thread: Thread,
        resolved: Option<Account>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.error = None;
        if let Some(why) = history_refusal(&thread) {
            self.composer.attachments.extend(attachments); // kept with the unsent text
            self.resume_refused = Some(why.into());
            return cx.notify();
        }
        if let Some(session) = thread.agent_session_id.as_deref()
            && lock(&self.backend.store)
                .and_then(|s| s.session_busy_elsewhere(thread.id, session))
                .unwrap_or(false)
        {
            self.composer.attachments.extend(attachments); // kept with the unsent text
            self.resume_refused = Some(BUSY_ELSEWHERE.into());
            return cx.notify();
        }
        match refusal(&thread.account_id, resolved.as_ref()) {
            None => {
                self.resume_refused = None;
                if let Some(account) = resolved {
                    self.launch(text, attachments, account, Some(thread), window, cx);
                }
            }
            Some(why) => {
                self.composer.attachments.extend(attachments); // kept with the unsent text
                self.resume_refused = Some(why.into());
                cx.notify();
            }
        }
    }

    /// The account this thread runs on: its own (from its store row; a history-only thread's is where it ran), or for a
    /// new thread the one its folder resolves to.
    pub(in crate::workspace) fn account_badge(&self) -> ui::AccountBadge {
        // Another machine's thread runs under that machine's binding: its label and opaque id as that machine says.
        if let Some(r) = &self.remote {
            let short = crate::workspace::env_linked::short(&r.host);
            let badge = match (&r.account, r.thread_id) {
                (Some(a), _) => ui::AccountBadge::new(a.clone(), a.clone()),
                (None, _) => ui::AccountBadge::new("", format!("The folder's account on {short}")),
            };
            return match r.provider {
                Some(p) => badge.provider(p),
                None => badge,
            };
        }
        match &self.thread {
            Some(t) => match self.config.accounts.iter().find(|a| a.id == t.account_id) {
                Some(a) => ui::AccountBadge::of(a),
                None => ui::AccountBadge::new(
                    t.account_id.clone(),
                    t.history_only
                        .clone()
                        .unwrap_or_else(|| "Unknown account".into()),
                ),
            },
            None => self
                .folder_account
                .as_ref()
                .map_or_else(ui::AccountBadge::unbound, ui::AccountBadge::of),
        }
    }

    /// The folder's binding moved under the running agent (a send re-checked it): the agent ends, and the thread shows
    /// why it can't continue here, as a resume would.
    pub(in crate::workspace) fn end_refused(&mut self, why: SharedString, cx: &mut Context<Self>) {
        self.resume_refused = Some(why);
        self.stop_requested = true; // ended on purpose, not a crash; the next launch clears it
        self.kill(cx);
        cx.notify();
    }
}

/// Why a thread imported as history only (from T3 Code, under another account, or with its session gone) can never be
/// continued: not sent to, resumed, forked, handed off or side-chatted. `None` for every other thread.
pub(in crate::workspace) fn history_refusal(t: &Thread) -> Option<String> {
    t.history_only.as_ref().map(|ran_under| {
        format!(
            "Imported from T3 Code as history only: it ran under {ran_under}, so it can't be continued. Start a new \
             thread to keep working."
        )
    })
}

/// A fork or side chat has no session until its first send starts one.
pub(in crate::workspace) fn can_continue(t: &Thread) -> bool {
    t.history_only.is_none()
        && (t.agent_session_id.is_some() || t.forked_from.is_some() || t.side_of.is_some())
}

/// Why a thread that ran under `account_id` can't continue under the folder's binding `now` (its session lives in
/// that account's dir); `None` when it can. Never another account. No path: this text also goes to remote clients.
pub(in crate::workspace) fn refusal(account_id: &str, now: Option<&Account>) -> Option<String> {
    match now {
        Some(a) if a.id == account_id => None,
        Some(other) => Some(format!(
            "This folder is now bound to {} ({}), but this thread ran under {account_id}. Its session can't \
             continue under another account.",
            other.label, other.id
        )),
        None => Some(format!(
            "This folder isn't bound to {account_id} any more (unbound, or its binding needs re-confirming in \
             Settings), so this thread can't continue."
        )),
    }
}
