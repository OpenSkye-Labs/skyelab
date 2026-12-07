//! A follow-up to a running agent: stored and sent in order, into the running turn when steered.

use super::{Record, ThreadView};
use crate::workspace::lock;
use anyhow::Context as _;
use gpui::Context;
use skyelab_core::Account;

impl ThreadView {
    /// [`Self::follow_up`] of queued message `id`, with the chips it was queued with.
    pub(in crate::workspace) fn follow_up_queued(
        &mut self,
        id: u64,
        text: String,
        attachments: Vec<skyelab_agent::Attachment>,
        steer: bool,
        account: &Account,
        cx: &mut Context<Self>,
    ) -> bool {
        self.sent.release(id);
        let sent = self.follow_up(text.clone(), attachments, steer, account, cx);
        if !sent {
            self.sent.hold(&text, id); // put back in the queue: its chips wait there again
        }
        sent
    }

    /// Sends `text` to the running agent, into its turn with `steer`. `false` when it was refused here; the caller then
    /// keeps the prompt. A binding that moved, found where it is sent, ends the agent ([`ThreadView::end_refused`]).
    pub(in crate::workspace) fn follow_up(
        &mut self,
        text: String,
        attachments: Vec<skyelab_agent::Attachment>,
        steer: bool,
        account: &Account,
        cx: &mut Context<Self>,
    ) -> bool {
        let (Some(session), Some(thread)) = (self.session.clone(), &self.thread) else {
            return false;
        };
        // The running agent keeps the account it started with (the caller checked the view's config).
        if thread.account_id != account.id {
            return false;
        }
        // Checked again where the message is sent, against accounts.toml as saved then: a rebind may have landed
        // since the view's copy of the config.
        let (accounts_file, config, account_id) = (
            cx.try_global::<crate::workspace::AccountsFile>()
                .map(|f| f.0.clone()),
            self.config.clone(),
            thread.account_id.clone(),
        );
        let (store, id, parent) = (
            self.backend.store.clone(),
            thread.id,
            thread.parent_thread_id,
        );
        let turns = self.turns.clone();
        let (cwd, key) = (
            thread.cwd.clone(),
            crate::workspace::thread_checkpoints::turn_key(thread),
        );
        let on_sent = self.on_sent.take();
        let unsaved = self.unsaved.clone();
        // Claude folds any message sent into a running turn into that turn (one result answers both), so one sent
        // from another device or agent mid-turn is a steer too.
        let joins = self.turn_running() && account.provider == skyelab_core::Provider::Claude;
        let record = if steer || joins {
            Record::Steer(text.clone())
        } else {
            Record::Prompt(text.clone())
        };
        self.push(&record, cx);
        let kept = self.sent.keep(&self.items, &text, &attachments);
        crate::workspace::thread_find::FindHost::find_rows_changed(self); // counted as its bubble now draws it
        // Given back to the composer if the agent refuses it (lesson: a send must never lose what was typed).
        let draft = (text.clone(), attachments.clone());
        // Chained, so quick follow-ups reach the store and claude in the order they were sent.
        let prev = self.send_chain.take();
        let shown_in = self.window;
        let write = cx.background_executor().clone();
        self.send_chain = Some(cx.spawn(async move |this, cx| {
            if let Some(prev) = prev {
                prev.await;
            }
            let sent = write
                .spawn(async move {
                    // An unreadable file refuses this send but leaves the agent alone: it says nothing about a rebind.
                    let current = match &accounts_file {
                        Some(path) => skyelab_core::AccountsConfig::load(path).context(
                            "accounts.toml can't be read, so the folder's binding can't be checked; fix it, then send again",
                        )?,
                        None => config,
                    };
                    if let Some(why) = super::resume::refusal(&current, &cwd, &account_id) {
                        let now = current.thread_account(&cwd, None).ok().cloned();
                        return Err(anyhow::Error::new(Refused { why, now }));
                    }
                    // An idle child that gets a new turn takes a slot again: claimed with its status write.
                    let (was, idle) = {
                        let store = lock(&store)?;
                        let was = store.thread(id)?.map(|t| t.status).unwrap_or_default();
                        // Stop or an exit got here first: writing "running" would hold a slot with no process.
                        if !skyelab_core::delegation::is_live(&was) {
                            anyhow::bail!("the agent has ended; send again to resume it");
                        }
                        use crate::workspace::child_slots::{claim_for, delegated_parent};
                        if !skyelab_core::delegation::is_busy(&was)
                            && let Some(key) = delegated_parent(&store, id, parent)?
                        {
                            claim_for(&store, &key, Some(id))?;
                        }
                        store.set_thread_status(id, "running")?;
                        // Counted before it is sent, so a quick result can't find zero and mark the row idle early,
                        // and under the store lock, so a held idle can't land between "running" and the count.
                        let idle = turns.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0;
                        (was, idle)
                    };
                    // Before the agent gets it: what "before this turn" rewinds to. A prompt queued behind a running
                    // turn takes none, or it would overwrite that turn's own starting point.
                    if idle && let Some(key) = &key {
                        crate::workspace::thread_checkpoints::before_turn(&cwd, key);
                    }
                    // Queued first, so a full queue stores no prompt claude never got.
                    let sent = lock(&session).and_then(|mut s| {
                        if steer {
                            s.steer(&text, &attachments)
                        } else {
                            s.send_message(&text, &attachments)
                        }
                    });
                    if let Err(e) = sent {
                        turns.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                        if idle && let Some(key) = &key {
                            crate::workspace::thread_checkpoints::shared_turns::ended(key);
                        }
                        // Only if nothing (a result, Stop) has written since.
                        let _ = lock(&store).and_then(|s| match s.thread(id)? {
                            Some(t) if t.status == "running" => s.set_thread_status(id, &was),
                            _ => Ok(()),
                        });
                        return Err(e);
                    }
                    // Behind any held replies, and held itself if the store refuses it.
                    let (held, stored) = unsaved.push_and_save(&store, id, Some(record), None);
                    // Only once its own row is stored: counted while it is held, its send number would be an earlier
                    // send's, and its files and chips would land on that bubble. A held send keeps none.
                    if stored.is_ok() {
                        crate::workspace::sent_message::save(&store, id, &kept);
                    }
                    Ok((held, idle))
                })
                .await;
            if let Some(reply) = on_sent {
                // Only a limit or an ended agent is the caller's business; store details stay in the tab.
                let _ = reply.send(sent.as_ref().map(|_| ()).map_err(|e| {
                    let why = format!("{e:#}");
                    if e.is::<Refused>()
                        || why.contains("running children")
                        || why.contains("has ended")
                    {
                        why
                    } else {
                        "the message couldn't be sent; the thread's tab says why".to_owned()
                    }
                }));
            }
            let _ = this.update(cx, |this, cx| match sent {
                Ok((left, idle)) => {
                    // The turn ended before this got there, so it started a new one (a steer too): time that one.
                    if idle {
                        this.turn_started_ms = Some(crate::ui::now_ms());
                        this.asked_ms = None;
                        this.tick_while_working(cx);
                    }
                    this.saved(left, cx)
                }
                Err(e) => {
                    this.composer.restore = Some(draft);
                    match e.downcast::<Refused>() {
                        Ok(r) => {
                            this.folder_account = r.now; // newer than the view's copy of the config
                            this.end_refused(r.why.into(), cx)
                        }
                        Err(e) => this.show_error(e, cx),
                    }
                }
            });
            // Back into the prompt now if it is empty, else once the user empties it (`restore_draft`).
            let _ = shown_in.update(cx, |_, window, cx| {
                this.update(cx, |this, cx| this.restore_draft(window, cx))
            });
        }));
        true
    }
}

/// A send refused where it is sent: the folder's binding moved since the view last read it.
#[derive(Debug)]
struct Refused {
    why: String,
    now: Option<Account>,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

impl std::error::Error for Refused {}

impl ThreadView {
    /// Redraws each second while a turn runs, so "Working for …" ticks. A new turn replaces the last one's timer.
    // shortcut: redraws the whole view each second; give the line its own entity if long timelines draw slowly.
    pub(super) fn tick_while_working(&mut self, cx: &mut Context<Self>) {
        self._tick = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
                let working = this.update(cx, |this, cx| {
                    let working = this.starting || this.turn_running();
                    cx.notify();
                    working
                });
                if !matches!(working, Ok(true)) {
                    return;
                }
            }
        }));
    }
}
