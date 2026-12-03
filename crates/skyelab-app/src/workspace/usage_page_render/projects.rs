use super::{Metric, UsagePage, UsageView, count, ui, usd, value};
use crate::ui::{Theme, h_flex, v_flex};
use gpui::{AnyElement, Context, div, prelude::*, px};

pub(super) fn projects_table(
    view: &UsageView,
    metric: Metric,
    theme: &Theme,
    cx: &Context<UsagePage>,
) -> AnyElement {
    let head = |t: &'static str| div().w(px(96.)).flex().justify_end().child(t);
    let header = h_flex()
        .py_2()
        .px_2()
        .border_b_1()
        .border_color(theme.border)
        .text_size(ui::META)
        .text_color(theme.muted_foreground)
        .child(div().flex_1().child("Project"))
        .child(div().w(px(180.)).child("Account"))
        .child(head(match metric {
            Metric::Cost => "Cost",
            Metric::Tokens => "Tokens",
        }))
        .child(head(match metric {
            Metric::Cost => "Tokens",
            Metric::Tokens => "Cost",
        }))
        .child(head("Turns"));
    let rows: Vec<AnyElement> = view
        .projects
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let account = view
                .accounts
                .iter()
                .find(|a| a.usage.id == p.account_id)
                .map_or_else(|| p.account_id.clone(), |a| a.usage.label.clone());
            let cell = |t: String| div().w(px(96.)).flex().justify_end().child(t);
            let other = match metric {
                Metric::Cost => count(p.spend.tokens()),
                Metric::Tokens => usd(p.spend.cost_usd),
            };
            h_flex()
                .id(("usage-project", i))
                .py_2()
                .px_2()
                .border_b_1()
                .border_color(theme.border.opacity(0.5))
                .text_size(ui::BODY)
                .text_color(theme.muted_foreground)
                .hover(|el| el.bg(theme.muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(theme.foreground)
                        .child(p.project.clone()),
                )
                .child(
                    h_flex()
                        .w(px(180.))
                        .gap_2()
                        .child(ui::StatusDot::new(ui::account_color_in(cx, &p.account_id)))
                        .child(div().truncate().child(account)),
                )
                .child(cell(value(metric, &p.spend)).text_color(theme.foreground))
                .child(cell(other))
                .child(cell(p.spend.turns.to_string()))
                .into_any_element()
        })
        .collect();
    let body = if rows.is_empty() {
        vec![
            div()
                .py_6()
                .flex()
                .justify_center()
                .text_size(ui::BODY)
                .text_color(theme.muted_foreground)
                .child("No turns in this range")
                .into_any_element(),
        ]
    } else {
        rows
    };
    v_flex().child(header).children(body).into_any_element()
}
