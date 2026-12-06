//! Settings → Providers: each connected machine's agent CLIs and accounts (protocol 1.9), read-only under its name.
//! They are that machine's own: edit them there.

use super::widgets::heading;
use super::*;
use crate::environment::Machines;
use crate::ui;
use crate::ui::{TestSupportExt as _, h_flex, v_flex};
use crate::workspace::usage_page_render::{provider, short_host};
use gpui::px;
use skyelab_protocol::{AccountInfo, MachineResources};

/// "Claude 2.1.0 · Codex not installed": what each provider's CLI said there.
pub(crate) fn providers_line(r: &MachineResources) -> String {
    r.providers
        .iter()
        .map(|p| match &p.version {
            // "2.1.0 (Claude Code)", "codex-cli 0.80.0": the version is the first word that starts with a digit.
            Some(v) => match v
                .split_whitespace()
                .find(|w| w.starts_with(|c: char| c.is_ascii_digit()))
            {
                Some(n) => format!("{} {n}", p.label),
                None => format!("{} installed", p.label),
            },
            None => format!("{} not installed", p.label),
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn sign_in(a: &AccountInfo) -> &'static str {
    match a.signed_in {
        Some(true) => "Signed in",
        Some(false) => "Not signed in",
        None => "Sign-in not checked",
    }
}

#[test]
fn the_line_names_each_version_or_its_absence() {
    let p = |label: &str, version: Option<&str>| skyelab_protocol::ProviderInfo {
        label: label.into(),
        version: version.map(str::to_owned),
        ..Default::default()
    };
    let r = MachineResources {
        providers: vec![
            p("Claude", Some("2.1.4 (Claude Code)")),
            p("Codex", Some("codex-cli 0.80.0")),
            p("Cursor", Some("weird")),
            p("Antigravity", None),
        ],
        accounts: vec![],
    };
    assert_eq!(
        providers_line(&r),
        "Claude 2.1.4 · Codex 0.80.0 · Cursor installed · Antigravity not installed"
    );
}

impl Settings {
    fn machine_account(&self, host: &str, i: usize, a: &AccountInfo, cx: &App) -> gpui::AnyElement {
        let theme = cx.theme();
        h_flex()
            .id(SharedString::from(format!(
                "machine-account-{host}-{i}-{}",
                a.id
            )))
            .test_support()
            .role(gpui::accesskit::Role::Group)
            .aria_label(format!(
                "{} on {}: {}, {}",
                a.label,
                short_host(host),
                provider(&a.provider).map_or(a.provider.as_str(), |p| p.label()),
                sign_in(a)
            ))
            .gap_3()
            .px_4()
            .py_2p5()
            .child(
                div()
                    .flex_shrink_0()
                    .size_8()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(ui::RADIUS)
                    .bg(theme.secondary)
                    .border_1()
                    .border_color(theme.border)
                    .children(provider(&a.provider).map(|p| ui::provider_logo(p, px(16.), cx))),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(ui::BODY)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(a.label.clone()),
                    )
                    .child(
                        h_flex()
                            .min_w_0()
                            .gap_1p5()
                            .text_size(ui::META)
                            .text_color(theme.muted_foreground)
                            .child(div().min_w_0().truncate().child(format!(
                                "{} · {} ·",
                                provider(&a.provider).map_or(a.provider.as_str(), |p| p.label()),
                                a.id,
                            )))
                            // Tinted like a local card's sign-in status.
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .when(a.signed_in == Some(false), |d| {
                                        d.text_color(ui::ink(theme, theme.warning))
                                    })
                                    .child(sign_in(a)),
                            ),
                    ),
            )
            .into_any_element()
    }

    /// One read-only group per connected machine; nothing while none is connected.
    pub(super) fn render_machines(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let machines = Machines::shared(cx);
        let machines = machines.read(cx);
        machines
            .all()
            .map(|(host, r)| {
                let name = short_host(host);
                let theme = cx.theme();
                let mut card = ui::Card::new().flush();
                for (i, a) in r.accounts.iter().enumerate() {
                    card = card.child(
                        div()
                            .when(i != 0, |el| el.border_t_1().border_color(theme.border))
                            .child(self.machine_account(host, i, a, cx)),
                    );
                }
                v_flex()
                    .gap_2()
                    .pt_3()
                    .child(heading(
                        &format!("On {name}"),
                        "Read-only here: change them in SkyeLab on that machine.",
                        cx,
                    ))
                    .children({
                        let line = providers_line(r);
                        (!line.is_empty()).then(|| {
                            div().px_1().child(super::widgets::about_text(
                                &format!("{host} CLIs"),
                                &line,
                                theme.muted_foreground,
                            ))
                        })
                    })
                    .child(if r.accounts.is_empty() {
                        div()
                            .px_1()
                            .text_size(ui::META)
                            .text_color(theme.muted_foreground)
                            .child(format!("No accounts on {name}"))
                            .into_any_element()
                    } else {
                        card.into_any_element()
                    })
                    .into_any_element()
            })
            .collect()
    }
}
