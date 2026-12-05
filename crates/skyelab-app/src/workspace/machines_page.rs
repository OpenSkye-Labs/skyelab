//! Settings → Machines (T3's saved environments): whether this machine is shared, every saved machine with its
//! status, an on/off switch, Retry and Forget, online devices to add, and adding one by its MagicDNS name. It reads
//! the machine menu's list (`EnvPicker`) and dispatches the workspace's actions, so what connects and how a machine is
//! trusted don't change.

use super::env_linked::ToggleLinkedEnvironment;
use super::env_mode::{RetryEnvironment, TrustRemoteNode};
use super::env_picker::{ConnectTyped, EnvPicker, ForgetEnvironment, MachineKind, machine_icon};
use crate::environment::ConnState;
use crate::remote::Remote;
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::{Button, Switch, TextField};
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{Context, Entity, IntoElement, SharedString, Subscription, Window, div, prelude::*};

/// The This machine card's note while sharing is on, and while it is off.
const SHARING_ON: &str =
    "Your other devices can drive this machine once you allow each one in Sharing & access.";
const SHARING_OFF: &str = "Lets your other devices drive this machine. Turn it on and choose who may connect in Sharing & access.";
/// Sharing is on but not running (why is the line above it).
const SHARING_FAILED: &str = "Sharing is on but isn't running. Fix what the line above says, then turn sharing off \
     and on in Sharing & access.";
/// Your machines with none saved (the menu's note points here instead).
const NONE_ADDED: &str = "None added yet. Add an online device below, or one by its MagicDNS name at the bottom of this page.";

pub struct MachinesPage {
    picker: Entity<EnvPicker>,
    /// This machine's sharing; `None` without a tailnet hook.
    remote: Option<Entity<Remote>>,
    /// Linked machines and whether this machine's agents may delegate to each (`machines_delegation.rs`).
    pub(super) delegation: Vec<(String, bool)>,
    /// Linked machines waiting to approve this device, with this device's code (`machines_waiting.rs`).
    pub(super) waiting: Vec<(String, String)>,
    /// Its page's scroller, for the fades at its edges (#254).
    scroll: gpui::ScrollHandle,
    _observe: Vec<Subscription>,
}

impl MachinesPage {
    pub fn new(
        picker: Entity<EnvPicker>,
        remote: Option<Entity<Remote>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut observe = vec![cx.observe(&picker, |_, _, cx| cx.notify())];
        observe.extend(remote.iter().map(|r| cx.observe(r, |_, _, cx| cx.notify())));
        picker.update(cx, |p, cx| p.load_peers(cx));
        Self {
            picker,
            remote,
            delegation: Vec::new(),
            waiting: Vec::new(),
            scroll: gpui::ScrollHandle::new(),
            _observe: observe,
        }
    }

    pub(super) fn set_delegation(&mut self, rows: Vec<(String, bool)>, cx: &mut Context<Self>) {
        if self.delegation != rows {
            self.delegation = rows;
            cx.notify();
        }
    }

    pub(super) fn set_waiting(&mut self, rows: Vec<(String, String)>, cx: &mut Context<Self>) {
        if self.waiting != rows {
            self.waiting = rows;
            cx.notify();
        }
    }
}

impl Render for MachinesPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("MachinesPage");
        let picker = self.picker.read(cx);
        let machines = picker.machines(cx);
        // (state, node it presents) of each connection, for Retry and Trust it.
        let states: Vec<(String, ConnState, Option<String>)> = picker
            .envs
            .iter()
            .map(|e| {
                let e = e.read(cx);
                (
                    e.host.clone(),
                    e.state.clone(),
                    e.presented_node().map(str::to_owned),
                )
            })
            .collect();
        let (typed, error, peers_error) = (
            picker.typed_input().clone(),
            picker.error.clone(),
            picker.peers_error.clone(),
        );
        let theme = cx.theme();
        let muted = |text: SharedString| {
            div()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(text)
        };
        let sharing = self.remote.as_ref().map(|r| {
            let r = r.read(cx);
            ui::group_row(true, theme)
                .debug_selector(|| "machines-sharing-row".into())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        // The short pill beside the title, its long part ("On … · certificate valid until … UTC")
                        // on the line under it, as on Sharing & access (#254, #156).
                        .child(
                            h_flex()
                                .flex_wrap()
                                .gap_x_2()
                                .gap_y_1()
                                .child(div().font_weight(gpui::FontWeight::MEDIUM).child(format!(
                                    "Share {} on my tailnet",
                                    EnvPicker::this_machine()
                                )))
                                .child(crate::remote::status_chip(&r.status, theme)),
                        )
                        .children(crate::remote::status_details(&r.status, theme))
                        // Says "Turn it on" only while it is off (#286).
                        .child(if r.enabled {
                            let note = match r.status {
                                crate::remote::Status::Failed(_) => SHARING_FAILED,
                                _ => SHARING_ON,
                            };
                            muted(note.into()).debug_selector(|| "machines-sharing-note-on".into())
                        } else {
                            muted(SHARING_OFF.into())
                                .debug_selector(|| "machines-sharing-note-off".into())
                        }),
                )
                // The switch lives on Sharing & access, next to who may connect: one place to turn it on.
                .child(
                    Button::new("machines-share")
                        .small()
                        .outline()
                        .label("Sharing & access…")
                        .on_click(|_, window, cx| {
                            crate::workspace::dispatch(
                                Box::new(super::OpenSettingsSection {
                                    section: crate::settings::Section::Sharing,
                                }),
                                window,
                                cx,
                            )
                        }),
                )
        });
        // The menu's groups in its order (#286): this machine is the card above, then saved ones, then devices.
        let (saved, devices): (Vec<_>, Vec<_>) = machines
            .into_iter()
            .filter(|m| m.kind != MachineKind::This)
            .partition(|m| m.kind == MachineKind::Saved);
        let row = |n: usize, m: super::env_picker::Machine| {
            let id = SharedString::from(format!("machine-{}", m.label));
            let host = m.host.clone().unwrap_or_default();
            let state = states
                .iter()
                .find(|(h, ..)| h.eq_ignore_ascii_case(&host))
                .map(|(_, s, node)| (s.clone(), node.clone()));
            let button = |id: &str, label: &'static str| {
                Button::new(SharedString::from(format!("{id}-{}", m.label)))
                    .small()
                    .ghost()
                    .label(label)
                    .accessibility_label(format!("{label}: {}", m.label))
            };
            let send = |action: Box<dyn gpui::Action>| {
                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut gpui::App| {
                    crate::workspace::dispatch(action.boxed_clone(), window, cx)
                }
            };
            // Retry while on and not up (the client also retries by itself, with a growing wait).
            let off = m.kind == MachineKind::Saved && !m.on;
            let retry = m.kind == MachineKind::Saved
                && m.on
                && !matches!(
                    state,
                    Some((ConnState::Connected | ConnState::Connecting, _))
                );
            // Only a node the connection really presents can be trusted (none: an old server sent no id).
            let trust = match &state {
                Some((ConnState::NodeChanged { now, .. }, Some(shown))) if now == shown => {
                    Some(now.clone())
                }
                _ => None,
            };
            let selector = format!("machine-row-{}", m.label);
            ui::group_row(n == 0, theme)
                .id(id)
                .debug_selector(move || selector)
                .child(
                    Icon::new(machine_icon(m.kind))
                        .size_4()
                        .text_color(theme.muted_foreground)
                        .when(off, |i| i.opacity(0.5)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        // T3 dims a turned-off machine's row, not only its dot.
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .when(off, |d| d.text_color(theme.muted_foreground))
                                .child(m.label.clone()),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .child(ui::StatusDot::new(m.status.0))
                                .child(muted(m.status.1.clone()).min_w_0().truncate()),
                        ),
                )
                .when_some(trust, |row, node_id| {
                    row.child(button("machine-trust", "Trust it").outline().on_click(send(
                        Box::new(TrustRemoteNode {
                            host: host.clone(),
                            node_id,
                        }),
                    )))
                })
                .when(retry, |row| {
                    row.child(
                        button("machine-retry", "Retry")
                            .on_click(send(Box::new(RetryEnvironment { host: host.clone() }))),
                    )
                })
                .when(m.kind == MachineKind::Saved, |row| {
                    row.child(
                        button("machine-forget", "Forget")
                            .on_click(send(Box::new(ForgetEnvironment { host: host.clone() }))),
                    )
                    .child(
                        Switch::new(SharedString::from(format!("machine-on-{}", m.label)))
                            .checked(m.on)
                            .accessibility_label(format!("Connect to {}", m.label))
                            .on_click({
                                let toggle = ToggleLinkedEnvironment { host: host.clone() };
                                move |_, window, cx| {
                                    crate::workspace::dispatch(Box::new(toggle.clone()), window, cx)
                                }
                            }),
                    )
                })
                .when(m.kind == MachineKind::Device, |row| {
                    row.child(
                        button("machine-connect", "Add")
                            .outline()
                            .on_click(send(Box::new(ToggleLinkedEnvironment {
                                host: host.clone(),
                            }))),
                    )
                })
        };
        let empty = |selector: &'static str, text: SharedString| {
            ui::group_row(true, theme)
                .debug_selector(move || selector.into())
                .child(muted(text))
        };
        let saved_rows: Vec<_> = if saved.is_empty() {
            vec![empty("machines-yours-empty", NONE_ADDED.into()).into_any_element()]
        } else {
            saved
                .into_iter()
                .enumerate()
                .map(|(n, m)| row(n, m).into_any_element())
                .collect()
        };
        let device_rows: Vec<_> = if devices.is_empty() {
            let why = peers_error
                .clone()
                .unwrap_or("No other online devices of yours.".into());
            vec![empty("machines-online-empty", why).into_any_element()]
        } else {
            devices
                .into_iter()
                .enumerate()
                .map(|(n, m)| row(n, m).into_any_element())
                .collect()
        };
        let add = ui::group_row(true, theme)
            .items_start()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(muted(
                        "A machine of yours on this tailnet that shares SkyeLab, such as laptop.tail1234.ts.net."
                            .into(),
                    ))
                    .child(
                        h_flex()
                            .debug_selector(|| "machines-add".into())
                            .w_full()
                            .gap_2()
                            .child(div().flex_1().min_w_0().child(
                                TextField::new(&typed).accessibility_label("Tailscale hostname"),
                            ))
                            .child(
                                Button::new("machines-connect-typed")
                                    .primary()
                                    .label("Connect")
                                    .accessibility_label("Connect to typed hostname")
                                    .on_click(|_, window, cx| {
                                        crate::workspace::dispatch(Box::new(ConnectTyped), window, cx)
                                    }),
                            ),
                    )
                    .children(error.map(|e| {
                        div()
                            .text_size(ui::META)
                            .text_color(ui::ink(theme, theme.danger))
                            .child(e)
                    })),
            );
        let section = |title: &'static str| ui::subsection_title(title, theme);
        ui::edge_fade::with_vertical_fades(
        div()
            .id("machines")
            .track_scroll(&self.scroll)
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
                        "Machines",
                        "Every machine you add stays connected: its projects and threads show in the sidebar with \
                         this machine's, each marked with where it runs.",
                        cx,
                    ))
                    .children(sharing.map(|row| {
                        v_flex()
                            .gap_2p5()
                            .child(section("This machine").debug_selector(|| "machines-section-this".into()))
                            .child(ui::group(theme).child(row))
                    }))
                    .child(
                        v_flex()
                            .gap_2p5()
                            .child(section("Your machines").debug_selector(|| "machines-section-yours".into()))
                            .child(ui::group(theme).children(saved_rows)),
                    )
                    .child(
                        v_flex()
                            .gap_2p5()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .child(section("Online, not added").debug_selector(|| "machines-section-online".into()))
                                    .child(
                                        // Its label's end lines up with the card's edge.
                                        div().mr(-ui::Size::Xs.pad_x()).child(
                                        Button::new("machines-refresh")
                                            .xsmall()
                                            .ghost()
                                            .label("Refresh")
                                            .accessibility_label("Refresh online devices")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.picker.update(cx, |p, cx| p.load_peers(cx))
                                            })),
                                        ),
                                    ),
                            )
                            .child(ui::group(theme).children(device_rows)),
                    )
                    .children(super::machines_waiting::section(&self.waiting, theme))
                    .children(super::machines_delegation::section(&self.delegation, theme))
                    .child(
                        v_flex()
                            .gap_2p5()
                            .child(section("Add by MagicDNS name"))
                            .child(ui::group(theme).child(add)),
                    ),
            ),
            &self.scroll,
            theme.background,
            "settings-body",
            window,
        )
    }
}
