//! Toasts, after Rex: a toast fades in where it lands over [`motion::FADE`] (ease-out quad, no slide) and leaves at
//! once. gpui-component's notifications slide 96 px over 400 ms with fixed timings, so SkyeLab keeps its own layer;
//! clippy bans theirs. The stack sits top right under the header, as in T3, newest on top. A toast hides after
//! [`AUTOHIDE`], or [`ACTION_LIFETIME`] when it has an action, counted only while its window is in front (T3's
//! visible time) and held while the pointer is on it; [`Toast::live_while`] closes it sooner. [`push_system`] is the OS notification for a window
//! that isn't in front (no in-app toast).

use super::{Button, HEADER_H, META, RADIUS_LG, SkyeIcon, icon_button, motion};
use crate::ActiveTheme as _;
use crate::{Icon, h_flex, v_flex};
use gpui::{
    Animation, AnimationExt as _, AnyWindowHandle, App, AppContext as _, Context, Entity,
    FontWeight, Global, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, SystemNotification,
    SystemNotificationResponse, Task, Window, WindowId, deferred, div, prelude::FluentBuilder as _,
    px,
};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

/// How long a toast without an action stays (gpui-component's was 5 s too).
pub const AUTOHIDE: Duration = Duration::from_secs(5);
/// How long a toast with an action (Undo, Restart) stays: T3's git action toasts' visible time.
pub const ACTION_LIFETIME: Duration = Duration::from_secs(10);
/// How often a shown toast checks its clock, the pointer and [`Toast::live_while`].
const TICK: Duration = Duration::from_millis(250);
/// T3's toast width (`max-w-90`).
const WIDTH: f32 = 360.;
/// The most toasts shown at once; an older one goes when a newer one would pass it.
const MAX: usize = 5;

/// A toast's click, action or close handler.
pub type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
/// Whether a toast's action still applies.
type Live = Rc<dyn Fn(&App) -> bool>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Plain,
    Info,
    Success,
    Warning,
    Error,
}

/// One toast: a message, optionally a title, a kind's icon, one action button and a click handler.
#[derive(Clone)]
pub struct Toast {
    kind: Kind,
    title: Option<SharedString>,
    message: SharedString,
    action: Option<(SharedString, Handler)>,
    on_click: Option<Handler>,
    key: Option<SharedString>,
    autohide: bool,
    live: Option<Live>,
}

impl Toast {
    pub fn new(message: impl Into<SharedString>) -> Self {
        Self {
            kind: Kind::Plain,
            title: None,
            message: message.into(),
            action: None,
            on_click: None,
            key: None,
            autohide: true,
            live: None,
        }
    }
    pub fn info(message: impl Into<SharedString>) -> Self {
        Self::new(message).kind(Kind::Info)
    }
    pub fn success(message: impl Into<SharedString>) -> Self {
        Self::new(message).kind(Kind::Success)
    }
    pub fn warning(message: impl Into<SharedString>) -> Self {
        Self::new(message).kind(Kind::Warning)
    }
    pub fn error(message: impl Into<SharedString>) -> Self {
        Self::new(message).kind(Kind::Error)
    }
    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }
    /// A button (Undo, Restart) that runs `f` and closes the toast. A toast with one stays [`ACTION_LIFETIME`].
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(f)));
        self
    }
    /// Whether it hides after its lifetime (on by default); off, it stays until closed or no longer live.
    pub fn autohide(mut self, autohide: bool) -> Self {
        self.autohide = autohide;
        self
    }
    /// Closes the toast once `f` says its action no longer applies (an Undo whose change was overtaken), checked
    /// every [`TICK`].
    pub fn live_while(mut self, f: impl Fn(&App) -> bool + 'static) -> Self {
        self.live = Some(Rc::new(f));
        self
    }
    /// A click anywhere on the toast runs `f` and closes it.
    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
    /// A toast pushed with the key of one still shown replaces it in place.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }
}

struct Shown {
    id: u64,
    toast: Toast,
    _hide: Option<Task<()>>,
}

/// A window's toasts, newest last.
#[derive(Default)]
pub struct ToastList {
    shown: Vec<Shown>,
    next: u64,
    hovered: Option<u64>,
}

impl ToastList {
    fn push(&mut self, toast: Toast, window: AnyWindowHandle, cx: &mut Context<Self>) {
        let at = toast.key.as_ref().and_then(|k| {
            self.shown
                .iter()
                .position(|s| s.toast.key.as_ref() == Some(k))
        });
        // A replaced toast keeps its id: it swaps in place, without fading in again.
        let id = match at {
            Some(ix) => self.shown.remove(ix).id,
            None => {
                self.next += 1;
                self.next
            }
        };
        let lifetime = toast.autohide.then_some(if toast.action.is_some() {
            ACTION_LIFETIME
        } else {
            AUTOHIDE
        });
        let live = toast.live.clone();
        let hide = (lifetime.is_some() || live.is_some()).then(|| {
            cx.spawn(async move |this, cx| {
                let mut seen = Duration::ZERO;
                let mut last = cx.background_executor().now();
                loop {
                    cx.background_executor().timer(TICK).await;
                    // By the clock, not by ticks: a wakeup can come late (a busy frame, a test's clock jump).
                    let now = cx.background_executor().now();
                    // A closed window never comes to the front again: its toasts end with it.
                    let (open, front) = cx.update(|cx| {
                        (
                            cx.windows().contains(&window),
                            cx.active_window() == Some(window),
                        )
                    });
                    if !open {
                        return;
                    }
                    // The app's key window (gpui's test windows never say `is_window_active`). The time since the
                    // last tick counts only if it is in front now: one tick of slack either way.
                    if front {
                        seen += now - last;
                    }
                    last = now;
                    let Ok(go) = this.update(cx, |l, cx| {
                        let stale = live.as_ref().is_some_and(|f| !f(cx));
                        // The pointer on it holds it past its time, never past a stale action.
                        let over = lifetime.is_some_and(|t| seen >= t) && l.hovered != Some(id);
                        stale || over
                    }) else {
                        return;
                    };
                    if go {
                        let _ = this.update(cx, |l, cx| l.dismiss(id, cx));
                        return;
                    }
                }
            })
        });
        self.shown.push(Shown {
            id,
            toast,
            _hide: hide,
        });
        if self.shown.len() > MAX {
            self.shown.remove(0);
        }
        cx.notify();
    }

    fn dismiss(&mut self, id: u64, cx: &mut Context<Self>) {
        self.shown.retain(|s| s.id != id);
        if self.hovered == Some(id) {
            self.hovered = None;
        }
        cx.notify();
    }
}

impl Render for ToastList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = cx.entity().downgrade();
        let dark = cx.theme().is_dark();
        v_flex().gap_2().children(self.shown.iter().rev().map(|s| {
            let id = s.id;
            let close: Handler = {
                let list = list.clone();
                Rc::new(move |_, cx| {
                    let _ = list.update(cx, |l, cx| l.dismiss(id, cx));
                })
            };
            let on_click = s.toast.on_click.clone();
            let hover = list.clone();
            card_sized(id, &s.toast, None, close.clone(), cx)
                .on_hover(move |on, _, cx| {
                    let _ = hover.update(cx, |l, _| {
                        if *on {
                            l.hovered = Some(id);
                        } else if l.hovered == Some(id) {
                            l.hovered = None;
                        }
                    });
                })
                .when_some(on_click, |el, f| {
                    el.cursor_pointer().on_click(move |_, window, cx| {
                        close(window, cx);
                        f(window, cx);
                    })
                })
                .with_animation(
                    ("toast-in", id),
                    Animation::new(motion::FADE).with_easing(motion::ease_out_quad),
                    // GPUI paints a shadow under the card with no group compositing, so a half-faded card shows
                    // it through: the shadow follows the cube of the fade (gpui-component does the same).
                    move |el, t| {
                        el.opacity(t)
                            .shadow(motion::overlay_shadow(t * t * t, dark))
                    },
                )
        }))
    }
}

fn tint(kind: Kind, cx: &App) -> Option<(SkyeIcon, Hsla)> {
    let t = cx.theme();
    match kind {
        Kind::Plain => None,
        Kind::Info => Some((SkyeIcon::Info, t.info)),
        Kind::Success => Some((SkyeIcon::CircleCheck, t.success)),
        Kind::Warning => Some((SkyeIcon::TriangleAlert, t.warning)),
        Kind::Error => Some((SkyeIcon::CircleX, t.danger)),
    }
}

/// The toast's card: the kind's icon, title and message, the action, and a close button. `close` removes it; the
/// gallery passes a no-op.
pub fn card(id: u64, toast: &Toast, close: Handler, cx: &App) -> gpui::Stateful<gpui::Div> {
    card_sized(id, toast, Some(px(WIDTH)), close, cx)
}

fn card_sized(
    id: u64,
    toast: &Toast,
    // `None`: the layer's width.
    width: Option<Pixels>,
    close: Handler,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let dark = theme.is_dark();
    let group = SharedString::from(format!("toast-{id}"));
    let a11y_label = match &toast.title {
        Some(t) => format!("{t}: {}", toast.message),
        None => toast.message.to_string(),
    };
    let role = if toast.kind == Kind::Error {
        gpui::accesskit::Role::Alert
    } else if toast.on_click.is_some() {
        gpui::accesskit::Role::Button
    } else {
        gpui::accesskit::Role::Status
    };
    h_flex()
        .id(("toast", id))
        .role(role)
        .aria_label(a11y_label)
        .accessibility_id(format!("toast-{id}"))
        .debug_selector(move || format!("toast-{id}"))
        .group(group.clone())
        .occlude()
        .map(|el| match width {
            Some(w) => el.w(w),
            None => el.w_full(),
        })
        .items_start()
        .gap_2p5()
        .pl_4()
        .pr_2()
        .py_3()
        .rounded(RADIUS_LG)
        .border_1()
        // On true-black dark canvases a black drop shadow vanishes, so use the slightly stronger `input` hairline.
        .border_color(if dark { theme.input } else { theme.border })
        .bg(theme.popover)
        .text_color(theme.popover_foreground)
        .shadow(motion::overlay_shadow(1., dark))
        .when_some(tint(toast.kind, cx), |el, (icon, color)| {
            el.child(
                div()
                    .pt(px(2.))
                    .child(Icon::new(icon).size_4().text_color(color)),
            )
        })
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .when_some(toast.title.clone(), |el, title| {
                    el.child(div().font_weight(FontWeight::MEDIUM).child(title))
                })
                .child(
                    div()
                        .when(toast.title.is_some(), |d| {
                            d.text_size(META).text_color(theme.muted_foreground)
                        })
                        .child(toast.message.clone()),
                ),
        )
        .when_some(toast.action.clone(), |el, (label, f)| {
            let close = close.clone();
            el.child(
                div().debug_selector(|| "toast-action".into()).child(
                    Button::new(("toast-action", id))
                        .xsmall()
                        .label(label)
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            close(window, cx);
                            f(window, cx);
                        }),
                ),
            )
        })
        .child(
            // Subtle at rest instead of `.invisible()`, so keyboard users can always tab to Close.
            div()
                .opacity(0.6)
                .group_hover(group, |s| s.opacity(1.))
                .child(
                    icon_button(("toast-close", id), SkyeIcon::X)
                        .xsmall()
                        .tooltip("Close")
                        // Not "Close": that is the window's own close button in the same tree.
                        .accessibility_label("Dismiss notification")
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            close(window, cx);
                        }),
                ),
        )
}

/// Each window's toast list, made on its first toast.
#[derive(Default)]
struct Layers(HashMap<WindowId, Entity<ToastList>>);
impl Global for Layers {}

/// Shows `toast` in `window`'s stack.
pub fn push(window: &mut Window, toast: Toast, cx: &mut App) {
    let here = window.window_handle().window_id();
    // The window being updated isn't in `cx.windows()` right now, so it is kept by id.
    let live: Vec<WindowId> = cx.windows().iter().map(|w| w.window_id()).collect();
    let layers = &mut cx.default_global::<Layers>().0;
    layers.retain(|id, _| *id == here || live.contains(id));
    let list = match layers.get(&here) {
        Some(list) => list.clone(),
        None => {
            let list = cx.new(|_| ToastList::default());
            cx.default_global::<Layers>().0.insert(here, list.clone());
            // The view drawing `layer` has to draw once to pick the new list up.
            window.refresh();
            list
        }
    };
    let handle = window.window_handle();
    list.update(cx, |l, cx| l.push(toast, handle, cx));
}

/// The window's toast stack, for its root view to draw last. `None` until the window's first toast.
pub fn layer(window: &Window, cx: &App) -> Option<impl IntoElement + use<>> {
    layer_at(window, px(0.), cx)
}

/// [`layer`], with the stack's right edge `right` in from the window's (16 px more): the workspace keeps it off its
/// right dock and the details card, whose controls it would cover.
pub fn layer_at(window: &Window, right: Pixels, cx: &App) -> Option<impl IntoElement + use<>> {
    let list = cx
        .try_global::<Layers>()?
        .0
        .get(&window.window_handle().window_id())?
        .clone();
    Some(
        // Above dialogs (gpui-component's are 10 + their index), as its toasts were.
        deferred(
            div()
                .absolute()
                .top(HEADER_H + px(16.))
                .right(right + px(16.))
                .w((window.viewport_size().width - right - px(32.))
                    .max(px(200.))
                    .min(px(WIDTH)))
                .child(list),
        )
        .with_priority(100),
    )
}

/// The messages shown in `window`, newest last (tests).
#[cfg(any(test, feature = "test-support"))]
pub fn shown(window: &Window, cx: &App) -> Vec<SharedString> {
    cx.try_global::<Layers>()
        .and_then(|l| l.0.get(&window.window_handle().window_id()))
        .map(|l| {
            l.read(cx)
                .shown
                .iter()
                .map(|s| s.toast.message.clone())
                .collect()
        })
        .unwrap_or_default()
}

const SYSTEM_TAG: &str = "skyelab/notification/";
/// Older ones only bring the app forward when clicked.
const CLICKABLE_NOTIFICATIONS: usize = 100;

struct Posted {
    tag: SharedString,
    window: AnyWindowHandle,
    on_click: Option<Handler>,
}

/// Oldest first.
#[derive(Default)]
struct SystemNotes {
    next: u64,
    posted: Vec<Posted>,
}

impl Global for SystemNotes {}

/// An OS notification for a window that isn't in front: no in-app toast (the user isn't looking). A click on it
/// brings the window forward and runs the toast's click handler; a toast with the same key replaces it.
pub fn push_system(window: &mut Window, toast: Toast, cx: &mut App) {
    let (title, body) = match toast.title {
        Some(title) => (title, toast.message),
        None => (toast.message, SharedString::default()),
    };
    let notes = cx.default_global::<SystemNotes>();
    let tag: SharedString = match toast.key {
        Some(key) => format!("{SYSTEM_TAG}key/{key}"),
        None => {
            notes.next += 1;
            // With the process id: a notification left over from an earlier run never matches a new one.
            format!("{SYSTEM_TAG}n/{}-{}", std::process::id(), notes.next)
        }
    }
    .into();
    notes.posted.retain(|p| p.tag != tag);
    notes.posted.push(Posted {
        tag: tag.clone(),
        window: window.window_handle(),
        on_click: toast.on_click,
    });
    let extra = notes.posted.len().saturating_sub(CLICKABLE_NOTIFICATIONS);
    notes.posted.drain(..extra);
    cx.show_system_notification(SystemNotification {
        tag,
        title,
        body,
        actions: Vec::new(),
    });
}

/// Answers clicks on our OS notifications. GPUI keeps one handler, the last registered: call it after
/// gpui-component's init (`ui::init` does).
pub fn init_system(cx: &mut App) {
    cx.on_system_notification_response(on_system_click);
}

fn on_system_click(response: SystemNotificationResponse, cx: &mut App) {
    if !response.tag.starts_with(SYSTEM_TAG) {
        return;
    }
    cx.dismiss_system_notification(&response.tag).detach();
    cx.activate(true);
    let notes = cx.default_global::<SystemNotes>();
    let Some(ix) = notes.posted.iter().position(|p| p.tag == response.tag) else {
        return;
    };
    let Posted {
        window, on_click, ..
    } = notes.posted.remove(ix);
    // Err: the window closed since; the app still came forward.
    let _ = window.update(cx, |_, window, cx| {
        window.activate_window();
        if let Some(f) = on_click {
            f(window, cx);
        }
    });
}
