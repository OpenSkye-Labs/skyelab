//! The Changes tab's turn scopes (T3's diff panel: the working tree, the whole thread, or one turn) and "Rewind to
//! before turn N", which asks first with every file it would change.

use super::changes::ChangesView;
use super::changes_model::{self, Scope};
use super::thread_checkpoints::shared_claims;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::{Button, Checkbox};
use crate::ui::{h_flex, v_flex};
use anyhow::Context as _;
use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*};

/// A rewind asked for while a turn runs: `_watch` asks it again once the turn ends.
pub(super) struct RewindWait {
    pub turn: u32,
    /// Stop was pressed.
    pub stopping: bool,
    _watch: gpui::Subscription,
}

/// A rewind the user was shown and has to confirm.
pub(super) struct PendingRewind {
    pub turn: u32,
    /// The checkpoint key of the thread it was planned for; it never runs while the tab follows another (#183).
    pub key: String,
    pub plan: skyelab_git::RewindPlan,
    pub overwrite_ignored: bool,
}

/// A rewind planned for one thread, confirmed while the tab follows another.
pub(super) const WRONG_THREAD: &str =
    "Can't rewind: it was asked for another thread. Nothing was changed.";

impl ChangesView {
    /// The checkpoint key of the thread this tab follows, if it has a row yet.
    pub(super) fn checkpoint_key(&self, cx: &gpui::App) -> Option<String> {
        let view = self.thread.as_ref()?.upgrade()?;
        let thread = view.read(cx).thread.as_ref()?;
        Some(super::thread_checkpoints::key(thread))
    }

    /// The followed thread's own edits and store, so a read can keep to what it may claim.
    pub(super) fn who(&self, cx: &gpui::App) -> Option<shared_claims::Attribution> {
        let view = self.thread.as_ref()?.upgrade()?;
        let view = view.read(cx);
        Some(shared_claims::Attribution {
            cwd: view.thread.as_ref()?.cwd.clone(),
            own: super::thread_checkpoints::shared_turns::own_paths(&view.items),
            store: view.backend.store.clone(),
        })
    }

    /// What rewinding is refused over: the thread's checkpoint key and the store.
    fn rewind_check(&self, cx: &gpui::App) -> Option<(String, super::SharedStore)> {
        let view = self.thread.as_ref()?.upgrade()?;
        Some((
            self.checkpoint_key(cx)?,
            view.read(cx).backend.store.clone(),
        ))
    }

    pub(super) fn set_scope(&mut self, scope: Scope, cx: &mut Context<Self>) {
        if self.scope != scope {
            self.scope = scope;
            self.rewind = None;
            // A refusal or note belongs to the scope that raised it.
            (self.publish_error, self.publish_note) = (None, None);
            self.refresh(cx);
        }
    }

    /// No turn may run: rewinding under one would race its writes. An idle agent between turns writes nothing.
    fn turn_busy(&self, cx: &gpui::App) -> bool {
        self.thread
            .as_ref()
            .and_then(|t| t.upgrade())
            .is_some_and(|t| t.read(cx).turn_running() || t.read(cx).starting)
    }

    /// The running turn's Stop: interrupts it, as the composer's Stop does; the wait's watch asks the rewind again.
    pub(super) fn stop_for_rewind(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(thread), Some(wait)) = (
            self.thread.as_ref().and_then(|t| t.upgrade()),
            self.rewind_wait.as_mut(),
        ) else {
            return;
        };
        wait.stopping = true;
        thread.update(cx, |t, cx| {
            t.interrupt(&super::thread::Interrupt, window, cx)
        });
        cx.notify();
    }

    /// Works out what rewinding to before `turn` changes, and shows it for confirming.
    pub(super) fn ask_rewind(&mut self, turn: u32, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if self.turn_busy(cx)
            && let Some(thread) = self.thread.as_ref().and_then(|t| t.upgrade())
        {
            let _watch = cx.observe(&thread, |this, _, cx| {
                if !this.turn_busy(cx)
                    && let Some(wait) = this.rewind_wait.take()
                {
                    this.ask_rewind(wait.turn, cx);
                }
            });
            self.rewind_wait = Some(RewindWait {
                turn,
                stopping: false,
                _watch,
            });
            cx.notify();
            return;
        }
        self.rewind_wait = None;
        let Some((key, store)) = self.rewind_check(cx) else {
            return;
        };
        self.busy = true;
        let dir = self.dir.clone();
        let for_key = key.clone();
        // The turn's start is read by the thread's own key, never from what the tab last showed.
        let task = cx.background_spawn(async move {
            super::thread_checkpoints::shared_turns::settle(
                &key,
                std::time::Duration::from_secs(10),
            );
            let _held = super::thread_checkpoints::shared_turns::hold_for_rewind(&dir)?;
            if shared_claims::rewind_blocked(&dir, &key, turn, &store) {
                anyhow::bail!(shared_claims::rewind_refusal(turn));
            }
            let checkpoints = skyelab_git::checkpoints(&dir, &key)?;
            let bases = skyelab_git::turn_bases(&dir, &key)?;
            let to = changes_model::turn_start(&checkpoints, &bases, turn)
                .with_context(|| format!("there is no checkpoint for turn {turn} any more"))?;
            Ok(skyelab_git::plan_rewind(&dir, &to.tree)?)
        });
        self._publish = Some(cx.spawn(async move |this, cx| {
            let plan = task.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                // The tab moved to another thread meanwhile: this answer is not for it.
                if this.checkpoint_key(cx).as_ref() != Some(&for_key) {
                    return cx.notify();
                }
                match plan {
                    Ok(plan) => {
                        this.publish_error = None;
                        this.rewind = Some(PendingRewind {
                            turn,
                            key: for_key,
                            plan,
                            overwrite_ignored: false,
                        });
                    }
                    Err(e) => this.publish_error = Some(format!("{e:#}").into()),
                }
                cx.notify();
            });
        }));
    }

    /// Rewinds exactly what the confirm showed; the rewind refuses if the files changed since.
    pub(super) fn confirm_rewind(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.turn_busy(cx) {
            return;
        }
        let (Some(pending), Some((key, store))) = (self.rewind.take(), self.rewind_check(cx))
        else {
            return;
        };
        // Planned for another thread than the one followed now: refused, whatever left it here.
        if pending.key != key {
            self.publish_error = Some(WRONG_THREAD.into());
            return cx.notify();
        }
        self.busy = true;
        let dir = self.dir.clone();
        let turn = pending.turn;
        // Asked again right before writing: another thread may have started since the confirm was shown.
        let task = cx.background_spawn(async move {
            super::thread_checkpoints::shared_turns::settle(
                &key,
                std::time::Duration::from_secs(10),
            );
            let _held = super::thread_checkpoints::shared_turns::hold_for_rewind(&dir)?;
            if shared_claims::rewind_blocked(&dir, &key, turn, &store) {
                anyhow::bail!(shared_claims::rewind_refusal(turn));
            }
            Ok(skyelab_git::rewind(
                &dir,
                &pending.plan,
                pending.overwrite_ignored,
            )?)
        });
        self._publish = Some(cx.spawn(async move |this, cx| {
            let done = task.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match done {
                    Ok(()) => {
                        this.publish_error = None;
                        this.publish_note =
                            Some(format!("Files rewound to before turn {turn}.").into());
                        this.refresh(cx);
                    }
                    Err(e) => this.publish_error = Some(format!("{e:#}").into()),
                }
                cx.notify();
            });
        }));
    }

    /// The scope picker and Rewind, for the header's left end: shown once the thread has a checkpointed turn (or a
    /// turn scope is picked). One header row, as T3's diff panel: a row of its own held only the picker (#260).
    pub(super) fn render_scopes(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let changes = self.changes.as_ref()?;
        // Only the followed thread's own turns, never ones read for another (#183).
        let turns = if changes.key == self.checkpoint_key(cx) {
            changes_model::turns(&changes.checkpoints)
        } else {
            Vec::new()
        };
        if turns.is_empty() && self.scope == Scope::Working {
            return None;
        }
        // One button and its menu, as T3's diff panel: a row of chips wrapped onto two or three lines (#251).
        let current = self.scope;
        let mut options: Vec<Scope> = [Scope::Working, Scope::SinceStart]
            .into_iter()
            .chain(turns.into_iter().map(Scope::Turn))
            .collect();
        // A turn picked before its checkpoints were read stays in the menu, checked.
        if !options.contains(&current) {
            options.push(current);
        }
        let view = cx.entity().downgrade();
        let picker = Button::new("change-scope")
            .ghost()
            .xsmall()
            .label(scope_label(current))
            .dropdown_caret(true)
            .accessibility_label(format!("Scope: {}", scope_label(current)))
            .tooltip("What the diff compares")
            .dropdown_menu(move |mut menu, _, _| {
                for &scope in &options {
                    let view = view.clone();
                    menu = menu.item(
                        ui::PopupMenuItem::new(scope_label(scope))
                            .checked(scope == current)
                            .on_click(move |_, _, cx| {
                                let _ = view.update(cx, |this, cx| this.set_scope(scope, cx));
                            }),
                    );
                }
                menu
            });
        let rewind = match self.scope {
            Scope::Turn(n) => Some(
                // An action, not another scope: an icon beside the picker (the header has no room for a label at
                // the panel's narrow width); its name and tooltip say it asks first.
                Button::new("rewind")
                    .ghost()
                    .xsmall()
                    .icon(crate::ui::SkyeIcon::Undo2)
                    .accessibility_label(format!("Rewind to before turn {n}…"))
                    .tooltip(format!(
                        "Rewind to before turn {n}: shows every file it would change and asks before touching any"
                    ))
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| this.ask_rewind(n, cx))),
            ),
            _ => None,
        };
        Some(
            h_flex()
                .id("change-scope-controls")
                .min_w_0()
                .gap_1()
                .child(picker)
                .children(rewind)
                .into_any_element(),
        )
    }

    /// Another thread worked in the folder: what this read left out of the thread's diff, or may mix in.
    pub(super) fn render_shared_note(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let note = self.changes.as_ref()?.shared_note.clone()?;
        let theme = cx.theme();
        Some(
            div()
                .id("shared-note")
                .debug_selector(|| "changes-shared-note".into())
                .px_4()
                .py_1p5()
                .border_b_1()
                .border_color(theme.border)
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(note)
                .into_any_element(),
        )
    }

    /// The confirm row for a rewind: every file it touches, and whether ignored ones are overwritten.
    pub(super) fn render_rewind_confirm(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(w) = &self.rewind_wait {
            return Some(self.render_rewind_wait(w.turn, w.stopping, cx));
        }
        let pending = self.rewind.as_ref()?;
        let theme = cx.theme();
        let msg = changes_model::rewind_message(&pending.plan, pending.overwrite_ignored);
        let ignored = !pending.plan.ignored.is_empty();
        let ticked = pending.overwrite_ignored;
        // The file list can be long: it wraps on its own line, with the choices under it.
        Some(
            v_flex()
                .id("rewind-confirm")
                .debug_selector(|| "rewind-confirm-box".into())
                .mx_4()
                .my_2()
                .p_2()
                .gap_2()
                .rounded(ui::RADIUS)
                .border_1()
                .border_color(theme.danger)
                .child(
                    div()
                        .text_size(ui::META)
                        .font_weight(FontWeight::MEDIUM)
                        .child(format!("Rewind to before turn {}? {msg}", pending.turn)),
                )
                .child(
                    h_flex()
                        .debug_selector(|| "rewind-choices".into())
                        .justify_end()
                        .gap_2()
                        .when(ignored, |row| {
                            row.child(
                                Checkbox::new("rewind-ignored")
                                    .xsmall()
                                    .label("Overwrite ignored files")
                                    .checked(ticked)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(p) = this.rewind.as_mut() {
                                            p.overwrite_ignored = !p.overwrite_ignored;
                                        }
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            Button::new("cancel-rewind")
                                .ghost()
                                .xsmall()
                                .label("Cancel")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rewind = None;
                                    cx.notify();
                                })),
                        )
                        .when(!pending.plan.is_empty(), |row| {
                            row.child(
                                Button::new("confirm-rewind")
                                    .danger()
                                    .xsmall()
                                    .label("Rewind files")
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|this, _, _: &mut Window, cx| {
                                        this.confirm_rewind(cx)
                                    })),
                            )
                        }),
                )
                .into_any_element(),
        )
    }

    /// A rewind asked for mid-turn: says why it waits, with the turn's Stop right there.
    fn render_rewind_wait(&self, turn: u32, stopping: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        h_flex()
            .id("rewind-wait")
            .debug_selector(|| "rewind-wait".into())
            .mx_4()
            .my_2()
            .p_2()
            .gap_2()
            .rounded(ui::RADIUS)
            .border_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex_1()
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child(if stopping {
                        format!(
                            "Stopping the turn… Rewind to before turn {turn} asks once it ends."
                        )
                    } else {
                        format!("A turn is running. Stop it to rewind to before turn {turn}.")
                    }),
            )
            .child(
                Button::new("cancel-rewind-wait")
                    .ghost()
                    .xsmall()
                    .label("Cancel")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.rewind_wait = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("stop-for-rewind")
                    .danger()
                    .xsmall()
                    .icon(crate::ui::SkyeIcon::Square)
                    .label("Stop")
                    .disabled(stopping)
                    .on_click(cx.listener(|this, _, window, cx| this.stop_for_rewind(window, cx))),
            )
            .into_any_element()
    }
}

/// What a scope is called in its picker.
fn scope_label(scope: Scope) -> String {
    match scope {
        Scope::Working => "Working tree".into(),
        Scope::SinceStart => "Since thread start".into(),
        Scope::Turn(n) => format!("Turn {n}"),
    }
}
