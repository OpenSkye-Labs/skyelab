//! Machines: every saved machine is linked (`env_linked.rs`), each on its own connection, and lists its projects and
//! threads in the one sidebar. The window never switches to one machine: local and remote rows sit side by side, and a
//! remote thread opens in a `ThreadView` page (remote mode, `thread_remote.rs`) on its own machine's connection.

use super::Workspace;
use super::center::Page;
use super::env_linked::ToggleLinkedEnvironment;
use super::env_picker::{
    ConnectTyped, EnvPicker, ForgetEnvironment, MENU_W, ShowEnvironments, ToggleEnvironments,
};
use super::thread::{ThreadView, ThreadViewEvent};
use crate::environment::RemoteEnv;
use crate::ui::ActiveTheme as _;
use crate::ui::FocusTrapExt as _;
use gpui::{
    Action, AnimationExt as _, App, AppContext as _, Context, Entity, InteractiveElement as _,
    IntoElement, SharedString, Stateful, Subscription, Task, Window, div, prelude::*, px,
};
use skyelab_client::{Options, is_magicdns_name};
use skyelab_core::AppSettings;
use skyelab_daemon::SharedTailnet;
use std::path::PathBuf;

/// New thread in project `id` of saved machine `host` (the New thread entry points aimed at a remote project).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct NewThreadOn {
    pub host: String,
    pub id: i64,
}

/// Drops a saved machine's connection and dials it again (Settings → Machines' Retry).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct RetryEnvironment {
    pub host: String,
}

/// Trust the machine a remembered name now answers from. Carries the node id the warning showed, so a click
/// can't trust a node that took the name after the warning was drawn.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct TrustRemoteNode {
    pub host: String,
    pub node_id: String,
}

#[path = "env_draft_machine.rs"]
pub(super) mod draft_machine;
#[path = "env_mode_save.rs"]
mod save;

#[derive(Default)]
pub(super) struct EnvMode {
    pub(super) picker: Option<Entity<EnvPicker>>,
    /// Each remote thread view opened in this window, with its subscription. Kept (and watching) while another page
    /// shows; dropped when its machine is turned off, forgotten or untrusted.
    pub(super) tabs: Vec<(Entity<ThreadView>, Subscription)>,
    /// The saved machines that are on, each on its own connection (`env_linked.rs`).
    pub(super) linked: Vec<super::env_linked::Linked>,
    /// Every saved name, on or off, also those whose connection couldn't start, so they can still be managed.
    pub(super) linked_hosts: Vec<String>,
    /// Saved names turned off in Settings → Machines: listed, not connected.
    pub(super) off: Vec<String>,
    /// Saved machines' projects the sidebar is narrowed to, as (machine, project id there), beside the workspace's
    /// `scope` of this machine's projects; both empty means all.
    pub(super) remote_scope: Vec<(String, i64)>,
    pub(super) settings_path: Option<PathBuf>,
    options: Options,
    _save: Option<Task<()>>,
}

impl Workspace {
    /// Shows the environment picker. `options` is how remote machines are dialed (tests allow loopback).
    pub fn set_environments(
        &mut self,
        tailnet: SharedTailnet,
        settings_path: Option<PathBuf>,
        options: Options,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let picker = cx.new(|cx| EnvPicker::new(tailnet, window, cx));
        // Kept as the first link of the save chain, so a save made right after startup can't be overwritten by it.
        let load = settings_path.clone().map(|path| {
            let load = cx.background_spawn(async move { AppSettings::load(&path) });
            cx.spawn_in(window, async move |this, cx| {
                // A broken file shows no machines (the save path then reports it, and leaves the file alone).
                if let Ok(mut settings) = load.await {
                    // An older file's machines switched to become saved ones; names that can't be dialled (an older
                    // file's tailnet IPs) are dropped, so none sits in the file where Settings can't list it.
                    let absorbed = settings.absorb_recent_environments();
                    let mut saved = settings.linked_environments;
                    let before = saved.len();
                    saved.retain(|h| is_magicdns_name(h));
                    let tidy = absorbed || saved.len() != before;
                    let off = settings.disabled_environments;
                    let _ = this.update_in(cx, |this, window, cx| {
                        // A machine added before this read landed stays (its save is queued after this one).
                        for h in std::mem::take(&mut this.env.linked_hosts) {
                            if !saved.iter().any(|s| s.eq_ignore_ascii_case(&h)) {
                                saved.push(h);
                            }
                        }
                        this.env.off.extend(off);
                        this.sync_linked(saved, window, cx);
                        if tidy {
                            this.save_env_settings(
                                |s| {
                                    s.absorb_recent_environments();
                                    s.linked_environments.retain(|h| is_magicdns_name(h));
                                    s.disabled_environments.retain(|h| is_magicdns_name(h));
                                },
                                cx,
                            );
                        }
                    });
                }
            })
        });
        self.env = EnvMode {
            picker: Some(picker),
            settings_path,
            options,
            _save: load,
            ..EnvMode::default()
        };
    }

    pub(super) fn env_actions(
        &self,
        el: Stateful<gpui::Div>,
        cx: &Context<Self>,
    ) -> Stateful<gpui::Div> {
        el.on_action(cx.listener(Self::toggle_environments))
            .on_action(cx.listener(Self::show_environments))
            .on_action(cx.listener(Self::forget_environment))
            .on_action(cx.listener(Self::connect_typed))
            .on_action(cx.listener(Self::new_thread_on))
            .on_action(cx.listener(Self::retry_environment))
            .on_action(cx.listener(Self::trust_remote_node))
            .on_action(cx.listener(Self::toggle_linked))
            .on_action(cx.listener(Self::open_linked_thread))
            .on_action(cx.listener(Self::pick_draft_machine))
    }

    /// Drops every machine's connection, with their forwards and tabs (a window closing: the workspace may outlive
    /// it a while, and nothing remote may).
    pub(super) fn leave_machines(&mut self, cx: &mut Context<Self>) {
        for l in self.env.linked.drain(..) {
            l.env.update(cx, |env, _| env.drop_forwards());
        }
        self.env.tabs.clear();
        if let Some(picker) = &self.env.picker {
            picker.update(cx, |p, _| p.envs.clear());
        }
    }

    /// The machine palette actions such as port forwarding act on: the one whose thread the page shows, else the only
    /// machine connected. With several and none shown it is none, rather than a guess.
    pub(crate) fn remote_env(&self, cx: &App) -> Option<Entity<RemoteEnv>> {
        if let Page::RemoteThread(v) = &self.page
            && let Some(v) = v.upgrade()
        {
            return v.read(cx).remote_env().cloned();
        }
        match self.env.linked.as_slice() {
            [one] => Some(one.env.clone()),
            _ => None,
        }
    }

    pub(crate) fn env_picker(&self) -> Option<Entity<EnvPicker>> {
        self.env.picker.clone()
    }

    pub(crate) fn remote_tabs(&self) -> Vec<Entity<ThreadView>> {
        self.env.tabs.iter().map(|(t, _)| t.clone()).collect()
    }

    fn toggle_environments(
        &mut self,
        _: &ToggleEnvironments,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_env_menu(None, window, cx);
    }

    fn show_environments(
        &mut self,
        a: &ShowEnvironments,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_env_menu(Some(gpui::point(px(a.x), px(a.y))), window, cx);
    }

    /// Toggles the menu, except under the Settings modal, which would cover it.
    fn open_env_menu(
        &mut self,
        at: Option<gpui::Point<gpui::Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.workspace_modal_open() {
            return;
        }
        if let Some(picker) = &self.env.picker {
            picker.update(cx, |p, cx| p.toggle(at, window, cx));
        }
    }

    /// Closes the machine menu; true when it was open.
    pub(super) fn close_env_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(picker) = self.env.picker.clone() else {
            return false;
        };
        let open = picker.read(cx).open;
        picker.update(cx, |p, cx| p.close(window, cx));
        open
    }

    /// The machine menu over everything, while it is open: a backdrop that closes it on a press, and the card with
    /// its bottom-left corner at the clicked chip (over the bottom of the window from the palette).
    pub(super) fn env_menu(&self, window: &Window, cx: &App) -> Option<impl IntoElement + use<>> {
        let picker = self.env.picker.clone()?;
        let p = picker.read(cx);
        if !p.open {
            return None;
        }
        let size = window.viewport_size();
        let at = p.anchor.map_or(
            gpui::point(size.width / 2. - px(MENU_W / 2.), size.height - px(72.)),
            |a| a - gpui::point(px(8.), px(10.)),
        );
        let weak = picker.downgrade();
        let trap = p.trap.clone();
        Some(
            gpui::deferred(
                div()
                    .id("env-menu-backdrop")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                        let _ = weak.update(cx, |p, cx| p.close(window, cx));
                    })
                    .modal_trap("env-menu-trap", &trap)
                    .child(
                        gpui::anchored()
                            .position(at)
                            .anchor(gpui::Anchor::BottomLeft)
                            .snap_to_window_with_margin(px(8.))
                            .child(
                                div().child(picker).with_animation(
                                    "env-menu-in",
                                    gpui::Animation::new(crate::ui::motion::FADE_FAST)
                                        .with_easing(crate::ui::motion::ease_out_quad),
                                    |el, t| el.opacity(t),
                                ),
                            ),
                    ),
            )
            .with_priority(2),
        )
    }

    /// Settings → Machines' typed name: saved and connected, as a picked device is.
    fn connect_typed(&mut self, _: &ConnectTyped, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = self.env.picker.clone() else {
            return;
        };
        let host = picker.read(cx).typed(cx);
        if !is_magicdns_name(&host) {
            picker.update(cx, |p, cx| {
                p.error = Some(
                    format!("“{host}” isn't a MagicDNS name. Use machine.tailnet.ts.net.").into(),
                );
                cx.notify();
            });
            return;
        }
        picker.update(cx, |p, cx| {
            p.error = None;
            p.clear_typed(window, cx)
        });
        if self.is_on(&host) {
            return; // already saved and on: typing it again changes nothing
        }
        self.toggle_linked(&ToggleLinkedEnvironment { host }, window, cx);
    }

    /// A connection to `host`, held until `RemoteEnv` checked its node (nothing is asked of it before).
    pub(super) fn dial(
        &self,
        host: &str,
        cx: &mut Context<Self>,
    ) -> Result<Entity<RemoteEnv>, SharedString> {
        let mut options = self.env.options.clone();
        options.approve_each_connection = true;
        let client = skyelab_client::Client::connect(host.to_owned(), options)
            .map_err(|e| SharedString::from(format!("can't start the connection: {e}")))?;
        let settings = self.env.settings_path.clone();
        Ok(cx.new(|cx| RemoteEnv::new(host.to_owned(), client, settings, cx)))
    }

    pub(super) fn trust_remote_node(
        &mut self,
        a: &TrustRemoteNode,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for env in self.linked_envs_of(&a.host, cx) {
            env.update(cx, |e, cx| e.trust(&a.node_id, cx));
        }
    }

    /// Retry: a fresh connection (its node and this device's approval checked again), the backoff starting over.
    fn retry_environment(
        &mut self,
        a: &RetryEnvironment,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_on(&a.host) {
            return;
        }
        let at = self
            .env
            .linked
            .iter()
            .position(|l| l.env.read(cx).host.eq_ignore_ascii_case(&a.host));
        if let Some(at) = at {
            let env = self.env.linked[at].env.clone();
            if env.read(cx).state == crate::environment::ConnState::Connected {
                return; // nothing to retry
            }
            // Its open pages stay: they follow the new connection, keeping their rows. The cached rows stay too.
            self.env.linked.remove(at);
            env.update(cx, |env, _| env.drop_forwards());
            self.sync_linked(self.env.linked_hosts.clone(), window, cx);
            if let Some(new) = self.linked_envs_of(&a.host, cx).pop() {
                self.rebind_tabs(&env, &new, cx);
            } else {
                self.close_tabs_of(&env, window, cx);
            }
            return;
        }
        self.sync_linked(self.env.linked_hosts.clone(), window, cx);
    }

    /// Forget: the machine leaves the saved list, its connection and tabs close, and its cached rows go.
    fn forget_environment(
        &mut self,
        a: &ForgetEnvironment,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let host = a.host.clone();
        self.env.off.retain(|h| !h.eq_ignore_ascii_case(&host));
        let mut saved = self.env.linked_hosts.clone();
        saved.retain(|h| !h.eq_ignore_ascii_case(&host));
        self.sync_linked(saved, window, cx);
        crate::environment::forget_cache(&host, cx);
        self.save_env_settings(move |s| s.forget_environment(&host), cx);
    }

    /// Opens a new thread page on `host` in its project `id`. Its first message starts the thread there
    /// (`StartThread`), and that machine resolves the folder's account from its own bindings.
    pub(super) fn new_thread_on(
        &mut self,
        a: &NewThreadOn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(env) = self.linked_envs_of(&a.host, cx).pop() else {
            return;
        };
        if !env.read(cx).projects.iter().any(|p| p.id == a.id) {
            return;
        }
        let backend = self.backend.clone();
        let view = cx.new(|cx| ThreadView::remote(env, a.id, None, backend, window, cx));
        self.add_remote_tab(view, window, cx);
    }

    /// Shows thread `id` of `env`: its open view, else a new one.
    pub(super) fn open_thread_on(
        &mut self,
        env: Entity<RemoteEnv>,
        id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self.remote_tabs().into_iter().find(|t| {
            let t = t.read(cx);
            t.remote_thread_id() == Some(id) && t.remote_env() == Some(&env)
        }) {
            return self.show(Page::RemoteThread(tab.downgrade()), window, cx);
        }
        let Some(thread) = env.read(cx).threads.iter().find(|t| t.id == id).cloned() else {
            return;
        };
        let backend = self.backend.clone();
        let view = cx.new(|cx| {
            ThreadView::remote(
                env,
                thread.project_id,
                Some((thread.id, thread.title)),
                backend,
                window,
                cx,
            )
        });
        self.add_remote_tab(view, window, cx);
    }

    fn add_remote_tab(
        &mut self,
        view: Entity<ThreadView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Every other event names this machine's folders, scripts or store: none applies to another machine's thread.
        let sub = cx.subscribe(&view, |_, view, e: &ThreadViewEvent, cx| {
            if let ThreadViewEvent::RemoteStarted = e
                && let Some(env) = view.read(cx).remote_env().cloned()
            {
                env.update(cx, |e, cx| e.load_threads(cx));
            }
        });
        self.env.tabs.push((view.clone(), sub));
        self.show(Page::RemoteThread(view.downgrade()), window, cx);
    }

    /// The status bar's machines item: how many saved machines are on and connected. `None` with none saved.
    pub(crate) fn machines_status(&self, cx: &App) -> Option<(String, String, gpui::Hsla)> {
        if self.env.linked_hosts.is_empty() {
            return None;
        }
        let theme = cx.theme();
        // Every saved machine that is on, also one whose connection couldn't start.
        let states: Vec<(String, Option<crate::environment::ConnState>)> = self
            .env
            .linked_hosts
            .iter()
            .filter(|h| self.is_on(h))
            .map(|h| {
                let env = self.linked_envs_of(h, cx).pop();
                (h.clone(), env.map(|e| e.read(cx).state.clone()))
            })
            .collect();
        let up = states
            .iter()
            .filter(|(_, s)| *s == Some(crate::environment::ConnState::Connected))
            .count();
        let on = states.len();
        let text = match (on, up) {
            (0, _) => "Machines off".to_owned(),
            (1, 1) => "1 machine".to_owned(),
            (n, u) if n == u => format!("{n} machines"),
            (n, u) => format!("{u} of {n} machines"),
        };
        let mut detail: Vec<String> = states
            .iter()
            .map(|(h, s)| match s {
                Some(s) => format!("{h}: {}", s.label()),
                None => format!("{h}: not connected"),
            })
            .collect();
        detail.extend(self.env.off.iter().map(|h| format!("{h}: off")));
        let dot = match (on, up) {
            (0, _) => theme.muted_foreground,
            (n, u) if n == u => theme.success,
            _ => theme.warning,
        };
        Some((text, detail.join(" · "), dot))
    }

    pub(super) fn render_env_badge(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let (text, detail, dot) = self.machines_status(cx)?;
        Some(
            super::status_bar::status_item(
                "status-env",
                &text,
                text.clone(),
                format!("{text}. {detail}. Click to manage machines."),
                dot,
            )
            .on_click(|_, window, cx| {
                crate::workspace::dispatch(
                    Box::new(super::OpenSettingsSection {
                        section: crate::settings::Section::Machines,
                    }),
                    window,
                    cx,
                )
            }),
        )
    }
}
