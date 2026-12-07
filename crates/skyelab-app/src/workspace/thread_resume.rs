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
        mut thread: Thread,
        resolved: Result<Account, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.error = None;
        // After `/clear` the thread starts a new session (its row takes the new id when the agent reports it).
        if super::composer::new_session_pending(&self.items) {
            thread.agent_session_id = None;
        }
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
        match resolved {
            Ok(account) => {
                self.resume_refused = None;
                self.launch(text, attachments, account, Some(thread), window, cx);
            }
            Err(why) => {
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

/// Why a thread that ran under `account_id` can't continue in `dir` now (the account is gone, changed or turned off
/// there); `None` when it can. Never another account. It may name a path: remote clients get it through `for_remote`.
pub(in crate::workspace) fn refusal(
    config: &skyelab_core::AccountsConfig,
    dir: &std::path::Path,
    account_id: &str,
) -> Option<String> {
    config
        .thread_account(dir, Some(account_id))
        .err()
        .map(|e| refusal_text(Some(account_id), &e))
}

/// The can't-continue notice for a thread under `stored` (none: a new thread) that `e` refused.
pub(in crate::workspace) fn refusal_text(stored: Option<&str>, e: &anyhow::Error) -> String {
    match stored {
        Some(id) => format!("This thread runs under {id}, which can't run here now: {e:#}"),
        None => format!("{e:#}"),
    }
}
