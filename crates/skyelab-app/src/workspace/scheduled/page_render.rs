//! Scheduled tasks, drawn in T3's shape: a header with "New task", the missed-runs setting, the editor
//! card while open, then one row per task (title, prompt, schedule · next run, last run, its thread, the controls).

mod editor;
mod overview;
mod row;

use super::page::{Editor, Row, ScheduledPage};
use crate::ui;
use crate::ui::SkyeIcon;
use crate::ui::{A11yScrollArea as _, ActiveTheme as _, FocusTrapExt as _};
use crate::ui::{Button, Switch};
use crate::ui::{Icon, h_flex, v_flex};
use crate::workspace::OpenThread;
use gpui::{
    AnyElement, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div,
    prelude::*, px,
};

/// "in 5m", "in 3h": a future time, the way the sidebar shows past ones.
fn until(now: i64, at: i64) -> String {
    if at <= now {
        return "now".into();
    }
    format!("in {}", ui::ago(at, now))
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

impl Render for ScheduledPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        // The kit's dropdown trigger: a screen reader's Click opens it too, not only a mouse down (#290).
        let prefs = Button::new("sched-prefs-button")
            .ghost()
            .small()
            .icon(SkyeIcon::Settings2)
            .tooltip("Scheduler settings")
            .dropdown_popover(gpui::Anchor::TopRight, |_, cx| {
                let skip = super::settings(cx).skip_missed;
                let theme = cx.theme();
                let muted = theme.muted_foreground;
                h_flex().gap_4().p_3()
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
            .children(self.editor.is_some().then(|| {
                Button::new("sched-editor-back")
                    .ghost()
                    .small()
                    .label("← Scheduled tasks")
                    .on_click(cx.listener(|this, _, window, cx| this.leave_editor(window, cx)))
            }))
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
            // An empty list has its own New task in the middle (#290: not two).
            .children((self.editor.is_none() && !self.rows.is_empty()).then(|| {
                Button::new("sched-new")
                    .primary()
                    .small()
                    .icon(Icon::new(SkyeIcon::Plus))
                    .label("New task")
                    .on_click(
                        cx.listener(|this, _, window, cx| this.new_task(None, None, window, cx)),
                    )
            }))
            .child(div().h(px(20.)).child(ui::Divider::vertical()))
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
        let footer = self.editor.as_ref().map(|e| self.editor_footer(e, cx));
        let view = cx.entity();
        v_flex()
            .id("scheduled-page")
            .key_context("WorkspaceUtility")
            .role(gpui::accesskit::Role::Dialog)
            .aria_label("Scheduled tasks")
            .size_full()
            .bg(theme.background)
            .child(header)
            .child(
                ui::by_width(move |width, window, cx| {
                    view.update(cx, |this, cx| this.body(width, window, cx))
                })
                .flex_1()
                .min_h_0()
                .w_full(),
            )
            .children(footer)
            .modal_trap("scheduled-trap", &self.focus_handle(cx))
    }
}

impl ScheduledPage {
    fn body(&self, width: gpui::Pixels, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let now = super::now_ms(cx);
        let muted = theme.muted_foreground;
        if let Some(editor) = &self.editor {
            let body = v_flex()
                .w_full()
                .max_w(px(688.))
                .mx_auto()
                .p_6()
                .child(self.render_editor(editor, cx));
            return pane("scheduled-scroll", body, &self.scroll, &theme, window)
                .size_full()
                .into_any_element();
        }
        if self.rows.is_empty() {
            return div()
                .id("sched-empty")
                .debug_selector(|| "sched-empty".into())
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    v_flex()
                        .max_w(px(440.))
                        .items_center()
                        .gap_4()
                        .child(
                            div()
                                .size(px(40.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(ui::RADIUS_LG)
                                .bg(theme.muted)
                                .border_1()
                                .border_color(theme.border)
                                .child(Icon::new(SkyeIcon::Clock)),
                        )
                        .child(ui::EmptyState::new("No scheduled tasks").page())
                        .child(new_task_button("sched-empty-new", cx))
                        .child(
                            div()
                                .text_size(ui::META)
                                .text_color(muted)
                                .text_center()
                                .child(empty_hint()),
                        ),
                )
                .into_any_element();
        }
        let rows: Vec<_> = self
            .rows
            .iter()
            .filter(|r| self.filter.is_none_or(|enabled| r.task.enabled == enabled))
            .enumerate()
            .map(|(i, r)| self.render_row(i == 0, r, now, window, cx))
            .collect();
        let list = v_flex()
            .gap_2()
            .child(ui::SectionHeader::new("Tasks"))
            .child(
                ui::Card::new()
                    .flush()
                    .children(rows.is_empty().then(|| {
                        v_flex()
                            .items_center()
                            .p_4()
                            .gap_2()
                            .child(ui::EmptyState::new("No tasks match this filter"))
                            .child(
                                Button::new("sched-show-all")
                                    .ghost()
                                    .xsmall()
                                    .label("Show all")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.filter = None;
                                        cx.notify();
                                    })),
                            )
                    }))
                    .children(rows),
            );
        let context = self.overview(&theme, now, cx);
        let pulse = self.pulse(now, &theme);
        let error = self.error.clone().map(|e| {
            div()
                .id("scheduled-error")
                .role(gpui::accesskit::Role::Alert)
                .px_5()
                .pt_2()
                .text_size(ui::META)
                .text_color(ui::ink(&theme, theme.danger))
                .child(e)
        });
        if width < px(920.) {
            return pane(
                "scheduled-scroll",
                v_flex()
                    .w_full()
                    .p_4()
                    .gap_4()
                    .child(pulse)
                    .children(error)
                    .child(list)
                    .children(context),
                &self.scroll,
                &theme,
                window,
            )
            .size_full()
            .into_any_element();
        }
        v_flex()
            .size_full()
            .child(div().px_5().pt_4().pb_3().child(pulse))
            .children(error)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        pane(
                            "scheduled-scroll",
                            div().px_5().py_4().child(list),
                            &self.scroll,
                            &theme,
                            window,
                        )
                        .h_full(),
                    )
                    .child(
                        div()
                            .w(px(340.))
                            .h_full()
                            .flex_shrink_0()
                            .border_l_1()
                            .border_color(theme.border)
                            .child(
                                pane(
                                    "scheduled-inspector-scroll",
                                    v_flex().px_5().py_4().gap_5().children(context),
                                    &self.inspector_scroll,
                                    &theme,
                                    window,
                                )
                                .size_full(),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn pulse(&self, now: i64, theme: &ui::Theme) -> impl IntoElement + use<> {
        let active = self.rows.iter().filter(|r| r.task.enabled).count();
        let paused = self.rows.len() - active;
        let running = self.rows.iter().filter(|r| r.running).count();
        let next = self
            .rows
            .iter()
            .filter(|r| r.task.enabled)
            .filter_map(|r| Some((r.task.next_run_at?, r.task.title.as_str())))
            .min_by_key(|(at, _)| *at);
        let divider = || div().h(px(14.)).child(ui::Divider::vertical());
        ui::Card::new().flush().px_4().py_2p5().child(
            h_flex()
                .gap_3()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(
                    div()
                        .text_color(theme.foreground)
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(format!("{active} active")),
                )
                .children((paused > 0).then(|| format!("· {paused} paused")))
                .child(divider())
                .child(if running == 0 {
                    div().child("None running").into_any_element()
                } else {
                    h_flex()
                        .gap_1p5()
                        .text_color(ui::ink(theme, theme.info))
                        .child(ui::Spinner::new().size(px(12.)).color(theme.info))
                        .child(format!("{running} running"))
                        .into_any_element()
                })
                .child(divider())
                .child(next.map_or_else(
                    || div().child("No upcoming runs").into_any_element(),
                    |(at, title)| {
                        h_flex()
                            .gap_1()
                            .min_w_0()
                            .child("Next:")
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme.foreground)
                                    .child(title.to_owned()),
                            )
                            .child(div().flex_shrink_0().child(format!("· {}", until(now, at))))
                            .into_any_element()
                    },
                )),
        )
    }
}

fn pane(
    id: &'static str,
    child: impl IntoElement,
    scroll: &gpui::ScrollHandle,
    theme: &ui::Theme,
    window: &Window,
) -> gpui::Div {
    ui::edge_fade::with_vertical_fades(
        div()
            .id(id)
            .size_full()
            .overflow_y_scroll()
            .a11y_scroll_area()
            .track_scroll(scroll)
            .child(child),
        scroll,
        theme.background,
        id,
        window,
    )
}

fn new_task_button(id: &'static str, cx: &mut Context<ScheduledPage>) -> Button {
    Button::new(id)
        .primary()
        .small()
        .icon(SkyeIcon::Plus)
        .label("New task")
        .on_click(cx.listener(|this, _, window, cx| this.new_task(None, None, window, cx)))
}

use gpui::Focusable as _;

/// Where "Schedule this prompt…" lives: the command palette, while a thread is shown (#253: not a composer menu).
pub(super) fn empty_hint() -> String {
    format!(
        "Create one, or pick \"Schedule this prompt…\" from the command palette ({}) while in a thread.",
        ui::keys("⌘K")
    )
}
