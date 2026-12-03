//! Usage dialog and account summary cards.

mod chart;
mod projects;

use super::details_panel::{limit_text, usage_bar};
use super::timeline_text::count;
use super::usage_page::{Metric, UsagePage, UsageView};
use crate::ui;
use crate::ui::{A11yScrollArea as _, Button, FocusTrapExt as _, SkyeIcon, TestSupportExt as _};
use crate::ui::{ActiveTheme as _, Theme};
use crate::ui::{h_flex, v_flex};
use chart::chart;
use gpui::{
    AnyElement, Context, Focusable as _, FontWeight, Hsla, IntoElement, Render, SharedString,
    Window, div, prelude::*, px,
};
use projects::projects_table;
use skyelab_store::usage::{Range, Spend};

pub(super) fn usd(v: f64) -> String {
    if v > 0.0 && v < 0.01 {
        "<$0.01".into()
    } else {
        format!("${v:.2}")
    }
}

fn value(metric: Metric, s: &Spend) -> String {
    match metric {
        Metric::Cost => usd(s.cost_usd),
        Metric::Tokens => count(s.tokens()),
    }
}

fn turns(n: u64) -> String {
    match n {
        1 => "1 turn".into(),
        n => format!("{n} turns"),
    }
}

/// A segmented toggle (T3's `ToggleGroup variant="segmented"`): thin typed adapter over [`ui::SegmentedControl`].
pub(super) fn segments<T: Copy + PartialEq + 'static, V: 'static>(
    id: &'static str,
    aria_label: &'static str,
    items: &[(T, &'static str)],
    on: T,
    pick: impl Fn(&mut V, T, &mut Context<V>) + Copy + 'static,
    cx: &mut Context<V>,
) -> AnyElement {
    let values: Vec<T> = items.iter().map(|&(v, _)| v).collect();
    let selected = values.iter().position(|&v| v == on);
    ui::SegmentedControl::new(id)
        .accessibility_label(aria_label)
        .items(items.iter().map(|&(_, label)| label))
        .selected(selected)
        .on_click(cx.listener(move |this, &ix: &usize, _, cx| {
            if let Some(&v) = values.get(ix) {
                pick(this, v, cx);
            }
        }))
        .into_any_element()
}

fn section_title(text: impl Into<SharedString>, theme: &Theme) -> gpui::Div {
    div()
        .text_size(ui::BODY)
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.foreground)
        .child(text.into())
}

/// One account: its color, name and provider; its value for the range and share; its limit readings.
fn account_line(
    line: &super::usage_page::AccountLine,
    metric: Metric,
    now: i64,
    theme: &Theme,
    color: Hsla,
) -> AnyElement {
    let a = &line.usage;
    let limit = limit_text(a.limited, a.limited_ms, now);
    let no_reading = a.windows.is_empty() && limit.is_none();
    let other = match metric {
        Metric::Cost => format!("{} tokens", count(line.spend.tokens())),
        Metric::Tokens => usd(line.spend.cost_usd),
    };
    v_flex()
        .id(SharedString::from(format!("usage-account-{}", a.id)))
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(div().size_2().flex_shrink_0().rounded_full().bg(color))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1p5()
                        .items_baseline()
                        .text_size(ui::BODY)
                        .child(div().truncate().child(a.label.clone()))
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(ui::MICRO)
                                .text_color(theme.muted_foreground)
                                .child(format!(
                                    "{} · {}",
                                    a.provider.label(),
                                    turns(line.spend.turns)
                                )),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(ui::BODY)
                        .font_weight(FontWeight::MEDIUM)
                        .child(value(metric, &line.spend)),
                ),
        )
        .child(
            div()
                .h(px(4.))
                .w_full()
                .rounded_full()
                .bg(theme.foreground.opacity(0.08))
                .child(
                    div()
                        .h_full()
                        .rounded_full()
                        .bg(color)
                        .w(gpui::relative(line.share.clamp(0., 1.) as f32)),
                ),
        )
        .child(
            div()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(format!(
                    "{:.0}% of {} · {other}",
                    line.share * 100.,
                    match metric {
                        Metric::Cost => "cost",
                        Metric::Tokens => "tokens",
                    }
                )),
        )
        .children(limit.map(|t| {
            div()
                .text_size(ui::META)
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui::ink(theme, theme.warning))
                .child(t)
        }))
        .when(!a.windows.is_empty(), |el| {
            el.child(
                h_flex()
                    .flex_wrap()
                    .gap_x_3()
                    .gap_y_1()
                    .text_size(ui::META)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.foreground.opacity(0.8))
                    .children(a.windows.iter().map(|w| usage_bar(w, now, theme))),
            )
        })
        .children(a.refresh_error.as_ref().map(|e| {
            div()
                .id(SharedString::from(format!("usage-refresh-error-{}", a.id)))
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(format!("Couldn't refresh limits: {e}"))
        }))
        .when(no_reading, |el| {
            el.child(
                div()
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child("No limit reading yet"),
            )
        })
        .into_any_element()
}

/// The first read's status: a spinner and the accounts it reads (each account's limits can take seconds).
fn reading(accounts: &[gpui::SharedString], theme: &Theme) -> impl IntoElement {
    let text = if accounts.is_empty() {
        "Reading usage…".to_owned()
    } else {
        format!("Reading usage for {}…", accounts.join(", "))
    };
    h_flex()
        .id("usage-reading")
        .role(gpui::accesskit::Role::Status)
        .aria_label(text.clone())
        .gap_2()
        .px_2()
        .text_size(ui::BODY)
        .text_color(theme.muted_foreground)
        .child(
            div()
                .debug_selector(|| "usage-reading-spinner".into())
                .child(ui::Spinner::new().size(gpui::rems(0.875))),
        )
        .child(text)
        .test_support()
}

impl Render for UsagePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("UsagePage");
        let (range, metric) = (self.range, self.metric);
        let toggles = h_flex()
            .pl_1()
            .gap_2()
            .child(segments(
                "usage-range",
                "Usage time range",
                &Range::ALL.map(|r| (r, r.label())),
                range,
                |this, r, cx| this.set_range(r, cx),
                cx,
            ))
            .child(segments(
                "usage-metric",
                "Usage metric",
                &[(Metric::Cost, "Cost"), (Metric::Tokens, "Tokens")],
                metric,
                |this, m, cx| this.set_metric(m, cx),
                cx,
            ));
        let theme = cx.theme();
        let colors: Vec<Hsla> = self
            .view
            .accounts
            .iter()
            .map(|a| ui::account_color_in(cx, &a.usage.id))
            .collect();
        let now = ui::now_ms();
        let account = self
            .account
            .as_ref()
            .and_then(|_| self.view.accounts.first())
            .map(|a| {
                Button::new("usage-clear-account")
                    .ghost()
                    .small()
                    .icon(SkyeIcon::Close)
                    .label(a.usage.label.clone())
                    .accessibility_label(format!("Clear {} account filter", a.usage.label))
                    .on_click(cx.listener(|this, _, _, cx| this.set_account(None, cx)))
            });
        let header = ui::header(theme)
            .child(
                div()
                    .id("usage-title")
                    .flex_1()
                    .font_weight(FontWeight::MEDIUM)
                    .child("Usage"),
            )
            .children(account)
            .child(toggles)
            .child(
                Button::new("usage-refresh")
                    .ghost()
                    .small()
                    .icon(SkyeIcon::RefreshCw)
                    .tooltip("Refresh usage")
                    .on_click(|_, window, cx| {
                        super::dispatch(Box::new(super::OpenUsage), window, cx)
                    }),
            )
            .child(
                Button::new("close-utility")
                    .ghost()
                    .small()
                    .icon(SkyeIcon::Close)
                    .accessibility_label("Close Usage")
                    .tooltip("Close (Esc)")
                    .on_click(|_, window, cx| {
                        crate::workspace::dispatch(
                            Box::new(crate::workspace::CloseUtility),
                            window,
                            cx,
                        )
                    }),
            );
        let focus = self.focus_handle(cx);
        let shell = v_flex()
            .id("usage-page")
            .key_context("WorkspaceUtility")
            .role(gpui::accesskit::Role::Dialog)
            .aria_label("Usage")
            .size_full()
            .bg(theme.background)
            .child(header);
        let scroll = div()
            .id("usage-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .a11y_scroll_area();
        let content = v_flex()
            .max_w(px(1120.))
            .w_full()
            .mx_auto()
            .px_6()
            .py_6()
            .gap_6();
        let Some(_) = &self.data else {
            let status = if self.loading {
                reading(&self.reading, cx.theme()).into_any_element()
            } else {
                ui::EmptyState::new("Usage couldn't be read")
                    .hint("It reads again when you reopen Usage.")
                    .into_any_element()
            };
            return shell
                .child(scroll.child(content.child(status)))
                .modal_trap("usage-trap", &focus)
                .into_any_element();
        };
        let view = &self.view;
        if view.accounts.is_empty() {
            return shell
                .child(
                    scroll.child(
                        content
                            .child(
                                ui::EmptyState::new("No accounts configured")
                                    .hint("Add an account to compare usage and rate limits.")
                                    .page(),
                            )
                            .child(
                                Button::new("usage-manage-accounts")
                                    .label("Manage accounts")
                                    .on_click(|_, window, cx| {
                                        super::dispatch(
                                            Box::new(super::OpenSettingsSection {
                                                section: crate::settings::Section::Accounts,
                                            }),
                                            window,
                                            cx,
                                        )
                                    }),
                            ),
                    ),
                )
                .modal_trap("usage-trap", &focus)
                .into_any_element();
        }
        let average = match metric {
            Metric::Cost => usd(view.total.cost_usd / range.days() as f64),
            Metric::Tokens => count(view.total.tokens() / range.days() as u64),
        };
        let left = v_flex()
            .w(px(300.))
            .flex_shrink_0()
            .gap_5()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().child(format!(
                        "Total {} · {}",
                        if metric == Metric::Cost {
                            "cost"
                        } else {
                            "tokens"
                        },
                        range.label()
                    )))
                    .child(
                        div()
                            .id("usage-total")
                            .text_size(ui::DISPLAY)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(value(metric, &view.total)),
                    )
                    .child(
                        div()
                            .text_size(ui::META)
                            .text_color(theme.muted_foreground)
                            .child(format!(
                                "{} · {} · {}",
                                range.label(),
                                turns(view.total.turns),
                                match metric {
                                    Metric::Cost => "as the agents reported it",
                                    Metric::Tokens => "input and output",
                                }
                            )),
                    ),
            )
            .child(
                div()
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child(format!("Daily average · {average}")),
            )
            .child(
                div()
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "{} input · {} output",
                        count(view.total.input),
                        count(view.total.output)
                    )),
            );
        let right = v_flex()
            .flex_1()
            .min_w(px(280.))
            .gap_3()
            .child(section_title(
                format!(
                    "Daily {} · {} days",
                    match metric {
                        Metric::Cost => "cost",
                        Metric::Tokens => "tokens",
                    },
                    super::usage_page::chart_days(range)
                ),
                theme,
            ))
            .child(
                h_flex().gap_3().flex_wrap().children(
                    view.accounts
                        .iter()
                        .zip(&colors)
                        .filter(|(account, _)| account.share > 0.0)
                        .map(|(account, color)| {
                            h_flex()
                                .gap_1p5()
                                .text_size(ui::MICRO)
                                .text_color(theme.muted_foreground)
                                .child(ui::StatusDot::new(*color))
                                .child(account.usage.label.clone())
                        }),
                ),
            )
            .child(chart(view, &colors, theme));
        let projects = v_flex()
            .gap_3()
            .child(section_title(
                format!("Projects · {}", range.label()),
                theme,
            ))
            .child(projects_table(view, metric, theme, cx));
        let accounts =
            v_flex()
                .gap_3()
                .child(section_title("Accounts & limits", theme))
                .child(h_flex().gap_3().flex_wrap().children(
                    view.accounts.iter().zip(&colors).map(|(a, c)| {
                        ui::group(theme)
                            .flex_1()
                            .min_w(px(360.))
                            .p_4()
                            .child(account_line(a, metric, now, theme, *c))
                            .children(self.account.is_none().then(|| {
                                let id = a.usage.id.clone();
                                Button::new(SharedString::from(format!("usage-filter-{id}")))
                                    .ghost()
                                    .xsmall()
                                    .label("View account")
                                    .accessibility_label(format!(
                                        "View usage for {}",
                                        a.usage.label
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_account(Some(id.clone()), cx);
                                    }))
                            }))
                    }),
                ));
        shell
            .child(
                scroll.child(
                    content
                        .child(
                            ui::group(theme).p_5().child(
                                h_flex()
                                    .gap_6()
                                    .items_start()
                                    .flex_wrap()
                                    .child(left)
                                    .child(right),
                            ),
                        )
                        .child(accounts)
                        .child(projects),
                ),
            )
            .modal_trap("usage-trap", &focus)
            .into_any_element()
    }
}
