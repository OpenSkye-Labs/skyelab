use super::{OpenThread, ScheduledPage, until};
use crate::ui::{self, Button, Theme, h_flex};
use gpui::{AnyElement, SharedString, div, prelude::*};

fn latest_runs(runs: impl IntoIterator<Item = (i64, SharedString)>) -> Vec<(i64, SharedString)> {
    let mut runs: Vec<_> = runs.into_iter().collect();
    runs.sort_unstable_by_key(|(id, _)| std::cmp::Reverse(*id));
    runs.truncate(5);
    runs
}

#[test]
fn recent_runs_take_the_newest_threads() {
    let runs = latest_runs([2, 3, 4, 5, 6, 9].map(|id| (id, SharedString::from("Run"))));
    assert_eq!(
        runs.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        [9, 6, 5, 4, 3]
    );
}

fn occurrences(row: &super::Row, now: i64, count: usize) -> impl Iterator<Item = i64> + '_ {
    let end = now.saturating_add(7 * 86_400_000);
    std::iter::successors(row.task.next_run_at, |&at| {
        super::super::next_run(&row.task.schedule, at).filter(|next| *next > at)
    })
    .take_while(move |at| *at <= end)
    .take(count)
}

pub(super) fn clock(at: i64, now: i64) -> String {
    use chrono::{Local, TimeZone as _};
    let Some(at) = Local.timestamp_millis_opt(at).single() else {
        return "—".into();
    };
    let same_day = Local
        .timestamp_millis_opt(now)
        .single()
        .is_some_and(|now| now.date_naive() == at.date_naive());
    at.format(if same_day { "%H:%M" } else { "%a %H:%M" })
        .to_string()
}

fn run_line(at: i64, now: i64, row: &super::Row, theme: &Theme) -> impl IntoElement + use<> {
    h_flex()
        .px_3()
        .py_2()
        .gap_3()
        .text_size(ui::META)
        .child(
            div()
                .w(gpui::px(84.))
                .flex_shrink_0()
                .font_family(theme.mono_font_family.clone())
                .child(clock(at, now)),
        )
        .child(
            ui::v_flex()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(row.task.title.clone()))
                .child(
                    div()
                        .truncate()
                        .text_size(ui::MICRO)
                        .text_color(theme.muted_foreground)
                        .child(row.project.clone()),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_color(theme.muted_foreground)
                .child(until(now, at)),
        )
}

impl ScheduledPage {
    pub(super) fn overview(
        &self,
        theme: &Theme,
        now: i64,
        cx: &mut gpui::Context<Self>,
    ) -> Option<AnyElement> {
        if self.rows.is_empty() {
            return None;
        }
        let muted = theme.muted_foreground;
        if let Some(row) = self.rows.iter().find(|r| Some(r.task.id) == self.selected) {
            let prompt = row.task.prompt.clone();
            let fields = [
                ("Project", row.project.to_string()),
                (
                    "Schedule",
                    row.task
                        .schedule
                        .parse::<skyelab_core::schedule::Schedule>()
                        .map_or_else(|_| row.task.schedule.clone(), |s| s.label()),
                ),
                (
                    "Runs in",
                    if row.task.worktree {
                        "New worktree"
                    } else {
                        "Local checkout"
                    }
                    .into(),
                ),
                (
                    "Permissions",
                    Self::mode_label(skyelab_agent::Mode::parse(&row.task.permission_mode))
                        .to_owned(),
                ),
                (
                    "Model",
                    row.task
                        .model
                        .clone()
                        .unwrap_or_else(|| "Agent default".into()),
                ),
            ];
            let config = ui::v_flex()
                .gap_2()
                .children(fields.into_iter().map(|(name, value)| {
                    h_flex()
                        .justify_between()
                        .gap_3()
                        .text_size(ui::META)
                        .child(div().text_color(muted).child(name))
                        .child(div().min_w_0().truncate().child(value))
                }));
            return Some(
                ui::v_flex()
                    .gap_3()
                    .child(
                        h_flex().child(
                            Button::new("sched-overview")
                                .ghost()
                                .small()
                                .label("← Overview")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.selected = None;
                                    this.deleting = None;
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(ui::SectionHeader::new(row.task.title.clone()))
                    .child(
                        ui::Card::new()
                            .child(config)
                            .child(
                                div()
                                    .p_3()
                                    .rounded(ui::RADIUS_SM)
                                    .bg(theme.background)
                                    .border_1()
                                    .border_color(theme.border)
                                    .text_size(ui::BODY)
                                    .child(prompt.clone()),
                            )
                            .child(
                                h_flex().child(
                                    Button::new("sched-copy")
                                        .ghost()
                                        .small()
                                        .label("Copy prompt")
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                                prompt.clone(),
                                            ))
                                        }),
                                ),
                            ),
                    )
                    .child(ui::SectionHeader::new("Next runs"))
                    .child(
                        ui::Card::new().flush().children(
                            occurrences(row, now, 3).map(|at| run_line(at, now, row, theme)),
                        ),
                    )
                    .into_any_element(),
            );
        }

        let mut upcoming: Vec<_> = self
            .rows
            .iter()
            .filter(|r| r.task.enabled)
            .flat_map(|row| occurrences(row, now, 6).map(move |at| (at, row)))
            .collect();
        upcoming.sort_by_key(|(at, _)| *at);
        let recent = latest_runs(self.rows.iter().filter_map(|r| r.thread.clone()));
        Some(
            ui::v_flex()
                .gap_3()
                .child(ui::SectionHeader::new("Upcoming"))
                .child(
                    ui::Card::new()
                        .flush()
                        .children(upcoming.is_empty().then(|| {
                            div()
                                .p_3()
                                .text_size(ui::META)
                                .text_color(muted)
                                .child("No upcoming runs")
                        }))
                        .children(
                            upcoming
                                .into_iter()
                                .take(6)
                                .map(|(at, row)| run_line(at, now, row, theme)),
                        ),
                )
                .child(ui::SectionHeader::new("Recent runs"))
                .child(
                    ui::Card::new()
                        .flush()
                        .children(recent.is_empty().then(|| {
                            div()
                                .p_3()
                                .text_size(ui::META)
                                .text_color(muted)
                                .child("No runs yet")
                        }))
                        .children(recent.into_iter().map(|(id, title)| {
                            let status = self
                                .rows
                                .iter()
                                .find(|r| r.thread.as_ref().is_some_and(|t| t.0 == id))
                                .and_then(|r| r.task.last_status.as_deref())
                                .map(super::capitalize);
                            h_flex()
                                .px_2()
                                .py_1()
                                .gap_2()
                                .child(
                                    Button::new(SharedString::from(format!("sched-recent-{id}")))
                                        .ghost()
                                        .xsmall()
                                        .flex_1()
                                        .justify_start()
                                        .role(gpui::accesskit::Role::Link)
                                        .label(title)
                                        .on_click(move |_, window, cx| {
                                            crate::workspace::dispatch(
                                                Box::new(OpenThread { id }),
                                                window,
                                                cx,
                                            )
                                        }),
                                )
                                .children(
                                    status.map(|s| {
                                        div().text_size(ui::MICRO).text_color(muted).child(s)
                                    }),
                                )
                        })),
                )
                .into_any_element(),
        )
    }
}
