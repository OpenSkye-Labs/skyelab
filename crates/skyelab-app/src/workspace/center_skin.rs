//! Our dock skin (`ui::dock::Skin`), except that the center panel and side chat panels are drawn uncached. The skin draws
//! every panel as a cached view, and a cached view that misses its cache builds its whole subtree again (GPUI sets
//! `window.refreshing`). The composer's text area is a view, so each caret blink dirtied its panel and rebuilt every
//! timeline row. Uncached, these panels cache what they need themselves: a thread page's timeline is a cached view
//! (`timeline_view.rs`), and the center's other pages are drawn cached by `Center` (docs/gpui/redraw.md).
//!
//! A dock that closes (the sidebar, the tools dock, the terminal) collapses on Rex's spring (`ui::motion::SPRING`)
//! instead of vanishing: every close calls [`DockAreaRenderer::start_close`] (the dock's `toggle_dock`), the dock asks
//! [`DockAreaRenderer::closed_dock_extent`] how much of a closed dock to draw, and this skin answers with the
//! spring's last value until it settles. A drag that closes a dock stays with the pointer. Opening doesn't slide (Rex's
//! lands most of the way on its first frame); the content fades in over `FADE_FAST` instead, not with Reduce Motion.
//!
//! The sidebar's edge also hides it (T3's rail): the dock clamps the drag at the minimum width, and past
//! [`HIDE_BELOW`] the sidebar fades; releasing there hides it through the toggle (`Workspace::hide_sidebar_from_drag`).

use crate::ui::A11yScrollArea as _;
use crate::ui::dock::{
    DockAreaRenderer, DockContext, DockPlacement, Skin, TabGroupContext, TabGroupRenderer,
};
use gpui::{
    AnyElement, AnyView, App, Bounds, Div, EntityId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Stateful, WeakEntity, Window, canvas, div, prelude::*,
};
use std::cell::Cell;
use std::rc::Rc;

/// T3 hides its sidebar once the pointer is under a quarter of the minimum width (`SIDEBAR_COLLAPSE_DRAG_RATIO`).
pub(super) const HIDE_BELOW: Pixels = gpui::px(25.); // a quarter of the dock's PANEL_MIN_SIZE (100 px)

/// A drag of the sidebar's edge: the width it had when pressed, and whether a release now hides it.
#[derive(Clone, Copy, Default)]
pub(super) struct SidebarDrag {
    pub start: Option<Pixels>,
    pub hide: bool,
}

/// [`Skin`] with the panel `center` and every side chat panel drawn uncached.
pub(super) struct CenterSkin {
    pub skin: Rc<Skin>,
    pub center: EntityId,
    /// Left, right, bottom: the extent each dock was last drawn at, and its size when last open.
    pub drawn: [Cell<Drawn>; 3],
    pub sidebar_drag: Rc<Cell<SidebarDrag>>,
    workspace: WeakEntity<super::Workspace>,
    /// Past the window's first frame (`None`: no dock drawn yet): a dock not drawn before (closed since the window
    /// opened) fades in only after it, so the docks open at launch don't.
    started: Rc<Cell<Option<bool>>>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Drawn {
    /// Only while the dock closes: an open dock reports the skin's closed extent (0), which a resize drag also reads.
    extent: Option<Pixels>,
    open: Pixels,
    /// Whether the last frame drew the dock open (`None`: not drawn yet, so the window's first frame doesn't fade).
    shown: Option<bool>,
    /// When the dock last opened: it fades in over `FADE_FAST` (#238).
    opened: Option<crate::ui::motion::Appeared>,
}

/// An opening dock's content, fading in from `opened` (on the animation clock). A plain div, no id, so the panels'
/// element ids (and their scroll and focus state) don't change when the fade starts or ends.
fn fade_in(
    at: DockPlacement,
    opened: Option<crate::ui::motion::Appeared>,
    docked: AnyElement,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let motion = crate::ui::motion::FADE_FAST;
    let since = opened.map(|o| crate::ui::motion::Appeared::now(cx).since(o));
    let Some(t) = since
        .filter(|s| *s < motion)
        .map(|s| s.as_secs_f32() / motion.as_secs_f32())
    else {
        return docked;
    };
    window.request_animation_frame();
    div()
        .debug_selector(move || format!("dock-opening-{}", at as u8))
        .size_full()
        .opacity(crate::ui::motion::ease_out_quad(t))
        .child(docked)
        .into_any_element()
}

/// The spring's key: one per dock.
fn extent_id(at: DockPlacement) -> gpui::ElementId {
    gpui::ElementId::NamedInteger("dock-extent".into(), at as u64)
}

impl CenterSkin {
    pub fn new(skin: Rc<Skin>, center: EntityId, workspace: WeakEntity<super::Workspace>) -> Self {
        Self {
            skin,
            center,
            drawn: Default::default(),
            sidebar_drag: Default::default(),
            workspace,
            started: Default::default(),
        }
    }

    /// The open sidebar, watching its edge drag: window listeners (capture phase, so the handle's own
    /// `stop_propagation` can't hide them) arm on a press on the handle and hide on a release past [`HIDE_BELOW`]
    /// that ends a drag (GPUI clears the active drag after the release's listeners).
    fn track_sidebar_drag(&self, width: Pixels, content: AnyElement) -> AnyElement {
        let drag = self.sidebar_drag.clone();
        let workspace = self.workspace.clone();
        let hide = drag.get().hide;
        div()
            .size_full()
            .relative()
            .child(
                div()
                    .size_full()
                    .when(hide, |d| d.opacity(0.35))
                    .child(content),
            )
            .child(
                canvas(
                    // Over the resize handle, not blocking it: a press there counts only when nothing (a dialog, a
                    // popover) covers the handle.
                    |bounds: Bounds<Pixels>, window, _| {
                        let strip = Bounds::from_corners(
                            gpui::point(
                                bounds.right() - crate::ui::dock::HANDLE_DEPTH,
                                bounds.top(),
                            ),
                            bounds.bottom_right(),
                        );
                        window.insert_hitbox(strip, gpui::HitboxBehavior::Normal)
                    },
                    move |bounds: Bounds<Pixels>, handle, window, _| {
                        let d = drag.clone();
                        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, _| {
                            let on_handle = handle.is_hovered_at(e.position, window);
                            if phase.capture() && e.button == MouseButton::Left && on_handle {
                                d.set(SidebarDrag {
                                    start: Some(width),
                                    hide: false,
                                });
                            }
                        });
                        let d = drag.clone();
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, _| {
                            let mut now = d.get();
                            let pressed = e.pressed_button == Some(MouseButton::Left);
                            if !phase.capture() || now.start.is_none() {
                                return;
                            }
                            if !pressed {
                                // The release never reached the window, and the skin ended the resize: disarm.
                                d.take();
                                window.refresh();
                                return;
                            }
                            let hide = e.position.x - bounds.left() < HIDE_BELOW;
                            if hide != now.hide {
                                now.hide = hide;
                                d.set(now);
                                window.refresh();
                            }
                        });
                        let d = drag;
                        let workspace = workspace.clone();
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                            if !phase.capture() {
                                return;
                            }
                            let SidebarDrag { start, hide } = d.take();
                            // Only a real drag of the handle: a press with no drag (under a dialog, say) never hides.
                            if let (Some(width), true, true) = (start, hide, cx.has_active_drag()) {
                                let workspace = workspace.clone();
                                // After the skin's own release handler, which settles the drag.
                                window.defer(cx, move |window, cx| {
                                    _ = workspace.update(cx, |ws, cx| {
                                        ws.hide_sidebar_from_drag(width, window, cx)
                                    });
                                });
                            }
                        });
                    },
                )
                // `inset_0`: an absolute box with no offsets keeps its place in the flow, below the content.
                .absolute()
                .inset_0(),
            )
            .into_any_element()
    }

    /// The dock at `at` is closing (the dock calls this for every close): collapse it from its open size, unless
    /// motion is reduced.
    fn collapse(&self, at: DockPlacement, cx: &App) {
        if let Some(cell) = self.drawn(at) {
            let mut drawn = cell.get();
            if !cx.reduce_motion() && drawn.open > Pixels::ZERO {
                drawn.extent = Some(drawn.open);
                cell.set(drawn);
            }
        }
    }

    fn drawn(&self, at: DockPlacement) -> Option<&Cell<Drawn>> {
        match at {
            DockPlacement::Left => Some(&self.drawn[0]),
            DockPlacement::Right => Some(&self.drawn[1]),
            DockPlacement::Bottom => Some(&self.drawn[2]),
            DockPlacement::Center => None,
        }
    }

    /// A closing dock: its content held at the size it had open, pinned to the edge beside the center and clipped
    /// by the dock's box, so it slides out without laying out (or resizing a terminal) on every frame.
    fn render_closing(
        &self,
        at: DockPlacement,
        cell: &Cell<Drawn>,
        content: AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let mut drawn = cell.get();
        let closed = self.skin.closed_dock_extent(at);
        let now = crate::ui::motion::spring(
            extent_id(at),
            closed,
            crate::ui::motion::SPRING_PX,
            window,
            cx,
        );
        drawn.extent = (now > closed).then_some(now);
        if drawn.extent.is_none() {
            // The dock sized this frame from the last value; one more frame draws the closed extent.
            window.request_animation_frame();
        }
        cell.set(drawn);
        let open = drawn.open;
        div()
            .debug_selector(move || format!("dock-closing-{}", at as u8))
            .size_full()
            .relative()
            .child(
                div()
                    .absolute()
                    .map(|d| match at {
                        DockPlacement::Left => d.top_0().bottom_0().right_0().w(open),
                        DockPlacement::Right => d.top_0().bottom_0().left_0().w(open),
                        _ => d.left_0().right_0().top_0().h(open),
                    })
                    .child(content),
            )
            .into_any_element()
    }
}

impl DockAreaRenderer for CenterSkin {
    fn start_close(&self, at: DockPlacement, cx: &App) {
        self.collapse(at, cx);
    }
    fn closed_dock_extent(&self, placement: DockPlacement) -> Pixels {
        let closed = self.skin.closed_dock_extent(placement);
        self.drawn(placement)
            .and_then(|d| d.get().extent)
            .map_or(closed, |e| e.max(closed))
    }
    fn render_dock(
        &self,
        dock: &DockContext,
        content: AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let at = dock.placement();
        if self.started.get().is_none() {
            self.started.set(Some(false));
            let started = self.started.clone();
            window.on_next_frame(move |_, _| started.set(Some(true)));
        }
        let Some(cell) = self.drawn(at) else {
            return self.skin.render_dock(dock, content, window, cx);
        };
        if dock.is_open() {
            let size = dock.size();
            // The spring sits on the open size (no travel while open, so a resize drag never lags), and a close
            // starts from it.
            crate::ui::motion::spring(
                extent_id(at),
                size,
                crate::ui::motion::SPRING_PX.with_travel(false),
                window,
                cx,
            );
            let was = cell.get();
            let closed = match was.shown {
                Some(shown) => !shown,
                None => self.started.get() == Some(true),
            };
            let opened = match closed && !cx.reduce_motion() {
                true => Some(crate::ui::motion::Appeared::now(cx)),
                false => was.opened,
            };
            cell.set(Drawn {
                extent: None,
                open: size,
                shown: Some(true),
                opened,
            });
            let docked = fade_in(
                at,
                opened,
                self.skin.render_dock(dock, content, window, cx),
                window,
                cx,
            );
            if at == DockPlacement::Left {
                return self.track_sidebar_drag(size, docked);
            }
            return docked;
        }
        cell.set(Drawn {
            shown: Some(false),
            ..cell.get()
        });
        if cell.get().extent.is_some() {
            return self.render_closing(at, cell, content, window, cx);
        }
        self.skin.render_dock(dock, content, window, cx)
    }
    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(CenterTabs {
            tabs: self.skin.tab_group_renderer(),
            center: self.center,
            workspace: self.workspace.clone(),
        })
    }
}

struct CenterTabs {
    tabs: Rc<dyn TabGroupRenderer>,
    center: EntityId,
    workspace: WeakEntity<super::Workspace>,
}

impl TabGroupRenderer for CenterTabs {
    fn frame(&self, group: &TabGroupContext, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        self.tabs.frame(group, window, cx)
    }
    fn content_frame(
        &self,
        group: &TabGroupContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        self.tabs.content_frame(group, window, cx)
    }
    fn render_tab_bar(
        &self,
        group: &TabGroupContext,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let bar = self.tabs.render_tab_bar(group, window, cx);
        // Windows: the right dock's tab bar is the top row's end there, so it leaves the caption buttons room. Only the
        // right dock holds the Surfaces panel; a zoomed group fills the window, so it reaches them too.
        let bar = if crate::ui::window_controls::drawn()
            && (group.is_zoomed()
                || group
                    .panels()
                    .iter()
                    .any(|p| p.panel_name(cx) == "Surfaces"))
        {
            div()
                .w_full()
                .pr(crate::ui::window_controls::WINDOW_CONTROLS_W)
                .bg(crate::ui::ActiveTheme::theme(cx).tab_bar)
                .child(bar)
                .into_any_element()
        } else {
            bar
        };
        // macOS: a zoomed group fills the window, so its bar starts under the traffic lights: leave them room.
        let bar = if super::MAC && group.is_zoomed() {
            div()
                .w_full()
                .flex()
                .pl(crate::ui::MAC_TOP_PAD + gpui::px(8.))
                .bg(crate::ui::ActiveTheme::theme(cx).tab_bar)
                .debug_selector(|| "zoomed-tab-bar".into())
                .child(div().flex_1().min_w_0().child(bar))
                .into_any_element()
        } else {
            bar
        };
        let Some(active) = group
            .active_panel()
            .cloned()
            .filter(|_| !group.is_collapsed())
        else {
            return bar;
        };
        // A press on a tab focuses the tab, and the dock's `select_tab` moves focus into the panel only when the tab
        // changes: a click on the tab already shown left the keys (mod+F, Esc) outside the panel. The bar's toolbar
        // occludes, so its menu keeps the focus it takes.
        let panels = group.panels().to_vec();
        super::tab_context_menu::attach_tab_bar(
            div().w_full().flex_shrink_0().child(bar).on_mouse_up(
                MouseButton::Left,
                move |_, window, cx| {
                    let held = panels.iter().any(|p| {
                        let h = p.focus_handle(cx);
                        h.is_focused(window) || h.contains_focused(window, cx)
                    });
                    if !held {
                        active.focus_handle(cx).focus(window, cx);
                    }
                },
            ),
            group,
            &self.workspace,
            cx,
        )
        .into_any_element()
    }
    fn render_active_panel(
        &self,
        panel: AnyView,
        group: &TabGroupContext,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        // A side chat is a thread page too: its composer blinks under the right dock's panel.
        let thread_page = panel.entity_id() == self.center
            || panel
                .clone()
                .downcast::<super::side_chat::SideChatPanel>()
                .is_ok();
        if !thread_page || group.is_collapsed() {
            return self.tabs.render_active_panel(panel, group, window, cx);
        }
        // The skin's box (`render_active_panel` in `ui/dock/tabs.rs`) around the view, not cached.
        div()
            .id("tab-content")
            .overflow_y_scroll()
            .a11y_scroll_area()
            .overflow_x_hidden()
            .flex_1()
            .child(div().absolute().size_full().child(panel))
            .into_any_element()
    }
}
