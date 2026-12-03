//! Scheduled tasks, drawn in T3's shape: a header with "New task", the missed-runs setting, the editor
//! card while open, then one row per task (title, prompt, schedule · next run, last run, its thread, the controls).

mod editor;
mod overview;

use super::page::{Editor, Row, ScheduledPage};
use crate::ui;
use crate::ui::SkyeIcon;
use crate::ui::{A11yScrollArea as _, ActiveTheme as _, FocusTrapExt as _};
use crate::ui::{Button, Switch};
use crate::ui::{Icon, h_flex, v_flex};
use crate::workspace::OpenThread;
use gpui::{
    AnyElement, Context, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Window, div, prelude::*,
};
use skyelab_core::schedule::Schedule;

/// "in 5m", "in 3h": a future time, the way the sidebar shows past ones.
fn until(now: i64, at: i64) -> String {
    if at <= now {
        return "now".into();
    }
    format!("in {}", ui::ago(at, now))
}

impl ScheduledPage {
    fn render_row(&self, first: bool, row: &Row, now: i64, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, ui::ink(theme, theme.danger));
        let t = &row.task;
        let id = t.id;
        let schedule = t
            .schedule
            .parse::<Schedule>()
            .map_or_else(|_| t.schedule.clone(), |s| s.label());
        let when = match (t.enabled, t.next_run_at) {
            (false, _) => "Paused".to_owned(),
            (true, Some(at)) => format!("Next run {}", until(now, at)),
            (true, None) => "Not scheduled".to_owned(),
        };
        let status = t.last_status.as_deref().map(|s| {
            let color = match s {
                "started" => theme.success,
                "paused" | "failed" => theme.danger,
                _ => theme.warning,
            };
            let at = t
                .last_run_at
                .map(|at| format!(" {}", ui::ago(now, at)))
                .unwrap_or_default();
            ui::Pill::new(format!("{}{at}", capitalize(s))).color(color)
        });
        let link = row.thread.clone().map(|(thread, title)| {
            div()
                .id(SharedString::from(format!("sched-thread-wrap-{id}")))
                .debug_selector(move || format!("sched-thread-{id}"))
                .child(
                    Button::new(SharedString::from(format!("sched-thread-{id}")))
                        .ghost()
                        .xsmall()
                        .role(gpui::accesskit::Role::Link)
                        .accessibility_label(format!("Open thread {title}"))
                        .label(title)
                        .max_w(gpui::px(240.))
                        .on_click(move |_, window, cx| {
                            crate::workspace::dispatch(
                                Box::new(OpenThread { id: thread }),
                                window,
                                cx,
                            )
                        }),
                )
        });
        let armed = self.deleting == Some(id);
        let page = cx.entity().downgrade();
        let controls = h_flex()
            .flex_shrink_0()
            .gap_1()
            .child(
                Switch::new(SharedString::from(format!("sched-on-{id}")))
                    .checked(t.enabled)
                    .accessibility_label(format!("Enable {}", t.title))
                    .on_click(
                        cx.listener(move |this, on: &bool, _, cx| this.set_enabled(id, *on, cx)),
                    ),
            )
            .child(
                Button::new(SharedString::from(format!("sched-run-{id}")))
                    .ghost()
                    .xsmall()
                    .icon(SkyeIcon::Play)
                    .tooltip(if row.running {
                        "Already running"
                    } else {
                        "Run now"
                    })
                    .disabled(row.running)
                    .accessibility_label(format!("Run {} now", t.title))
                    .on_click(cx.listener(move |this, _, _, cx| this.run_now(id, cx))),
            )
            .child(
                Button::new(SharedString::from(format!("sched-edit-{id}")))
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(SkyeIcon::PenLine))
                    .tooltip("Edit")
                    .on_click(move |_, window, cx| {
                        let _ = page.update(cx, |this, cx| this.edit(id, window, cx));
                    }),
            )
            .child(
                Button::new(SharedString::from(format!("sched-delete-{id}")))
                    .ghost()
                    .xsmall()
                    .when(armed, |b| b.danger().label("Delete?"))
                    .when(!armed, |b| {
                        b.icon(Icon::new(SkyeIcon::Trash)).tooltip("Delete")
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.delete(id, cx))),
            );
        ui::group_row(first, theme)
            .items_start()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .truncate()
                            .child(
                                Button::new(SharedString::from(format!("sched-select-{id}")))
                                    .ghost()
                                    .xsmall()
                                    .label(t.title.clone())
                                    .justify_start()
                                    .px_0()
                                    .accessibility_selected(self.selected == Some(id))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.selected = (this.selected != Some(id)).then_some(id);
                                        this.deleting = None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("sched-prompt-{id}")))
                            .text_size(ui::META)
                            .text_color(muted)
                            .when(self.selected != Some(id), |el| el.line_clamp(2))
                            .text_ellipsis()
                            .child(t.prompt.clone()),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .text_size(ui::META)
                            .text_color(muted)
                            .child(format!("{} · {schedule} · {when}", row.project))
                            .children(
                                row.running
                                    .then(|| ui::Pill::new("Running").color(theme.info)),
                            )
                            .children(status.filter(|_| !row.running))
                            .children(link),
                    )
                    .children(
                        t.last_error
                            .clone()
                            .filter(|_| t.last_status.as_deref() != Some("started"))
                            .map(|e| div().text_size(ui::META).text_color(danger).child(e)),
                    ),
            )
            .child(controls)
            .into_any_element()
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

impl Render for ScheduledPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = super::now_ms(cx);
        let theme = cx.theme().clone();
        let (muted, danger) = (theme.muted_foreground, ui::ink(&theme, theme.danger));
        let prefs = ui::Popover::new("sched-prefs")
            .trigger(|open| Button::new("sched-prefs-button").ghost().small()
                .icon(SkyeIcon::Settings).tooltip("Scheduler settings")
                .accessibility_expanded(open))
            .content(|_, cx| {
                let skip = super::settings(cx).skip_missed;
                let theme = cx.theme();
                let muted = theme.muted_foreground;
                ui::group(theme).child(
            ui::group_row(true, theme)
                .child(
                    v_flex()
                        .flex_1()
                        .gap_0p5()
                        .child(div().font_weight(gpui::FontWeight::MEDIUM).child("Run missed tasks at start"))
                        .child(div().text_size(ui::META).text_color(muted).child(
                            "A run missed while SkyeLab was closed runs once when it starts. Off skips it.",
                        )),
                )
                .child(
                    Switch::new("sched-missed")
                        .checked(!skip)
                        .accessibility_label("Run missed tasks at start")
                        .on_click(|on: &bool, _, cx| {
                            let s = skyelab_core::ScheduledSettings { skip_missed: !*on, ..super::settings(cx) };
                            super::save_settings(s, cx).detach();
                        }),
                ),
        )
            });
        let filter = (!self.rows.is_empty()).then(|| {
            crate::workspace::usage_page_render::segments(
                "sched-filter",
                "Filter scheduled tasks",
                &[
                    (None, "All"),
                    (Some(true), "Active"),
                    (Some(false), "Paused"),
                ],
                self.filter,
                |this: &mut Self, filter, cx| {
                    this.filter = filter;
                    this.deleting = None;
                    cx.notify();
                },
                cx,
            )
        });
        let header = ui::header(&theme)
            .child(
                div()
                    .id("scheduled-title")
                    .flex_1()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(if let Some(editor) = &self.editor {
                        if editor.draft.id == 0 {
                            "New scheduled task"
                        } else {
                            "Edit scheduled task"
                        }
                    } else {
                        "Scheduled tasks"
                    }),
            )
            .children(self.editor.is_none().then_some(filter).flatten())
            .children(self.editor.is_none().then_some(prefs))
            .children(self.editor.is_none().then(|| {
                Button::new("sched-new")
                    .primary()
                    .small()
                    .icon(Icon::new(SkyeIcon::Plus))
                    .label("New task")
                    .on_click(
                        cx.listener(|this, _, window, cx| this.new_task(None, None, window, cx)),
                    )
            }))
            .child(
                Button::new("close-utility")
                    .ghost()
                    .small()
                    .icon(SkyeIcon::Close)
                    .accessibility_label("Close Scheduled tasks")
                    .tooltip("Close (Esc)")
                    .on_click(|_, window, cx| {
                        crate::workspace::dispatch(
                            Box::new(crate::workspace::CloseUtility),
                            window,
                            cx,
                        )
                    }),
            );
        let editor = self.editor.as_ref().map(|e| self.render_editor(e, cx));
        let footer = self.editor.as_ref().map(|e| self.editor_footer(e, cx));
        let rows: Vec<AnyElement> = self
            .rows
            .iter()
            .filter(|r| self.filter.is_none_or(|enabled| r.task.enabled == enabled))
            .enumerate()
            .map(|(i, r)| self.render_row(i == 0, r, now, cx))
            .collect();
        let list = if rows.is_empty() && self.editor.is_some() {
            div().into_any_element()
        } else if rows.is_empty() {
            div()
                .debug_selector(|| "sched-empty".into())
                .child(
                    ui::group(cx.theme()).p_6().child(
                        ui::EmptyState::new(if self.rows.is_empty() {
                            "No scheduled tasks"
                        } else {
                            "No tasks match this filter"
                        })
                        .hint(if self.rows.is_empty() {
                            empty_hint()
                        } else {
                            "Choose All to show every task.".into()
                        }),
                    ),
                )
                .into_any_element()
        } else {
            ui::group(cx.theme()).children(rows).into_any_element()
        };
        let count = self.rows.len();
        let active = self.rows.iter().filter(|r| r.task.enabled).count();
        let next = self
            .rows
            .iter()
            .filter(|r| r.task.enabled)
            .filter_map(|r| Some((r.task.next_run_at?, r.task.title.as_str())))
            .min_by_key(|(at, _)| *at)
            .map_or_else(
                || "No upcoming runs".to_owned(),
                |(at, title)| format!("Next: {title} · {}", until(now, at)),
            );
        let pulse = (count > 0).then(|| {
            ui::group(&theme).px_4().py_3().child(
                h_flex()
                    .gap_5()
                    .text_size(ui::META)
                    .text_color(muted)
                    .child(format!("{count} tasks"))
                    .child(format!("{active} active"))
                    .child(format!("{} paused", count - active))
                    .child(format!(
                        "{} running",
                        self.rows.iter().filter(|r| r.running).count()
                    ))
                    .child(div().truncate().child(next)),
            )
        });
        let context = self.overview(&theme, now);
        let list = h_flex()
            .gap_4()
            .items_start()
            .flex_wrap()
            .child(div().flex_1().min_w(gpui::px(475.)).child(list))
            .children(context.map(|card| div().w(gpui::px(280.)).flex_shrink_0().child(card)));
        v_flex()
            .id("scheduled-page")
            .key_context("WorkspaceUtility")
            .role(gpui::accesskit::Role::Dialog)
            .aria_label("Scheduled tasks")
            .size_full()
            .bg(theme.background)
            .child(header)
            .child(
                div()
                    .id("scheduled-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .a11y_scroll_area()
                    .child(
                        v_flex()
                            .w_full()
                            .max_w(gpui::px(if self.editor.is_some() { 688. } else { 1120. }))
                            .mx_auto()
                            .px_6()
                            .py_6()
                            .gap_5()
                            .children(editor)
                            .children(self.editor.is_none().then_some(pulse).flatten())
                            .children(self.error.clone().map(|e| {
                                div()
                                    .id("scheduled-error")
                                    .role(gpui::accesskit::Role::Alert)
                                    .text_size(ui::META)
                                    .text_color(danger)
                                    .child(e)
                            }))
                            .children(self.editor.is_none().then_some(list)),
                    ),
            )
            .children(footer)
            .modal_trap("scheduled-trap", &self.focus_handle(cx))
    }
}

use gpui::Focusable as _;

/// Where "Schedule this prompt…" lives: the command palette, while a thread is shown (#253: not a composer menu).
pub(super) fn empty_hint() -> String {
    format!(
        "Create one, or pick \"Schedule this prompt…\" from the command palette ({}) while in a thread.",
        ui::keys("⌘K")
    )
}
