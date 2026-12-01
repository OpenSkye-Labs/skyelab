//! The T3 import's preview dialog: one row per T3 project with the account it will be bound to (suggested, picked, or
//! its existing binding), its thread counts and the scripts it brings; then progress, then the result.

use super::super::Workspace;
use super::T3Paths;
use super::job::Choice;
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::TestSupportExt as _;
use crate::ui::{Button, Checkbox, Icon, PopupMenuItem, SkyeIcon, h_flex, v_flex};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, ParentElement as _, Render,
    SharedString, Task, WeakEntity, Window, div, prelude::*, px,
};
use skyelab_agent::import::t3::{self, ProjectPlan, Snapshot};
use skyelab_core::AccountsConfig;
use skyelab_core::hidden_text::reveal;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub(in crate::workspace) enum State {
    Preview,
    Running { done: usize, total: usize },
    Done(String),
}

pub(in crate::workspace) struct T3Import {
    ws: WeakEntity<Workspace>,
    config: AccountsConfig,
    pub paths: T3Paths,
    pub snap: Arc<Snapshot>,
    pub plans: Vec<ProjectPlan>,
    /// The folder is on disk: a missing one can't be imported.
    pub exists: Vec<bool>,
    pub checked: Vec<bool>,
    picks: HashMap<PathBuf, String>,
    pub cancel: Arc<AtomicBool>,
    pub state: State,
    _replan: Option<Task<()>>,
    /// A picker change is being planned: Import waits for the new counts.
    replanning: bool,
    /// Where each disk step ran (`true`: off the UI thread), for the tests.
    #[cfg(test)]
    pub off_main: Vec<(&'static str, bool)>,
    /// The last progress reported, for the tests.
    #[cfg(test)]
    pub last_progress: (usize, usize),
}

impl T3Import {
    pub(in crate::workspace) fn new(
        ws: WeakEntity<Workspace>,
        config: AccountsConfig,
        paths: T3Paths,
        snap: Snapshot,
        plans: Vec<ProjectPlan>,
        exists: Vec<bool>,
    ) -> Self {
        // Nothing is ticked until the user chooses (#141).
        let checked = vec![false; plans.len()];
        Self {
            ws,
            config,
            paths,
            snap: Arc::new(snap),
            plans,
            exists,
            checked,
            picks: HashMap::new(),
            cancel: super::new_cancel(),
            state: State::Preview,
            _replan: None,
            replanning: false,
            #[cfg(test)]
            off_main: Vec::new(),
            #[cfg(test)]
            last_progress: (0, 0),
        }
    }

    /// The checked rows, when every one has an account; `None` while one still needs a pick.
    pub(in crate::workspace) fn choices(&self) -> Option<Vec<Choice>> {
        if self.replanning {
            return None; // the counts on screen are about to change
        }
        self.plans
            .iter()
            .enumerate()
            .filter(|(ix, _)| self.checked[*ix] && self.exists[*ix])
            .map(|(ix, p)| {
                Some(Choice {
                    project: self.snap.projects[ix].id.clone(),
                    dir: p.root.clone(),
                    account: p.account.clone()?,
                    locked: p.locked,
                })
            })
            .collect()
    }

    pub(in crate::workspace) fn toggle(&mut self, ix: usize, cx: &mut Context<Self>) {
        if matches!(self.state, State::Preview) && self.exists.get(ix) == Some(&true) {
            self.checked[ix] = !self.checked[ix];
            cx.notify();
        }
    }

    /// Picks `account` for row `ix` (not for a folder already bound) and ticks it, then plans again off the UI thread.
    pub(in crate::workspace) fn pick(&mut self, ix: usize, account: &str, cx: &mut Context<Self>) {
        let Some(plan) = self.plans.get(ix).filter(|p| !p.locked) else {
            return;
        };
        self.picks.insert(plan.root.clone(), account.to_owned());
        self.plans[ix].account = Some(account.to_owned());
        self.checked[ix] = self.exists[ix];
        let (snap, config, home, picks, temp) = (
            self.snap.clone(),
            self.config.clone(),
            self.paths.home.clone(),
            self.picks.clone(),
            self.paths.temp.clone(),
        );
        let ex = cx.background_executor().clone();
        let job = cx.background_spawn(async move {
            (
                t3::plan(&snap, &config, &home, &picks, &temp),
                !ex.is_main_thread(),
            )
        });
        self.replanning = true;
        self._replan = Some(cx.spawn(async move |this, cx| {
            let (plans, off_main) = job.await;
            let _ = this.update(cx, |this, cx| {
                this.plans = plans;
                this.replanning = false;
                #[cfg(test)]
                this.off_main.push(("plan", off_main));
                #[cfg(not(test))]
                let _ = off_main;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Import pressed: the workspace binds and writes; this shows progress.
    pub(in crate::workspace) fn start(&mut self, cx: &mut Context<Self>) {
        let Some(choices) = self.choices().filter(|c| !c.is_empty()) else {
            return;
        };
        if !matches!(self.state, State::Preview) {
            return;
        }
        self.state = State::Running { done: 0, total: 0 };
        let job = super::T3Job {
            snap: self.snap.clone(),
            cancel: self.cancel.clone(),
            home: self.paths.home.clone(),
        };
        let view = cx.entity().downgrade();
        let ran = self
            .ws
            .update(cx, |ws, cx| ws.run_t3_import(choices, job, view, cx));
        if let Ok(Err(e)) = ran {
            self.state = State::Done(format!("{e:#}"));
        }
        cx.notify();
    }

    pub(in crate::workspace) fn stop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub(in crate::workspace) fn progressed(
        &mut self,
        (done, total): (usize, usize),
        cx: &mut Context<Self>,
    ) {
        #[cfg(test)]
        {
            self.last_progress = (done, total);
        }
        if matches!(self.state, State::Running { .. }) {
            self.state = State::Running { done, total };
            cx.notify();
        }
    }

    pub(in crate::workspace) fn finished(&mut self, text: String, cx: &mut Context<Self>) {
        self.state = State::Done(text);
        cx.notify();
    }

    /// The dialog's buttons for the state it is in.
    pub(in crate::workspace) fn footer(&self, view: WeakEntity<Self>, _: &App) -> Div {
        let footer = ui::dialog_footer();
        match &self.state {
            State::Preview => {
                let choices = self.choices();
                let n = choices.as_ref().map_or(0, Vec::len);
                let label = match (&choices, n) {
                    (None, _) if self.replanning => "Updating…".to_owned(),
                    (None, _) => "Pick an account for each folder".to_owned(),
                    (_, 1) => "Import 1 project".to_owned(),
                    (_, n) => format!("Import {n} projects"),
                };
                footer.child(ui::dialog_cancel("t3-import-cancel")).child(
                    Button::new("t3-import-go")
                        .primary()
                        .small()
                        .label(label)
                        .disabled(n == 0)
                        .on_click(move |_, _, cx: &mut App| {
                            let _ = view.update(cx, |v, cx| v.start(cx));
                        }),
                )
            }
            State::Running { .. } => footer.child(
                Button::new("t3-import-stop")
                    .small()
                    .label("Stop")
                    .on_click(move |_, _, cx: &mut App| {
                        let _ = view.update(cx, |v, _| v.stop());
                    }),
            ),
            State::Done(_) => footer.child(
                Button::new("t3-import-done")
                    .primary()
                    .small()
                    .label("Done")
                    .on_click(|_, window, cx: &mut App| ui::close_dialog(window, cx)),
            ),
        }
    }

    fn account_label(&self, id: &str) -> String {
        self.config
            .accounts
            .iter()
            .find(|a| a.id == id)
            .map_or_else(|| id.to_owned(), |a| a.label.clone())
    }

    fn row(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let (project, plan) = (&self.snap.projects[ix], &self.plans[ix]);
        let (exists, checked) = (self.exists[ix], self.checked[ix]);
        let home = dirs::home_dir();
        // T3's title and folder, hidden bidi and zero-width characters shown as tokens (#129).
        let folder = reveal(&ui::short_path(&project.root, home.as_deref())).into_owned();
        let name: SharedString = if project.title.trim().is_empty() {
            folder.clone().into()
        } else {
            reveal(&project.title).into_owned().into()
        };
        let archived = project.threads.iter().filter(|t| t.archived).count();
        let mut meta = vec![
            match project.threads.len() {
                1 => "1 thread".to_owned(),
                n => format!("{n} threads"),
            },
            format!("{} read-only", plan.read_only()),
        ];
        if archived > 0 {
            meta.push(format!("{archived} archived"));
        }
        if !exists {
            meta.push("folder not found".into());
        }
        if !plan.locked {
            meta.push(match plan.suggested {
                Some(_) => format!(
                    "Suggested: {} of {} threads ran under it",
                    plan.ran_suggested,
                    project.threads.len()
                ),
                None => "No suggestion; pick an account".to_owned(),
            });
        }
        let scripts = project
            .scripts
            .iter()
            .map(|s| {
                format!(
                    "{}: {}{}",
                    s.name,
                    s.command,
                    if s.setup {
                        " (runs in each new worktree)"
                    } else {
                        ""
                    }
                )
            })
            .collect::<Vec<_>>();
        let meta = meta.join(" · ");
        let about = if scripts.is_empty() {
            format!("{folder} · {meta}")
        } else {
            format!("{folder} · {meta}. Scripts: {}", scripts.join("; "))
        };
        let picker = self.picker(ix, &name, cx);
        let theme = cx.theme();
        v_flex()
            .child(
                h_flex()
                    .id(SharedString::from(format!("t3-row-{ix}")))
                    .test_support()
                    .role(gpui::accesskit::Role::CheckBox)
                    .aria_label(name.clone())
                    .aria_description(about)
                    .aria_toggled(checked.into())
                    .min_h(px(44.))
                    .py_1()
                    .px_3()
                    .gap_3()
                    .rounded(ui::RADIUS)
                    .when(exists, |row| {
                        row.cursor_pointer()
                            .hover(|s| s.bg(theme.accent))
                            .on_click(cx.listener(move |this, _, _, cx| this.toggle(ix, cx)))
                    })
                    .child(
                        Checkbox::new(SharedString::from(format!("t3-check-{ix}")))
                            .decorative()
                            .disabled(!exists)
                            .checked(checked),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(ui::BODY)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(name),
                            )
                            // The path wraps on its own line so the counts after it are never cut off.
                            .child(
                                div()
                                    .text_size(ui::META)
                                    .text_color(theme.muted_foreground)
                                    .child(folder),
                            )
                            .child(
                                div()
                                    .text_size(ui::META)
                                    .text_color(theme.muted_foreground)
                                    .child(meta),
                            ),
                    )
                    .child(picker),
            )
            .children(scripts.into_iter().map(|s| {
                div()
                    .pl(px(52.))
                    .pr_3()
                    .truncate()
                    .font_family(theme.mono_font_family.clone())
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child(s)
            }))
            .into_any_element()
    }

    fn picker(&self, ix: usize, name: &str, cx: &mut Context<Self>) -> AnyElement {
        let plan = &self.plans[ix];
        let theme = cx.theme();
        if plan.locked {
            let label = plan
                .account
                .as_deref()
                .map(|a| self.account_label(a))
                .unwrap_or_default();
            return div()
                .flex_shrink_0()
                .id(SharedString::from(format!("t3-bound-{ix}")))
                .tooltip(ui::Tooltip::text("Already bound in accounts.toml"))
                .child(
                    h_flex().gap_1().text_size(ui::META).child(label).child(
                        Icon::new(SkyeIcon::Lock)
                            .size_3()
                            .text_color(theme.muted_foreground),
                    ),
                )
                .into_any_element();
        }
        let label = plan
            .account
            .as_deref()
            .map_or_else(|| "Choose account".to_owned(), |a| self.account_label(a));
        let options: Vec<(String, String)> = self
            .config
            .accounts
            .iter()
            .map(|a| (a.id.clone(), a.label.clone()))
            .collect();
        let current = plan.account.clone();
        let view = cx.entity().downgrade();
        div()
            .flex_shrink_0()
            .id(SharedString::from(format!("t3-picker-{ix}")))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                Button::new(SharedString::from(format!("t3-account-{ix}")))
                    .ghost()
                    .xsmall()
                    .accessibility_label(format!("Account for {name}: {label}"))
                    .label(SharedString::from(label))
                    .dropdown_caret(true)
                    .dropdown_menu(move |mut menu, _, _| {
                        for (id, label) in options.clone() {
                            let on = current.as_deref() == Some(id.as_str());
                            let view = view.clone();
                            menu = menu.item(PopupMenuItem::new(label).checked(on).on_click(
                                move |_, _, cx| {
                                    let _ = view.update(cx, |v, cx| v.pick(ix, &id, cx));
                                },
                            ));
                        }
                        menu
                    }),
            )
            .into_any_element()
    }
}

impl Render for T3Import {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("T3Import");
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let note = |text: String| {
            div()
                .text_size(ui::BODY)
                .text_color(muted)
                .child(text)
                .into_any_element()
        };
        match &self.state {
            State::Done(text) => return v_flex().child(note(text.clone())),
            State::Running { done, total } => {
                let frac = if *total == 0 {
                    0.
                } else {
                    *done as f32 / *total as f32
                };
                let text = format!("Imported {done} of {total} threads…");
                return v_flex().gap_2().child(note(text.clone())).child(
                    div()
                        .id("t3-progress")
                        .test_support()
                        .role(gpui::accesskit::Role::ProgressIndicator)
                        .aria_label(text)
                        .h(px(6.))
                        .w_full()
                        .rounded_full()
                        .bg(theme.muted)
                        .child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(theme.primary)
                                .w(gpui::relative(frac)),
                        ),
                );
            }
            State::Preview => {}
        }
        if self.snap.projects.is_empty() {
            return v_flex().child(note("T3 Code has no projects to import.".into()));
        }
        let mut body = v_flex().gap_1().child(note(
            "Tick each folder to import; it is bound to the account shown. Nothing is ticked until you choose. A \
             thread continues here only if it ran under that account; the others come in as read-only history."
                .into(),
        ));
        if self.snap.skipped_rows > 0 {
            body = body.child(note(format!(
                "{} unreadable rows in T3 Code's data will be skipped.",
                self.snap.skipped_rows
            )));
        }
        let rows: Vec<AnyElement> = (0..self.snap.projects.len())
            .map(|ix| self.row(ix, cx))
            .collect();
        body.child(
            v_flex()
                .id("t3-import-rows")
                .gap_1()
                .max_h(px(420.))
                .overflow_y_scroll()
                .a11y_scroll_area()
                .children(rows),
        )
    }
}
