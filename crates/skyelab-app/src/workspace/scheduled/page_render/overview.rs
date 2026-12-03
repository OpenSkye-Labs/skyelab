use super::{OpenThread, ScheduledPage, until};
use crate::ui::{self, Button, Theme, h_flex};
use gpui::{AnyElement, SharedString, div, prelude::*};

impl ScheduledPage {
    pub(super) fn overview(&self, theme: &Theme, now: i64) -> Option<AnyElement> {
        let muted = theme.muted_foreground;
        if self.rows.is_empty() {
            None
        } else if let Some(row) = self.rows.iter().find(|r| Some(r.task.id) == self.selected) {
            let prompt = row.task.prompt.clone();
            Some(
                ui::group(theme)
                    .p_4()
                    .gap_3()
                    .child(ui::section_title(row.task.title.clone(), theme))
                    .child(
                        div()
                            .text_size(ui::META)
                            .text_color(muted)
                            .child(format!("{} · {}", row.project, row.task.schedule)),
                    )
                    .child(div().text_size(ui::BODY).child(prompt.clone()))
                    .child(
                        Button::new("sched-copy")
                            .ghost()
                            .small()
                            .label("Copy prompt")
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    prompt.clone(),
                                ))
                            }),
                    )
                    .into_any_element(),
            )
        } else {
            let mut upcoming: Vec<_> = self
                .rows
                .iter()
                .filter(|r| r.task.enabled)
                .filter_map(|r| Some((r.task.next_run_at?, &r.task.title)))
                .collect();
            upcoming.sort_by_key(|(at, _)| *at);
            let recent = self
                .rows
                .iter()
                .filter_map(|r| {
                    let (id, title) = r.thread.clone()?;
                    Some(
                        Button::new(SharedString::from(format!("sched-recent-{id}")))
                            .ghost()
                            .xsmall()
                            .role(gpui::accesskit::Role::Link)
                            .label(title)
                            .on_click(move |_, window, cx| {
                                crate::workspace::dispatch(Box::new(OpenThread { id }), window, cx)
                            }),
                    )
                })
                .take(5)
                .collect::<Vec<_>>();
            Some(
                ui::group(theme)
                    .p_4()
                    .gap_3()
                    .child(ui::section_title("Upcoming", theme))
                    .children(upcoming.is_empty().then(|| {
                        div()
                            .text_size(ui::META)
                            .text_color(muted)
                            .child("No upcoming runs")
                    }))
                    .children(upcoming.into_iter().take(5).map(|(at, name)| {
                        h_flex()
                            .justify_between()
                            .gap_2()
                            .text_size(ui::META)
                            .child(div().truncate().child(name.clone()))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_color(muted)
                                    .child(until(now, at)),
                            )
                    }))
                    .child(ui::section_title("Recent runs", theme))
                    .children(recent.is_empty().then(|| {
                        div()
                            .text_size(ui::META)
                            .text_color(muted)
                            .child("No runs yet")
                    }))
                    .children(recent)
                    .into_any_element(),
            )
        }
    }
}
