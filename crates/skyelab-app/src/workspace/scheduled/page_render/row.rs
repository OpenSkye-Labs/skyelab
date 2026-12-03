use super::{OpenThread, Row, ScheduledPage, capitalize, until};
use crate::ui::{self, ActiveTheme as _, Button, Icon, SkyeIcon, Switch, h_flex, v_flex};
use gpui::{AnyElement, Context, IntoElement, SharedString, Window, div, prelude::*, px};
use skyelab_core::schedule::Schedule;

impl ScheduledPage {
    pub(super) fn render_row(
        &self,
        first: bool,
        row: &Row,
        now: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = &cx.theme().clone();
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
                    .on_click(cx.listener(move |this, on: &bool, _, cx| {
                        cx.stop_propagation();
                        this.set_enabled(id, *on, cx);
                    })),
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
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.run_now(id, cx);
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("sched-edit-{id}")))
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(SkyeIcon::PenLine))
                    .tooltip("Edit")
                    .accessibility_label(format!("Edit {}", t.title))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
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
                    .accessibility_label(format!(
                        "{} {}",
                        if armed { "Confirm delete" } else { "Delete" },
                        t.title
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.delete(id, cx);
                    })),
            );
        let selected = self.selected == Some(id);
        let focus = window
            .use_keyed_state(
                SharedString::from(format!("sched-row-focus-{id}")),
                cx,
                |_, cx| cx.focus_handle().tab_stop(true),
            )
            .read(cx)
            .clone();
        let key_focus = focus.clone();
        let toggle = move |this: &mut Self, cx: &mut Context<Self>| {
            this.selected = (this.selected != Some(id)).then_some(id);
            this.deleting = None;
            cx.notify();
        };
        let leading = if row.running {
            ui::Spinner::new()
                .size(px(12.))
                .color(theme.info)
                .into_any_element()
        } else {
            match t.last_status.as_deref() {
                Some("paused" | "failed") => Icon::new(SkyeIcon::CircleAlert)
                    .size_3()
                    .text_color(theme.danger)
                    .into_any_element(),
                Some("skipped") => Icon::new(SkyeIcon::TriangleAlert)
                    .size_3()
                    .text_color(theme.warning)
                    .into_any_element(),
                _ => ui::StatusDot::new(if t.enabled && t.last_run_at.is_some() {
                    theme.success
                } else {
                    muted.opacity(0.5)
                })
                .into_any_element(),
            }
        };
        let selected_bg = if theme.is_dark() {
            theme.accent
        } else {
            theme.popover
        };
        ui::group_row(first, theme)
            .id(SharedString::from(format!("sched-select-{id}")))
            .debug_selector(move || format!("sched-select-{id}"))
            .role(gpui::accesskit::Role::Button)
            .aria_label(format!("{} · {} · {when}", t.title, row.project))
            .aria_selected(selected)
            .track_focus(&focus)
            .relative()
            .items_start()
            .cursor_pointer()
            .hover(|el| el.bg(theme.table_hover))
            .when(selected, |el| {
                el.bg(selected_bg).child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left_0()
                        .w(px(2.))
                        .bg(theme.primary),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| toggle(this, cx)))
            .on_key_down(
                cx.listener(move |this, e: &gpui::KeyDownEvent, window, cx| {
                    if key_focus.is_focused(window)
                        && matches!(e.keystroke.key.as_str(), "enter" | "space")
                    {
                        toggle(this, cx);
                        cx.stop_propagation();
                    }
                }),
            )
            .child(div().w(px(16.)).flex_shrink_0().pt_1().child(leading))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .text_size(ui::BODY)
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .truncate()
                            .child(t.title.clone()),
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
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .child(ui::Monogram::new(&row.project))
                                    .child(format!("{} · {schedule} · {when}", row.project)),
                            )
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
