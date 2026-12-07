//! "Edit from here" on a sent message (T3's TimelineUserMessageRow): asks first, then starts a fork with the
//! conversation up to just before that message, under the same account, with the message in the fork's composer.
//! "Revert files too" also puts the folder's files back as they were before it, through the Changes tab's checkpoint
//! rewind (refused, as there, when another thread worked in the folder since).
//!
//! Always a fork, for every provider: Claude Code can resume a session at an earlier message
//! (`--resume-session-at`), but SkyeLab keeps no Claude message ids to name it, and Codex, Cursor and Antigravity
//! can't rewind a session at all. The source thread stays as it is.

use crate::ui;
use crate::ui::{Button, Icon};
use crate::workspace::changes_model;
use crate::workspace::thread_checkpoints::{self, shared_claims};
use crate::workspace::thread_model::Item;
use crate::workspace::{OpenThread, Workspace, lock};
use anyhow::Context as _;
use gpui::{Action, AnyElement, AppContext as _, Context, SharedString, Window, prelude::*, px};
use skyelab_git::RewindPlan;

/// Edits thread `id`'s message that `turns` finished turns came before.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct EditFromHere {
    pub id: i64,
    /// Finished turns before the message: where the fork's history is cut, and its checkpoint turn is `turns + 1`.
    pub turns: usize,
    /// The thread's finished turns: the checkpoint turn is trusted only while the checkpoints count as many.
    pub all_turns: usize,
    /// The message as the composer can hold it again (without its "Attached: …" line).
    pub text: String,
}

/// What Revert files would do, worked out before asking.
pub(in crate::workspace) enum Files {
    Revert(RewindPlan),
    /// Why it can't (no checkpoint, another thread's edits since, nothing to change).
    No(String),
}

/// The action for prompt row `ix` of a local thread with a row: `None` for anything else.
pub(in crate::workspace) fn of(
    view: &crate::workspace::thread::ThreadView,
    ix: usize,
) -> Option<EditFromHere> {
    let id = view.thread.as_ref()?.id;
    if view.remote.is_some() {
        return None;
    }
    let Item::Prompt(shown) = view.items.get(ix)? else {
        return None;
    };
    let count = |items: &[Item]| {
        (items.iter())
            .filter(|i| matches!(i, Item::Done { .. }))
            .count()
    };
    let text = crate::workspace::thread::composer::recallable(shown).unwrap_or_default();
    Some(EditFromHere {
        id,
        turns: count(&view.items[..ix]),
        all_turns: count(&view.items),
        text: text.to_owned(),
    })
}

/// The message row's button.
pub(in crate::workspace) fn button(action: EditFromHere) -> AnyElement {
    Button::new(SharedString::from(format!("edit-from-{}", action.turns)))
        .ghost()
        .xsmall()
        .icon(Icon::new(crate::ui::SkyeIcon::PenLine))
        .tooltip("Edit from here")
        .accessibility_label(format!("Edit from message {}", action.turns + 1))
        .on_click(move |_, window, cx| crate::workspace::dispatch(action.boxed_clone(), window, cx))
        .into_any_element()
}

/// What reverting `dir`'s files to before message `a` would change. Blocking (git): run off the UI thread.
pub(in crate::workspace) fn plan(
    dir: &std::path::Path,
    key: &str,
    a: &EditFromHere,
    store: &crate::workspace::SharedStore,
) -> Files {
    let turn = a.turns as u32 + 1;
    let read = (skyelab_git::checkpoints(dir, key))
        .and_then(|c| Ok((c, skyelab_git::turn_bases(dir, key)?)));
    // Turns from before checkpoints began, or one still being taken: which checkpoint is "before" is unknown.
    let last = read
        .as_ref()
        .ok()
        .and_then(|(c, _)| c.iter().map(|c| c.turn).max());
    if last != Some(a.all_turns as u32) {
        return Files::No("SkyeLab can't tell which checkpoint comes before this message.".into());
    }
    if shared_claims::rewind_blocked(dir, key, turn, store) {
        return Files::No(shared_claims::rewind_refusal(turn));
    }
    let to = read.map(|(c, b)| changes_model::turn_start(&c, &b, turn).cloned());
    match to {
        Ok(Some(to)) => match skyelab_git::plan_rewind(dir, &to.tree) {
            Ok(plan) if plan.is_empty() => Files::No("The files already match.".into()),
            Ok(plan) => Files::Revert(plan),
            Err(e) => Files::No(format!("Can't read the files: {e:#}")),
        },
        _ => Files::No("There is no checkpoint from before this message.".into()),
    }
}

impl Workspace {
    /// Works out what Revert files would do, then asks. Refused while the thread runs a turn.
    pub(in crate::workspace) fn edit_from_here(
        &mut self,
        a: &EditFromHere,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.edit_busy(a.id, cx) {
            return self.say(
                "Stop the running turn first, then edit from here.",
                window,
                cx,
            );
        }
        let (store, a) = (self.backend.store.clone(), a.clone());
        let b = a.clone();
        let task = cx.background_spawn(async move {
            let src = lock(&store)?.thread(b.id)?.context("the thread is gone")?;
            let key = thread_checkpoints::key(&src);
            anyhow::Ok(plan(&src.cwd, &key, &b, &store))
        });
        cx.spawn_in(window, async move |this, cx| {
            let files = task.await;
            let _ = this.update_in(cx, |ws, window, cx| match files {
                Ok(files) => ask(a, files, window, cx),
                Err(e) => ws.say(format!("Couldn't edit from here: {e:#}"), window, cx),
            });
        })
        .detach();
    }

    fn edit_busy(&self, id: i64, cx: &gpui::App) -> bool {
        (self.open_view(id, cx)).is_some_and(|v| v.read(cx).turn_running() || v.read(cx).starting)
    }

    /// The confirm's choice: forks (the account checked again), then reverts the files when `revert` holds a plan.
    pub(in crate::workspace) fn confirm_edit(
        &mut self,
        a: &EditFromHere,
        revert: Option<RewindPlan>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.edit_busy(a.id, cx) {
            return self.say(
                "Stop the running turn first, then edit from here.",
                window,
                cx,
            );
        }
        let (store, config, prefs) = (
            self.backend.store.clone(),
            self.accounts_job(cx),
            super::prefs::get(cx),
        );
        let a = a.clone();
        let task = cx.background_spawn(async move {
            let config = config();
            let fork =
                super::fork::make_fork(&store, &config, a.id, a.turns, &prefs, Some(&a.text))?;
            let Some(plan) = revert else {
                return anyhow::Ok((fork, None));
            };
            let src = lock(&store)?.thread(a.id)?.context("the thread is gone")?;
            // The source's own folder, under its own account, asked again right before writing.
            let reverted = (config
                .thread_account(&src.cwd, Some(&src.account_id))
                .map(|_| ()))
            .and_then(|()| {
                let turn = a.turns as u32 + 1;
                if shared_claims::rewind_blocked(
                    &src.cwd,
                    &thread_checkpoints::key(&src),
                    turn,
                    &store,
                ) {
                    anyhow::bail!(shared_claims::rewind_refusal(turn));
                }
                Ok(skyelab_git::rewind(&src.cwd, &plan, false)?)
            });
            Ok((fork, reverted.err()))
        });
        cx.spawn_in(window, async move |this, cx| {
            let done = task.await;
            let _ = this.update_in(cx, |ws, window, cx| match done {
                Ok((fork, failed)) => {
                    ws.thread_started(&fork, cx);
                    ws.open_thread(&OpenThread { id: fork.id }, window, cx);
                    if let Some(e) = failed {
                        ws.say(
                            format!("Forked, but the files weren't reverted: {e:#}"),
                            window,
                            cx,
                        );
                    }
                }
                Err(e) => ws.say(format!("Couldn't edit from here: {e:#}"), window, cx),
            });
        })
        .detach();
    }
}

/// "Edit from here?": what happens, and the file choice.
fn ask(a: EditFromHere, files: Files, window: &mut Window, cx: &mut Context<Workspace>) {
    let ws = cx.entity().downgrade();
    let (note, plan) = match files {
        Files::Revert(plan) => (
            format!(
                "Revert files too also puts this folder's files back as they were before the message (your own edits \
                 since included). {}",
                changes_model::rewind_message(&plan, false)
            ),
            Some(plan),
        ),
        Files::No(why) => (format!("Files can't be reverted: {why}"), None),
    };
    ui::open_dialog(window, cx, move |dialog, _, _| {
        let choice = |id: &'static str, label: &'static str, revert: bool| {
            let (ws, a, plan) = (ws.clone(), a.clone(), plan.clone().filter(|_| revert));
            Button::new(id)
                .debug_selector(move || id.into())
                .small()
                .label(label)
                .on_click(move |_, window, cx| {
                    ui::close_dialog(window, cx);
                    let _ = ws.update(cx, |ws, cx| ws.confirm_edit(&a, plan.clone(), window, cx));
                })
        };
        dialog
            .w(px(480.))
            .title("Edit from here?")
            .child(
                "SkyeLab can't rewind an agent's session in place, so this starts a new thread with the conversation \
                 up to just before this message, under this thread's account, and puts the message in its composer \
                 to edit and send. This thread stays as it is.",
            )
            .child(note.clone())
            .footer(
                ui::dialog_footer()
                    .child(ui::dialog_cancel("edit-from-cancel"))
                    .child(choice("edit-from-keep", "Keep files", false).primary())
                    .when(plan.is_some(), |f| {
                        f.child(choice("edit-from-revert", "Revert files too", true).danger())
                    }),
            )
    });
}
