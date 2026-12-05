//! The machine menu: this machine, your saved machines with their connection state, and online devices not saved yet.
//! It opens from the composer footer's machine chip and the palette, as a floating card at the point clicked. It
//! never switches the window: every saved machine is part of it (`env_linked.rs`). A saved row opens Settings →
//! Machines (on/off, Retry, Forget); an online device's row saves and connects it.

use super::env_linked::ToggleLinkedEnvironment;
use crate::environment::RemoteEnv;
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::Tooltip;
use crate::ui::{Icon, v_flex};
use crate::ui::{TextInput, TextInputEvent};
use gpui::{
    Action, AppContext as _, Context, Entity, FocusHandle, FontWeight, Hsla, IntoElement, Pixels,
    Point, SharedString, Task, Window, actions, div, prelude::*, px,
};
use skyelab_daemon::SharedTailnet;
use skyelab_tailnet::own_online_peers;

actions!(skyelab, [ToggleEnvironments, ConnectTyped]);

/// Opens the machine menu just above and left of a window point (where the chip was clicked).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct ShowEnvironments {
    pub x: f32,
    pub y: f32,
}

impl ShowEnvironments {
    pub fn at(p: Point<Pixels>) -> Self {
        Self {
            x: f32::from(p.x),
            y: f32::from(p.y),
        }
    }
}

/// Drops a saved machine (Settings → Machines' Forget).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct ForgetEnvironment {
    pub host: String,
}

pub const THIS_MAC: &str = "This Mac";

/// Your machines with none saved, in the menu and in Settings → Machines.
pub(super) const NONE_ADDED: &str = "None added yet. Pick an online device below, or add one by its MagicDNS name in Settings → Machines.";

/// The menu's width: roomy enough for a full MagicDNS name.
pub(super) const MENU_W: f32 = 340.;

/// Which list a machine row belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachineKind {
    This,
    /// A saved machine, on or off.
    Saved,
    /// One of your online devices, not saved.
    Device,
}

/// One row of the machine list, shared by the menu and Settings → Machines.
pub struct Machine {
    /// `None` is this machine.
    pub host: Option<String>,
    pub label: SharedString,
    pub kind: MachineKind,
    /// A saved machine that is on (connecting or connected).
    pub on: bool,
    /// The status dot and what it means.
    pub status: (Hsla, SharedString),
}

pub struct EnvPicker {
    pub open: bool,
    /// Where the menu's bottom-left corner sits; `None` (the palette) puts it over the bottom of the window.
    pub anchor: Option<Point<Pixels>>,
    /// Saved machines, in the order saved, and those of them turned off.
    pub saved: Vec<String>,
    pub off: Vec<String>,
    /// The connections of the saved machines that are on, for their status.
    pub envs: Vec<Entity<RemoteEnv>>,
    /// MagicDNS names of your online devices.
    pub peers: Vec<String>,
    /// Why the device list is empty (Tailscale off, not installed).
    pub peers_error: Option<SharedString>,
    /// Why the last typed name, connection start or save failed.
    pub error: Option<SharedString>,
    typed: Entity<TextInput>,
    /// The menu's modal layer: drawn over the whole window, it sits outside a sheet's own trap.
    pub(super) trap: FocusHandle,
    tailnet: SharedTailnet,
    pub(super) focus: FocusHandle,
    /// Where the focus was before the menu opened; it goes back there on close.
    return_focus: Option<FocusHandle>,
    _load: Option<Task<()>>,
    _typed: gpui::Subscription,
}

impl EnvPicker {
    pub fn new(tailnet: SharedTailnet, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let typed = cx.new(|cx| TextInput::new(window, cx).placeholder("machine.tailnet.ts.net"));
        let _typed = cx.subscribe_in(&typed, window, |_, _, e: &TextInputEvent, window, cx| {
            if let TextInputEvent::PressEnter { .. } = e {
                crate::workspace::dispatch(Box::new(ConnectTyped), window, cx);
            }
        });
        Self {
            open: false,
            trap: cx.focus_handle(),
            anchor: None,
            saved: Vec::new(),
            off: Vec::new(),
            envs: Vec::new(),
            peers: Vec::new(),
            peers_error: None,
            error: None,
            typed,
            tailnet,
            focus: cx.focus_handle(),
            return_focus: None,
            _load: None,
            _typed,
        }
    }

    /// This machine's name as people know it, or "This Mac".
    pub fn this_machine() -> SharedString {
        super::thread::composer::machine_name()
            .unwrap_or(THIS_MAC.into())
            .into()
    }

    /// Every row, in order: this machine, the saved machines, then online devices not saved.
    pub fn machines(&self, cx: &gpui::App) -> Vec<Machine> {
        let theme = cx.theme();
        let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        let mut rows = vec![Machine {
            host: None,
            label: Self::this_machine(),
            kind: MachineKind::This,
            on: true,
            status: (theme.success, "This machine".into()),
        }];
        for host in &self.saved {
            let off = self.off.iter().any(|o| same(o, host));
            let env = self.envs.iter().find(|e| same(&e.read(cx).host, host));
            let status = match env {
                _ if off => (theme.muted_foreground.opacity(0.5), "Off".into()),
                Some(env) => {
                    let state = &env.read(cx).state;
                    (state.color(theme), state.label())
                }
                None => (theme.danger, "Couldn't start the connection".into()),
            };
            rows.push(Machine {
                host: Some(host.clone()),
                label: host.clone().into(),
                kind: MachineKind::Saved,
                on: !off,
                status,
            });
        }
        for p in &self.peers {
            if !self.saved.iter().any(|h| same(h, p)) {
                rows.push(Machine {
                    host: Some(p.clone()),
                    label: p.clone().into(),
                    kind: MachineKind::Device,
                    on: false,
                    status: (theme.success, "Online".into()),
                });
            }
        }
        rows
    }

    #[cfg(test)]
    /// The hosts the list offers, in order, this machine as "This Mac".
    pub fn entries(&self, cx: &gpui::App) -> Vec<String> {
        self.machines(cx)
            .into_iter()
            .map(|m| m.host.unwrap_or(THIS_MAC.into()))
            .collect()
    }

    /// Opens the menu at `anchor` (closing it when it is already open), and moves the focus into it so Escape closes it.
    pub fn toggle(
        &mut self,
        anchor: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open {
            return self.close(window, cx);
        }
        self.open = true;
        self.anchor = anchor;
        self.return_focus = window.focused(cx);
        self.focus.focus(window, cx);
        self.load_peers(cx);
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        if self.focus.contains_focused(window, cx)
            && let Some(back) = self.return_focus.take()
        {
            back.focus(window, cx);
        }
        cx.notify();
    }

    /// `tailscale status` shells out and can take seconds, so it runs off the UI thread.
    pub(super) fn load_peers(&mut self, cx: &mut Context<Self>) {
        let tailnet = self.tailnet.clone();
        let task = cx.background_spawn(async move {
            let me = tailnet.self_node()?;
            let peers = own_online_peers(&me, tailnet.peers()?);
            anyhow::Ok(
                peers
                    .iter()
                    .map(|p| p.magic_dns_name().to_owned())
                    .collect(),
            )
        });
        self._load = Some(cx.spawn(async move |this, cx| {
            let loaded: anyhow::Result<Vec<String>> = task.await;
            let _ = this.update(cx, |this, cx| {
                match loaded {
                    Ok(peers) => (this.peers, this.peers_error) = (peers, None),
                    Err(e) => this.peers_error = Some(format!("{e:#}").into()),
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn typed_input(&self) -> &Entity<TextInput> {
        &self.typed
    }

    pub fn typed(&self, cx: &gpui::App) -> String {
        self.typed.read(cx).value().trim().to_owned()
    }

    pub fn set_typed(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.typed.update(cx, |t, cx| t.set_value(text, window, cx));
    }

    pub fn clear_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_typed("", window, cx);
    }
}

/// A list caption (T3's select group label).
fn caption(text: &'static str, cx: &gpui::App) -> gpui::Div {
    div()
        .px_2p5()
        .pt_2()
        .pb_0p5()
        .text_size(ui::META)
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(text)
}

/// The icon a machine row leads with.
pub(super) fn machine_icon(kind: MachineKind) -> SkyeIcon {
    match kind {
        MachineKind::This => SkyeIcon::Monitor,
        MachineKind::Saved | MachineKind::Device => SkyeIcon::Remote,
    }
}

impl Render for EnvPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("EnvPicker");
        let machines = self.machines(cx);
        let theme = cx.theme();
        let row = |m: Machine| {
            // A saved machine opens its settings; an online device not added yet is added and connected.
            let action: Box<dyn gpui::Action> = match (&m.kind, &m.host) {
                (MachineKind::Device, Some(host)) => {
                    Box::new(ToggleLinkedEnvironment { host: host.clone() })
                }
                _ => Box::new(super::keys::OpenSettingsSection {
                    section: crate::settings::Section::Machines,
                }),
            };
            let tip: SharedString = match &m.host {
                Some(h) if m.kind == MachineKind::Device => format!("{h} · click to add it").into(),
                Some(h) => format!("{h} · {}", m.status.1).into(),
                None => format!("{} · this machine", m.label).into(),
            };
            let row_label = format!("{} · {}", m.label, m.status.1);
            // Keyed by host, this machine as "this": tests read the name and find the dot by it.
            let key = m.host.clone().unwrap_or_else(|| "this".into());
            // An online device shows its short name: the heading says the rest, and its full name is cut mid-domain.
            let name: SharedString = match (&m.kind, &m.host) {
                (MachineKind::Device, Some(h)) => {
                    h.split('.').next().unwrap_or(h).to_owned().into()
                }
                _ => m.label.clone(),
            };
            ui::row(SharedString::from(format!("env-{}", m.label)), false, theme)
                .role(gpui::accesskit::Role::MenuItem)
                .aria_label(row_label)
                .test_support()
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .on_click(move |_, window, cx| {
                    crate::workspace::dispatch(action.boxed_clone(), window, cx)
                })
                .child(
                    Icon::new(machine_icon(m.kind))
                        .size_3p5()
                        .text_color(theme.muted_foreground),
                )
                // The dot left of the name, as in Settings → Machines.
                .child({
                    let key = key.clone();
                    div()
                        .debug_selector(move || format!("env-dot-{key}"))
                        .child(ui::StatusDot::new(m.status.0))
                })
                .child(
                    super::shown_text::label(format!("env-name-{key}"), name)
                        .flex_1()
                        .min_w_0()
                        .text_ellipsis(),
                )
                // Only a saved machine's state says something its heading doesn't.
                .when(m.kind == MachineKind::Saved, |r| {
                    r.child(
                        div()
                            .debug_selector(move || format!("env-status-{key}"))
                            .flex_shrink_0()
                            .text_size(ui::META)
                            .text_color(theme.muted_foreground)
                            .child(m.status.1.clone()),
                    )
                })
        };
        let mut this = None;
        let (mut saved, mut devices) = (Vec::new(), Vec::new());
        for m in machines {
            match m.kind {
                MachineKind::This => this = Some(m),
                MachineKind::Saved => saved.push(m),
                MachineKind::Device => devices.push(m),
            }
        }
        let no_devices = devices.is_empty();
        let note = |text: SharedString| {
            div()
                .px_2p5()
                .py_1()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(text)
        };
        v_flex()
            .id("env-menu")
            .role(gpui::accesskit::Role::Menu)
            .aria_label("Machines")
            .test_support()
            .debug_selector(|| "env-menu".into())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, window, cx| {
                if e.keystroke.key == "escape" {
                    this.close(window, cx);
                    cx.stop_propagation();
                }
            }))
            .w(px(MENU_W))
            .max_h(px(480.))
            .overflow_y_scroll()
            .a11y_scroll_area()
            .p_1()
            .gap_0p5()
            .rounded(ui::RADIUS_LG)
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .text_size(ui::BODY)
            .shadow_lg()
            // Presses inside never reach the backdrop that closes the menu.
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(caption("This machine", cx))
            .children(this.map(row))
            .child(caption("Your machines", cx))
            .when(saved.is_empty(), |l| l.child(note(NONE_ADDED.into())))
            .children(saved.into_iter().map(row))
            .when(!devices.is_empty(), |l| {
                l.child(caption("Online, not added", cx))
                    .children(devices.into_iter().map(row))
            })
            .when(no_devices && self.peers_error.is_some(), |l| {
                l.child(note(self.peers_error.clone().unwrap_or_default()))
            })
            .children(
                self.error
                    .clone()
                    .map(|e| note(e).text_color(ui::ink(theme, theme.danger))),
            )
            .child(div().my_1().h(px(1.)).bg(theme.border))
            .child(
                ui::row("env-manage", false, theme)
                    .role(gpui::accesskit::Role::MenuItem)
                    .aria_label("Manage machines…")
                    .test_support()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.close(window, cx);
                        crate::workspace::dispatch(
                            Box::new(super::keys::OpenSettingsSection {
                                section: crate::settings::Section::Machines,
                            }),
                            window,
                            cx,
                        )
                    }))
                    .child(
                        Icon::new(SkyeIcon::Settings2)
                            .size_3p5()
                            .text_color(theme.muted_foreground),
                    )
                    .child("Manage machines…"),
            )
    }
}
