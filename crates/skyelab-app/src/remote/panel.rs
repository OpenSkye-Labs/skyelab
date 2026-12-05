//! The Remote tab. Its buttons dispatch actions the Workspace handles, so SKYELAB_VERIFY_ACTIONS can drive them.

use super::{AllowDevice, DenyDevice, DisconnectPeer, Remote, RevokeDevice, ToggleSharing};
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::TestSupportExt as _;
use crate::ui::{Button, Switch};
use crate::ui::{h_flex, v_flex};
use gpui::{
    App, Context, Entity, FocusHandle, Focusable, SharedString, Subscription, Window, div,
    prelude::*,
};

pub struct RemotePanel {
    remote: Entity<Remote>,
    focus: FocusHandle,
    /// The on/off switch's: opening Sharing puts the keys there (#235).
    pub(crate) switch: FocusHandle,
    /// Its page's scroller, for the fades at its edges (#254).
    scroll: gpui::ScrollHandle,
    _observe: Subscription,
}

impl RemotePanel {
    pub fn new(remote: Entity<Remote>, cx: &mut Context<Self>) -> Self {
        Self {
            _observe: cx.observe(&remote, |_, _, cx| cx.notify()),
            remote,
            focus: cx.focus_handle(),
            switch: cx.focus_handle(),
            scroll: gpui::ScrollHandle::new(),
        }
    }
}

impl Focusable for RemotePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for RemotePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("RemotePanel");
        let theme = cx.theme();
        let remote = self.remote.read(cx);
        let peers = if remote.peers.is_empty() {
            vec![
                ui::group_row(true, theme)
                    .child(
                        ui::EmptyState::new("No devices connected")
                            .hint("A device you allowed shows here while it is connected."),
                    )
                    .into_any_element(),
            ]
        } else {
            remote
                .peers
                .iter()
                .enumerate()
                .map(|(n, p)| {
                    let id = p.id;
                    ui::group_row(n == 0, theme)
                        .id(("peer", id))
                        .child(div().flex_1().min_w_0().child(p.device.clone()))
                        .child(
                            div()
                                .text_color(theme.muted_foreground)
                                .child(format!("{} · {}", p.user, p.addr)),
                        )
                        .child(
                            Button::new(("disconnect", id))
                                .small()
                                .ghost()
                                .label("Disconnect")
                                .accessibility_label(format!(
                                    "Disconnect: {} at {}",
                                    p.device, p.addr
                                ))
                                .on_click(move |_, window, cx| {
                                    crate::workspace::dispatch(
                                        Box::new(DisconnectPeer { id }),
                                        window,
                                        cx,
                                    )
                                }),
                        )
                        .into_any_element()
                })
                .collect()
        };
        let waiting: Vec<_> = remote
            .requests
            .iter()
            .enumerate()
            .map(|(n, r)| {
                let (allow, deny) = (
                    AllowDevice {
                        node_id: r.node_id.clone(),
                        key_hash: r.key_hash.clone(),
                    },
                    DenyDevice {
                        node_id: r.node_id.clone(),
                        key_hash: r.key_hash.clone(),
                    },
                );
                ui::group_row(n == 0, theme)
                    .id(SharedString::from(format!(
                        "request-{}-{}",
                        r.node_id, r.key_hash
                    )))
                    .child(ui::StatusDot::new(theme.warning))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(Remote::request_label(r)),
                    )
                    .child(ui::mono(format!("code {}", r.code), theme))
                    .child(
                        Button::new(SharedString::from(format!(
                            "allow-{}-{}",
                            r.node_id, r.key_hash
                        )))
                        .small()
                        .primary()
                        .label("Allow")
                        // A device asking twice (a new key) shows twice: its code tells the rows apart.
                        .accessibility_label(format!("Allow: {} (code {})", r.device, r.code))
                        .on_click(move |_, window, cx| {
                            crate::workspace::dispatch(Box::new(allow.clone()), window, cx)
                        }),
                    )
                    .child(
                        Button::new(SharedString::from(format!(
                            "deny-{}-{}",
                            r.node_id, r.key_hash
                        )))
                        .small()
                        .label("Deny")
                        .accessibility_label(format!("Deny: {} (code {})", r.device, r.code))
                        .on_click(move |_, window, cx| {
                            crate::workspace::dispatch(Box::new(deny.clone()), window, cx)
                        }),
                    )
                    .into_any_element()
            })
            .collect();
        let approved: Vec<_> = if remote.approved.is_empty() {
            vec![
                ui::group_row(true, theme)
                    .child(ui::EmptyState::new("No devices allowed yet").hint(
                        "Turn sharing on, then connect from your other device: its request shows up above for you to allow.",
                    ))
                    .into_any_element(),
            ]
        } else {
            remote
                .approved
                .iter()
                .enumerate()
                .map(|(n, d)| {
                    let revoke = RevokeDevice {
                        node_id: d.node_id.clone(),
                        key_hash: d.key_hash.clone(),
                    };
                    ui::group_row(n == 0, theme)
                        .id(SharedString::from(format!(
                            "approved-{}-{}",
                            d.node_id, d.key_hash
                        )))
                        // Name, then "user · code" under it: one line squeezed the name to nothing (#254).
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child({
                                    let node = d.node_id.clone();
                                    div()
                                        .debug_selector(move || format!("approved-name-{node}"))
                                        .truncate()
                                        .child(d.name.clone())
                                })
                                .child({
                                    let node = d.node_id.clone();
                                    ui::mono(
                                        format!(
                                            "{} · code {}",
                                            d.user,
                                            skyelab_protocol::device_code(&d.key_hash)
                                        ),
                                        theme,
                                    )
                                    .debug_selector(move || format!("approved-meta-{node}"))
                                    .text_size(ui::META)
                                    .text_color(theme.muted_foreground)
                                    .truncate()
                                })
                                .child(super::scopes::checkboxes(d, theme)),
                        )
                        .child(
                            Button::new(SharedString::from(format!(
                                "revoke-{}-{}",
                                d.node_id, d.key_hash
                            )))
                            .small()
                            .variant(REVOKE)
                            .label("Revoke")
                            .accessibility_label(format!("Revoke: {}", d.name))
                            .on_click(move |_, window, cx| {
                                crate::workspace::dispatch(Box::new(revoke.clone()), window, cx)
                            }),
                        )
                        .into_any_element()
                })
                .collect()
        };
        let section = |title: &'static str, rows: Vec<gpui::AnyElement>| {
            v_flex()
                .gap_2p5()
                .child(ui::subsection_title(title, theme))
                .child(ui::group(theme).children(rows))
        };
        ui::edge_fade::with_vertical_fades(
        div()
            .id("remote")
            .track_scroll(&self.scroll)
            .key_context("Remote")
            .track_focus(&self.focus)
            .size_full()
            .overflow_y_scroll()
            .a11y_scroll_area()
            .bg(theme.background)
            .child(
                v_flex()
                    .w_full()
                    .max_w(ui::SETTINGS_MAX_W)
                    .mx_auto()
                    .px_8()
                    .pt_7()
                    .pb_12()
                    .gap_8()
                    .text_size(ui::BODY)
                    .child(crate::settings::widgets::heading(
                        "Sharing & access",
                        "Use this machine's projects and agents from your other devices.",
                        cx,
                    ))
                    .child(
                        ui::group(theme).child(
                            ui::group_row(true, theme)
                                .debug_selector(|| "sharing-row".into())
                                .items_start()
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap_1()
                                        .child(
                                            // A short pill beside the title; the long part (host and certificate
                                            // date, or the failure) is the line under it, never cut (#156).
                                            h_flex()
                                                .flex_wrap()
                                                .gap_x_2()
                                                .gap_y_1()
                                                .child(
                                                    div()
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .child("Share this machine on my tailnet"),
                                                )
                                                .child(status_chip(&remote.status, theme)),
                                        )
                                        .children(status_details(&remote.status, theme))
                                        .child(div().text_size(ui::META).text_color(theme.muted_foreground).child(
                                            "Only your own untagged devices on your tailnet can connect, over TLS with this \
                                             machine's Tailscale certificate (needs MagicDNS and HTTPS Certificates on in the \
                                             tailnet's admin console), and only after you allow each one here. Each allowed device \
                                             gets only what is ticked under it: running threads here (under each folder's bound \
                                             account), browsing folders, adding projects, terminals.",
                                        )),
                                )
                                .child(
                                    Switch::new("share-on-tailnet")
                                        .track_focus(&self.switch)
                                        .checked(remote.enabled)
                                        .accessibility_label("Share this machine on my tailnet")
                                        .on_click(|_, window, cx| {
                                            crate::workspace::dispatch(Box::new(ToggleSharing), window, cx)
                                        }),
                                ),
                        ),
                    )
                    .when(!waiting.is_empty(), |el| {
                        el.child(
                            v_flex()
                                .gap_2p5()
                                .child(ui::subsection_title("Waiting for approval", theme))
                                .child(div().px_1().text_size(ui::META).text_color(theme.muted_foreground).child(
                                    "Allow a device only if it shows the same code. Another program on one of your \
                                     devices can ask too.",
                                ))
                                .child(ui::group(theme).border_color(theme.warning.opacity(0.4)).children(waiting)),
                        )
                    })
                    .child(
                        section("Allowed devices", approved)
                            .child(
                                div()
                                    .px_1()
                                    .text_size(ui::META)
                                    .text_color(theme.muted_foreground)
                                    .child(TERMINAL_NOTE),
                            )
                            .children(
                                remote
                                    .approval_error
                                    .clone()
                                    .map(|e| div().px_1().text_color(crate::ui::ink(theme, theme.danger)).child(e)),
                            ),
                    )
                    .children(super::delegation_panel::sections(remote, theme))
                    .child(section("Connected devices", peers)),
            ),
            &self.scroll,
            theme.background,
            "settings-body",
            window,
        )
    }
}

/// Revoke's look on an allowed device's row: destructive, not a ghost that read as plain text (#254), and an outline
/// rather than a solid fill that shouted over the row in dark mode (#286).
pub(crate) const REVOKE: ui::Variant = ui::Variant::DangerOutline;

/// The sharing status chip: the short state ("Sharing", "Sharing failed"), named by the whole status. Its long part
/// is [`status_details`], a line of its own: cut to one line with the rest in a tooltip, it read as a bug (#156).
pub(crate) fn status_chip(status: &super::Status, theme: &ui::Theme) -> impl IntoElement {
    div()
        .id("sharing-status")
        .role(gpui::accesskit::Role::Label)
        .aria_label(status.label())
        .flex()
        .child(ui::Pill::new(status.short_label()).color(status.color(theme)))
        .test_support()
}

/// The status's long part under the title row, wrapping instead of cut; hidden from the accessibility tree because the
/// chip's name already reads the whole status.
pub(crate) fn status_details(
    status: &super::Status,
    theme: &ui::Theme,
) -> Option<impl IntoElement> {
    let details = status.details()?;
    Some(ui::a11y_hidden(
        "sharing-status-details-hidden",
        true,
        div()
            .debug_selector(|| "sharing-status-details".into())
            .min_w_0()
            .text_size(ui::META)
            .text_color(match status {
                super::Status::Failed(_) => ui::ink(theme, theme.danger),
                _ => theme.muted_foreground,
            })
            .child(details),
    ))
}

/// What ticking Terminal for a device grants, said where it is ticked.
pub(crate) const TERMINAL_NOTE: &str = "Terminal lets a device run any command here as you. Revoking the device, or \
     turning its Terminal off, ends the shells it opened, but not processes deliberately detached from them (nohup, \
     setsid).";
