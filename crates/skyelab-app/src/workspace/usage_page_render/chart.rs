use super::{Metric, UsagePage, count, ui, usd};
use crate::ui::{Theme, h_flex, v_flex};
use chrono::{Duration, Local};
use gpui::{AnyElement, Context, FontWeight, Hsla, div, prelude::*, px};

fn scale(peak: f64) -> f64 {
    let step = if peak > 0. { peak / 3. } else { 1. };
    let unit = 10_f64.powf(step.log10().floor());
    [1., 2., 5., 10.]
        .into_iter()
        .find(|n| step <= n * unit)
        .unwrap_or(10.)
        * unit
}

fn format_value(value: f64, metric: Metric) -> String {
    match metric {
        Metric::Cost => usd(value),
        Metric::Tokens => count(value.round() as u64),
    }
}

pub(super) fn chart(
    page: &UsagePage,
    colors: &[Hsla],
    metric: Metric,
    narrow: bool,
    theme: &Theme,
    cx: &Context<UsagePage>,
) -> AnyElement {
    let view = &page.view;
    let step = scale(view.peak);
    let plot_h = px(if narrow { 180. } else { 200. });
    let days = view.days.len();
    let today = Local::now().date_naive();
    let date = |d: usize| today - Duration::days((days - 1 - d) as i64);
    let bars = view.days.iter().enumerate().map(|(d, values)| {
        let total: f64 = values.iter().sum();
        let positive = values.iter().filter(|&&v| v > 0.).count();
        let height = plot_h * ((total / (3. * step)) as f32);
        let inner = (height - px(positive.saturating_sub(1) as f32)).max(px(0.));
        let fill = v_flex()
            .w_full()
            .max_w(px(if days == 7 { 44. } else { 26. }))
            .h(height)
            .gap(px(1.))
            .rounded_t(ui::RADIUS_SM)
            .overflow_hidden()
            .flex_col_reverse()
            .children(
                values
                    .iter()
                    .zip(colors)
                    .filter(|(v, _)| **v > 0.)
                    .map(|(v, c)| {
                        div()
                            .w_full()
                            .h(inner * (v / total) as f32)
                            .flex_shrink_0()
                            .bg(*c)
                    }),
            );
        v_flex()
            .id(("usage-day", d))
            .flex_1()
            .min_w_0()
            .h_full()
            .justify_end()
            .items_center()
            .hover(|el| el.bg(theme.foreground.opacity(0.04)))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.hovered_day = Some(d);
                } else if this.hovered_day == Some(d) {
                    this.hovered_day = None;
                } else {
                    return;
                }
                cx.notify();
            }))
            .child(fill)
    });
    let tooltip = page.hovered_day.and_then(|d| {
        let values = view.days.get(d)?;
        let total = values.iter().sum();
        let position = (d as f32 + 0.5) / days as f32;
        let card = ui::Card::new()
            .raised()
            .w(px(200.))
            .p_3()
            .gap_2()
            .child(
                h_flex()
                    .justify_between()
                    .gap_3()
                    .font_weight(FontWeight::MEDIUM)
                    .child(date(d).format("%a, %b %-d").to_string())
                    .child(format_value(total, metric)),
            )
            .children(
                values
                    .iter()
                    .zip(&view.accounts)
                    .zip(colors)
                    .filter(|((v, _), _)| **v > 0.)
                    .map(|((v, account), color)| {
                        h_flex()
                            .gap_2()
                            .text_size(ui::META)
                            .child(ui::StatusDot::new(*color))
                            .child(div().flex_1().truncate().child(account.usage.label.clone()))
                            .child(
                                div()
                                    .font_family(theme.mono_font_family.clone())
                                    .child(format_value(*v, metric)),
                            )
                    }),
            )
            .children((total == 0.).then(|| div().text_size(ui::META).child("No usage")));
        Some(
            div()
                .absolute()
                .top_2()
                .when(position < 0.5, |el| {
                    el.left(gpui::relative(position)).ml_3()
                })
                .when(position >= 0.5, |el| {
                    el.right(gpui::relative(1. - position)).mr_3()
                })
                .child(card),
        )
    });
    let gap = if days == 7 { px(8.) } else { px(2.) };
    let grid = v_flex()
        .absolute()
        .inset_0()
        .justify_between()
        .children((0..4).map(|line| {
            div()
                .h(px(1.))
                .w_full()
                .bg(theme.border.opacity(if line == 3 { 1. } else { 0.6 }))
        }));
    let ticks = v_flex()
        .w(px(52.))
        .flex_shrink_0()
        .h(plot_h)
        .justify_between()
        .items_end()
        .pr_2()
        .text_size(ui::MICRO)
        .text_color(theme.muted_foreground)
        .children(
            (0..4)
                .rev()
                .map(|tick| div().child(format_value(tick as f64 * step, metric))),
        );
    let dates = h_flex().items_start().gap(gap).children((0..days).map(|d| {
        let last = d + 1 == days;
        let label = if last {
            "Today".into()
        } else if days == 7 {
            date(d).format("%a").to_string()
        } else if [0, 7, 14, 22].contains(&d) {
            date(d).format("%b %-d").to_string()
        } else {
            String::new()
        };
        div()
            .flex_1()
            .min_w_0()
            .text_center()
            .whitespace_nowrap()
            .when(last, |el| {
                el.text_color(theme.foreground)
                    .font_weight(FontWeight::MEDIUM)
            })
            .child(label)
    }));
    v_flex()
        .gap_2()
        .child(
            h_flex().items_start().child(ticks).child(
                div()
                    .relative()
                    .flex_1()
                    .h(plot_h)
                    .child(grid)
                    .child(h_flex().relative().size_full().gap(gap).children(bars))
                    .children(tooltip),
            ),
        )
        .child(
            div()
                .pl(px(52.))
                .text_size(ui::MICRO)
                .text_color(theme.muted_foreground)
                .child(dates),
        )
        .into_any_element()
}
