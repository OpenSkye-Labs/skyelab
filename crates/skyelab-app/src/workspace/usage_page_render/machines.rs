//! Usage: one compact, read-only group per connected machine (protocol 1.9), under the local accounts: each of its
//! accounts with its provider, sign-in and limit bars as that machine last read them.

use super::{UsagePage, ui};
use crate::environment::Machines;
use crate::ui::{ActiveTheme as _, TestSupportExt as _, h_flex, v_flex};
use crate::workspace::details_panel::{UsageWindow, limit_text};
use gpui::{AnyElement, Context, FontWeight, IntoElement, div, prelude::*, px};
use skyelab_core::Provider;
use skyelab_protocol::{AccountInfo, UsageLimit};
use skyelab_store::usage::Spend;

/// The window labels a machine may send that this one draws; others are left out.
const LABELS: [&str; 4] = ["5h", "Weekly", "Weekly · Opus", "Weekly · Sonnet"];

pub(crate) fn window(u: &UsageLimit) -> Option<UsageWindow> {
    Some(UsageWindow {
        label: LABELS.into_iter().find(|l| *l == u.label)?,
        used: f32::from(u.used_percent) / 100.,
        resets_at: u.resets_at,
        at_ms: u.at_ms,
    })
}

pub(crate) fn provider(kind: &str) -> Option<Provider> {
    Provider::ALL
        .into_iter()
        .find(|p| p.label().eq_ignore_ascii_case(kind))
}

/// The machine's first DNS label: the name people gave it.
pub(crate) fn short_host(host: &str) -> &str {
    host.split('.').next().unwrap_or(host)
}

impl UsagePage {
    fn machine_account(
        &self,
        host: &str,
        i: usize,
        a: &AccountInfo,
        now: i64,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        // Windows this machine can't draw are left out, here and in the name.
        let windows: Vec<UsageWindow> = a.usage.iter().filter_map(window).collect();
        let limited = a
            .limited
            .then(|| limit_text(Some(a.limited_until), None, now))
            .flatten();
        let quiet = windows.is_empty() && limited.is_none();
        let mut said: Vec<String> = limited.iter().cloned().collect();
        said.extend(windows.iter().map(|w| match w.is_reset(now / 1000) {
            // Like its bar: a window past its reset no longer holds that reading.
            true => format!("{} reset", w.label),
            false => format!("{} {}% used", w.label, (w.used * 100.).round()),
        }));
        if quiet {
            said.push("no limit reading yet".into());
        }
        if a.signed_in == Some(false) {
            said.push("not signed in".into());
        }
        // Its turns there in the chosen range (1.14), in the chosen metric; an older machine sends none.
        let spend = (a.spend.iter())
            .filter(|d| i64::from(d.days_ago) < self.range.days())
            .fold(Spend::default(), |mut s, d| {
                s.cost_usd += d.cost_micros as f64 / 1e6;
                s.input = s.input.saturating_add(d.tokens);
                s.turns = s.turns.saturating_add(u64::from(d.turns));
                s
            });
        let spent = (!a.spend.is_empty()).then(|| super::value(self.metric, &spend));
        said.extend(
            spent
                .iter()
                .map(|v| format!("{v} in {}", self.range.label())),
        );
        let name = format!("{} on {}: {}", a.label, short_host(host), said.join(", "));
        let limits = windows
            .iter()
            .map(|w| super::accounts::limit(w, now, true, theme));
        h_flex()
            .id(gpui::SharedString::from(format!(
                "usage-machine-{host}-{i}-{}",
                a.id
            )))
            .test_support()
            .role(gpui::accesskit::Role::Group)
            .aria_label(name)
            .w_full()
            .gap_3()
            .px_4()
            .py_2()
            .min_h(px(24.))
            .text_size(ui::META)
            .child(
                h_flex()
                    .w(px(156.))
                    .flex_shrink_0()
                    .gap_2()
                    .min_w_0()
                    .children(provider(&a.provider).map(|p| ui::provider_logo(p, px(14.), cx)))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(a.label.clone()),
                    ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_3()
                    .flex_wrap()
                    .children(
                        limited.map(|t| div().text_color(ui::ink(theme, theme.danger)).child(t)),
                    )
                    .children(limits)
                    .children(quiet.then(|| {
                        div()
                            .text_color(theme.muted_foreground)
                            .child("No limit reading yet")
                    })),
            )
            .children(spent.map(|v| {
                div()
                    .flex_shrink_0()
                    .font_weight(FontWeight::MEDIUM)
                    .child(v)
            }))
            .children((a.signed_in == Some(false)).then(|| {
                div()
                    .flex_shrink_0()
                    .text_color(theme.muted_foreground)
                    .child("Not signed in")
            }))
            .into_any_element()
    }

    /// Every connected machine's accounts, by machine; nothing while none is connected.
    pub(super) fn machines(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let machines = Machines::shared(cx);
        let now = ui::now_ms();
        let groups: Vec<AnyElement> = machines
            .read(cx)
            .all()
            .map(|(host, r)| {
                let mut card = ui::Card::new().flush();
                for (i, a) in r.accounts.iter().enumerate() {
                    card = card.child(
                        div()
                            .when(i != 0, |el| el.border_t_1().border_color(cx.theme().border))
                            .child(self.machine_account(host, i, a, now, cx)),
                    );
                }
                let name = short_host(host);
                v_flex()
                    .gap_2()
                    .child(
                        ui::SectionHeader::new(format!("On {name}"))
                            .trailing(super::account_count(r.accounts.len())),
                    )
                    .child(if r.accounts.is_empty() {
                        div()
                            .text_size(ui::META)
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("No accounts on {name}"))
                            .into_any_element()
                    } else {
                        card.into_any_element()
                    })
                    .into_any_element()
            })
            .collect();
        (!groups.is_empty()).then(|| v_flex().gap_5().children(groups).into_any_element())
    }
}

#[cfg(all(test, unix))] // the workspace fixture's fake agents are shell scripts
#[path = "machines_test.rs"]
mod tests;
