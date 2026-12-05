//! Usage dialog and account summary cards.

mod accounts;
#[cfg(all(test, unix))] // polish_290_test is unix-only
pub(super) use accounts::shows_no_reading;
mod chart;
mod machines;
pub(crate) use machines::{provider, short_host};
mod projects;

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

pub(super) fn value(metric: Metric, s: &Spend) -> String {
    match metric {
        Metric::Cost => usd(s.cost_usd),
        Metric::Tokens => count(s.tokens()),
    }
}

fn account_count(n: usize) -> String {
    match n {
        1 => "1 account".into(),
        n => format!("{n} accounts"),
    }
}

#[test]
fn one_account_is_singular() {
    assert_eq!(account_count(1), "1 account");
    assert_eq!(account_count(0), "0 accounts");
    assert_eq!(account_count(2), "2 accounts");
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

fn legend_account(view: &UsageView, index: usize) -> bool {
    view.days
        .iter()
        .any(|day| day.get(index).is_some_and(|v| *v > 0.0))
}

#[test]
fn today_legend_includes_accounts_from_earlier_bars() {
    let account = super::usage_page::AccountLine {
        usage: super::details_panel::AccountUsage {
            id: "work".into(),
            label: "Work".into(),
            provider: Default::default(),
            windows: vec![],
            limited: None,
            limited_ms: None,
            refresh_error: None,
        },
        spend: Spend::default(),
        share: 0.,
    };
    let view = UsageView {
        accounts: vec![account],
        days: vec![vec![1.], vec![0.]],
        ..Default::default()
    };
    assert!(legend_account(&view, 0));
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
        let account = self
            .account
            .as_ref()
            .and_then(|_| self.view.accounts.first())
            .map(|a| {
                Button::new("usage-clear-account")
                    .ghost()
                    .small()
                    .icon(SkyeIcon::Close)
                    .bg(theme.secondary)
                    .label(a.usage.label.clone())
                    .child(ui::StatusDot::new(ui::account_color_in(cx, &a.usage.id)))
                    .accessibility_label(format!("Clear {} account filter", a.usage.label))
                    .on_click(cx.listener(|this, _, _, cx| this.set_account(None, cx)))
            });
        let header = ui::header(theme)
            .child(
                div()
                    .id("usage-title")
                    .font_weight(FontWeight::MEDIUM)
                    .child("Usage"),
            )
            .children(account)
            .child(div().flex_1())
            .child(toggles)
            .child(
                Button::new("usage-refresh")
                    .ghost()
                    .small()
                    .icon(SkyeIcon::RefreshCw)
                    .loading(self.loading)
                    .tooltip("Refresh usage and limits")
                    .on_click(|_, window, cx| {
                        super::dispatch(Box::new(super::OpenUsage), window, cx)
                    }),
            )
            .child(div().h(px(20.)).child(ui::Divider::vertical()))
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
        let view = cx.entity();
        shell
            .child(
                ui::by_width(move |width, window, cx| {
                    view.update(cx, |this, cx| this.body(width, window, cx))
                })
                .flex_1()
                .min_h_0()
                .w_full(),
            )
            .modal_trap("usage-trap", &focus)
    }
}

impl UsagePage {
    fn body(&self, width: gpui::Pixels, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let view = &self.view;
        let (metric, range) = (self.metric, self.range);
        let content = v_flex().w_full().px_6().py_6().gap_5();
        let scroll = |body: AnyElement| {
            ui::edge_fade::with_vertical_fades(
                div()
                    .id("usage-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .a11y_scroll_area()
                    .track_scroll(&self.scroll)
                    .child(body),
                &self.scroll,
                theme.background,
                "usage-scroll",
                window,
            )
            .size_full()
            .into_any_element()
        };
        if self.data.is_none() {
            if self.loading {
                let skeleton = |height| {
                    div()
                        .flex_1()
                        .h(px(height))
                        .rounded(ui::RADIUS_LG)
                        .bg(theme.foreground.opacity(0.06))
                };
                return scroll(
                    content
                        .child(reading(&self.reading, &theme))
                        .child(h_flex().child(skeleton(252.)))
                        .child(h_flex().gap_3().child(skeleton(136.)).child(skeleton(136.)))
                        .into_any_element(),
                );
            }
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    ui::EmptyState::new("Usage couldn't be read")
                        .hint("Use Refresh to try again.")
                        .page(),
                )
                .into_any_element();
        }
        if view.accounts.is_empty() {
            // Other machines' accounts still show when this one has none.
            if let Some(machines) = self.machines(cx) {
                return scroll(content.child(machines).into_any_element());
            }
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    v_flex()
                        .max_w(px(400.))
                        .items_center()
                        .gap_4()
                        .child(
                            ui::EmptyState::new("No accounts configured")
                                .hint("Add an account to compare usage and rate limits.")
                                .page(),
                        )
                        .child(
                            Button::new("usage-manage-accounts")
                                .primary()
                                .small()
                                .label("Open Accounts settings")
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
                )
                .into_any_element();
        }
        let mut colors: Vec<Hsla> = view
            .accounts
            .iter()
            .map(|a| ui::account_color_in(cx, &a.usage.id))
            .collect();
        // Other machines' spend: one muted part on top of each day.
        colors.push(cx.theme().muted_foreground);
        let average = match metric {
            Metric::Cost => usd(view.total.cost_usd / range.days() as f64),
            Metric::Tokens => count(view.total.tokens() / range.days() as u64),
        };
        let muted = theme.muted_foreground;
        let pair = |label: &'static str, text: String| {
            h_flex()
                .justify_between()
                .gap_2()
                .text_size(ui::META)
                .child(div().text_color(muted).child(label))
                .child(
                    div()
                        .font_family(theme.mono_font_family.clone())
                        .child(text),
                )
        };
        let narrow = width < px(850.);
        let summary = v_flex()
            .gap_3()
            .flex_shrink_0()
            .when(!narrow, |el| el.w(px(250.)))
            .child(
                div()
                    .text_size(ui::BODY)
                    .font_weight(FontWeight::MEDIUM)
                    .child(format!(
                        "Total {} · {}{}",
                        if metric == Metric::Cost {
                            "cost"
                        } else {
                            "tokens"
                        },
                        range.label(),
                        match view.machines {
                            0 => String::new(),
                            1 => " · with 1 other machine".into(),
                            n => format!(" · with {n} other machines"),
                        }
                    )),
            )
            .child(
                div()
                    .id("usage-total")
                    .text_size(ui::DISPLAY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(value(metric, &view.total)),
            )
            .child(div().text_size(ui::META).text_color(muted).child(format!(
                "{} · {}",
                if metric == Metric::Cost {
                    format!("{} tokens", count(view.total.tokens()))
                } else {
                    usd(view.total.cost_usd)
                },
                turns(view.total.turns)
            )))
            .child(
                v_flex()
                    .gap_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .pt_3()
                    .child(pair("Daily avg", average))
                    .child(pair(
                        "In / Out",
                        format!("{} / {}", count(view.total.input), count(view.total.output)),
                    ))
                    // Other machines send one token count a day, with no in/out split.
                    .when(view.total.unsplit > 0, |el| {
                        el.child(pair(
                            "Other machines",
                            format!("{} tokens", count(view.total.unsplit)),
                        ))
                    }),
            );
        let legend = h_flex().flex_wrap().justify_end().gap_1().children(
            view.accounts
                .iter()
                .zip(&colors)
                .enumerate()
                .filter(|(i, _)| legend_account(view, *i))
                .map(|(_, (a, color))| {
                    let id = a.usage.id.clone();
                    Button::new(SharedString::from(format!("usage-legend-{id}")))
                        .ghost()
                        .xsmall()
                        .label(a.usage.label.clone())
                        .child(ui::StatusDot::new(*color))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let next =
                                (this.account.as_deref() != Some(id.as_str())).then(|| id.clone());
                            this.set_account(next, cx);
                        }))
                }),
        );
        let trend = v_flex()
            .flex_1()
            .min_w_0()
            .gap_3()
            .child(
                h_flex()
                    .justify_between()
                    .gap_3()
                    .flex_wrap()
                    .child(div().font_weight(FontWeight::MEDIUM).child(format!(
                        "Daily {} · {} days",
                        if metric == Metric::Cost {
                            "cost"
                        } else {
                            "tokens"
                        },
                        super::usage_page::chart_days(range)
                    )))
                    .child(legend),
            )
            .child(chart(self, &colors, metric, narrow, &theme, cx));
        let overview = if narrow {
            v_flex()
                .gap_4()
                .child(summary)
                .child(ui::Divider::horizontal())
                .child(trend)
                .into_any_element()
        } else {
            h_flex()
                .items_start()
                .gap_5()
                .child(summary)
                .child(div().h(px(235.)).child(ui::Divider::vertical()))
                .child(trend)
                .into_any_element()
        };
        let projects = projects_table(view, metric, &theme, cx, width >= px(920.));
        let project_count = view.projects.len();
        let accounts = self.accounts(&colors, width, cx);
        scroll(
            content
                .child(ui::group(&theme).p_5().child(overview))
                .child(accounts)
                .children(self.machines(cx))
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            ui::SectionHeader::new(format!("Projects · {}", range.label()))
                                .trailing(project_count.to_string()),
                        )
                        .child(projects),
                )
                .into_any_element(),
        )
    }
}
