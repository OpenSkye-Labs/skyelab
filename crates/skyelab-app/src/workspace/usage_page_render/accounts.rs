use super::{Metric, UsagePage, count, ui, usd, value};
use crate::ui::{ActiveTheme as _, Button, Theme, h_flex, v_flex};
use crate::workspace::details_panel::{AccountUsage, UsageWindow, limit_text, usage_color};
use crate::workspace::login_status::{LoginStatus, Status};
use crate::workspace::usage_page::AccountLine;
use gpui::{AnyElement, Context, FontWeight, Hsla, IntoElement, SharedString, div, prelude::*, px};

pub(super) fn limit(w: &UsageWindow, now: i64, compact: bool, theme: &Theme) -> AnyElement {
    let reset = w.is_reset(now / 1000);
    let ratio = if reset { 0. } else { w.used.clamp(0., 1.) };
    let tone = if reset {
        theme.muted_foreground
    } else {
        usage_color(w.used, theme)
    };
    let pct = if reset {
        "reset".into()
    } else {
        format!("{:.0}%", w.used * 100.)
    };
    let text = if compact {
        pct
    } else {
        match w.resets_at {
            Some(at) if !reset => format!(
                "{pct} · in {}",
                crate::workspace::timeline_text::wait(at - now / 1000)
            ),
            Some(_) => pct,
            None => format!("{pct} · {}", ui::ago(now, w.at_ms)),
        }
    };
    h_flex()
        .gap_2()
        .text_size(ui::META)
        .child(
            div()
                .when(!compact, |e| e.w(px(48.)))
                .text_color(theme.muted_foreground)
                .child(w.label),
        )
        .child(
            div()
                .when(compact, |e| e.w(px(48.)))
                .when(!compact, |e| e.flex_1())
                .h(px(6.))
                .rounded_full()
                .bg(theme.foreground.opacity(0.12))
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(ratio))
                        .rounded_full()
                        .bg(tone),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_right()
                .font_family(theme.mono_font_family.clone())
                .text_color(ui::ink(theme, tone))
                .child(text),
        )
        .into_any_element()
}

/// Whether a card says "No limit reading yet": not when its "Not signed in" line already says why, and (full cards)
/// not when a Limited or a failed poll fills the place.
pub(in crate::workspace) fn shows_no_reading(
    a: &AccountUsage,
    signed_out: bool,
    compact: bool,
) -> bool {
    a.windows.is_empty()
        && !signed_out
        && (compact || (a.limited.is_none() && a.refresh_error.is_none()))
}

impl UsagePage {
    fn account_card(
        &self,
        row: &AccountLine,
        color: Hsla,
        now: i64,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let a = &row.usage;
        let login = LoginStatus::shared(cx);
        let signed_out = self
            .configured
            .iter()
            .find(|cfg| cfg.id == a.id)
            .is_some_and(|cfg| Status::signed_out(login.read(cx).get(cfg)));
        let theme = cx.theme();
        let selected = self.account.as_deref() == Some(a.id.as_str());
        let name = h_flex()
            .gap_2()
            .min_w_0()
            .child(ui::StatusDot::new(color))
            .child(ui::provider_logo(
                a.provider,
                px(if compact { 14. } else { 16. }),
                cx,
            ))
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(a.label.clone()),
            )
            .children((!compact && !a.provider.named_in(&a.label)).then(|| {
                div()
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child(a.provider.label())
            }))
            .children(selected.then(|| ui::Pill::new("Filtered").color(color)));
        let limits = a.windows.iter().map(|w| limit(w, now, compact, theme));
        let limited = limit_text(a.limited, a.limited_ms, now)
            .map(|state| div().text_color(ui::ink(theme, theme.danger)).child(state));
        let card_content = if compact {
            h_flex()
                .w_full()
                .gap_3()
                .min_h(px(24.))
                .text_size(ui::META)
                .child(div().w(px(156.)).flex_shrink_0().child(name))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_3()
                        .flex_wrap()
                        .children(limits)
                        .children(shows_no_reading(a, signed_out, true).then(|| {
                            div()
                                .text_color(theme.muted_foreground)
                                .child("No limit reading yet")
                        })),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_color(theme.muted_foreground)
                        .child(super::turns(row.spend.turns)),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(theme.mono_font_family.clone())
                        .child(usd(row.spend.cost_usd)),
                )
                .into_any_element()
        } else {
            let metric = self.metric;
            let secondary = match metric {
                Metric::Cost => format!("{} tokens", count(row.spend.tokens())),
                Metric::Tokens => usd(row.spend.cost_usd),
            };
            v_flex()
                .w_full()
                .gap_2()
                .child(
                    h_flex().justify_between().gap_2().child(name).child(
                        div()
                            .flex_shrink_0()
                            .text_size(ui::SECTION)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(value(metric, &row.spend)),
                    ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(4.))
                        .rounded_full()
                        .bg(theme.foreground.opacity(0.09))
                        .child(
                            div()
                                .h_full()
                                .w(gpui::relative(row.share.clamp(0., 1.) as f32))
                                .rounded_full()
                                .bg(color),
                        ),
                )
                .child(
                    div()
                        .text_size(ui::META)
                        .text_color(theme.muted_foreground)
                        .child(format!(
                            "{:.0}% of {} · {} · {secondary}",
                            row.share * 100.,
                            if metric == Metric::Cost {
                                "cost"
                            } else {
                                "tokens"
                            },
                            super::turns(row.spend.turns)
                        )),
                )
                .child(
                    v_flex()
                        .gap_1p5()
                        .border_t_1()
                        .border_color(theme.border)
                        .pt_2p5()
                        .children(limited)
                        .children(limits)
                        .children(a.refresh_error.clone().map(|e| {
                            div()
                                .text_size(ui::META)
                                .text_color(ui::ink(theme, theme.warning))
                                .child(e)
                        }))
                        .children(shows_no_reading(a, signed_out, false).then(|| {
                            div()
                                .text_size(ui::META)
                                .text_color(theme.muted_foreground)
                                .child("No limit reading yet")
                        })),
                )
                .into_any_element()
        };

        let id = a.id.clone();
        let input = theme.input;
        let selected_bg = if theme.is_dark() {
            theme.accent
        } else {
            theme.popover
        };
        let border = if selected {
            color.opacity(0.65)
        } else if compact {
            theme.muted
        } else {
            theme.border
        };
        let button = Button::new(SharedString::from(format!("usage-filter-{id}")))
            .ghost()
            .w_full()
            .h_auto()
            .px_4()
            .py_2()
            .when(!compact, |b| b.py_4().rounded(ui::RADIUS_LG))
            .border_color(border)
            .bg(if selected { selected_bg } else { theme.muted })
            .group_hover("usage-account-card", move |b| b.border_color(input))
            .selected(selected)
            .accessibility_selected(selected)
            .accessibility_label(format!("{} usage", a.label))
            .child(card_content)
            .on_click(cx.listener(move |this, _, _, cx| {
                let next = (this.account.as_deref() != Some(id.as_str())).then(|| id.clone());
                this.set_account(next, cx);
            }));
        let sign_in = signed_out.then(|| {
            let id = a.id.clone();
            h_flex()
                .px_4()
                .pb_2()
                .gap_2()
                .text_size(ui::META)
                .child("Not signed in")
                .child(
                    Button::new(SharedString::from(format!("usage-signin-{id}")))
                        .ghost()
                        .xsmall()
                        .label("Sign in")
                        .accessibility_label(format!("Sign in to {}", a.label))
                        .on_click(move |_, window, cx| {
                            crate::workspace::dispatch(
                                Box::new(crate::workspace::LogInAccount { id: id.clone() }),
                                window,
                                cx,
                            )
                        }),
                )
        });
        v_flex()
            .group("usage-account-card")
            .flex_1()
            .min_w_0()
            .child(button)
            .children(sign_in)
            .into_any_element()
    }

    pub(super) fn accounts(
        &self,
        colors: &[Hsla],
        width: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = ui::now_ms();
        let (promoted, quiet): (Vec<_>, Vec<_>) =
            self.view.accounts.iter().zip(colors).partition(|(row, _)| {
                row.spend.turns > 0
                    || self.view.accounts.len() == 1
                    || limit_text(row.usage.limited, row.usage.limited_ms, now).is_some()
                    || row
                        .usage
                        .windows
                        .iter()
                        .any(|w| !w.is_reset(now / 1000) && w.used >= 0.75)
            });
        let cols = if width >= px(720.) { 2 } else { 1 };
        let mut cards = v_flex().gap_3();
        for row in promoted.chunks(cols) {
            let mut line = h_flex().gap_3().items_start();
            for (account, color) in row {
                line = line.child(self.account_card(account, **color, now, false, cx));
            }
            if cols == 2 && row.len() == 1 && promoted.len() > 1 {
                line = line.child(div().flex_1().min_w_0());
            }
            cards = cards.child(line);
        }
        let quiet = (!quiet.is_empty()).then(|| {
            let mut group = ui::Card::new().flush();
            for (i, (account, color)) in quiet.into_iter().enumerate() {
                group = group.child(
                    div()
                        .when(i != 0, |el| el.border_t_1().border_color(cx.theme().border))
                        .child(self.account_card(account, *color, now, true, cx)),
                );
            }
            group
        });
        v_flex()
            .gap_2()
            .child(
                ui::SectionHeader::new("Accounts & limits")
                    .trailing(super::account_count(self.view.accounts.len())),
            )
            .child(cards)
            .children(quiet)
            .into_any_element()
    }
}
