use super::{UsageView, ui};
use crate::ui::{Theme, h_flex, v_flex};
use gpui::{AnyElement, Hsla, div, prelude::*, px};

const CHART_H: f32 = 140.;

/// One stacked column per day of the chosen range (today on the right), each account in its own color.
pub(super) fn chart(view: &UsageView, colors: &[Hsla], theme: &Theme) -> AnyElement {
    let peak = view.peak;
    let bars =
        view.days.iter().enumerate().map(|(d, values)| {
            let total: f64 = values.iter().sum();
            let h = if peak > 0.0 { total / peak } else { 0.0 } as f32;
            v_flex()
                .id(("usage-day", d))
                .flex_1()
                .h_full()
                .justify_end()
                .child(
                    v_flex()
                        .w_full()
                        .h(gpui::relative(h))
                        .min_h(if total > 0.0 { px(2.) } else { px(0.) })
                        .rounded_t(px(2.))
                        .overflow_hidden()
                        .flex_col_reverse()
                        .children(values.iter().zip(colors).filter(|(v, _)| **v > 0.0).map(
                            |(v, c)| div().w_full().h(gpui::relative((v / total) as f32)).bg(*c),
                        )),
                )
        });
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .h(px(CHART_H))
                .gap(px(3.))
                .items_end()
                .border_b_1()
                .border_color(theme.border)
                .children(bars),
        )
        .child(
            h_flex()
                .justify_between()
                .text_size(ui::MICRO)
                .text_color(theme.muted_foreground)
                .child(format!("{} days ago", view.days.len().saturating_sub(1)))
                .child("Today"),
        )
        .into_any_element()
}
