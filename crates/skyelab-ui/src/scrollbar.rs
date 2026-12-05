//! [`Scrollbar`]: the overlay bar at a scroll area's right edge, and [`ScrollbarHandle`], the scroll it reads.

use super::ActiveTheme;
use super::scrollbar_motion::{self as motion, Entrance, IDLE, Visibility, Width, wants_visible};
use gpui::{
    App, Bounds, ContentMask, CursorStyle, Element, ElementId, EntityId, GlobalElementId, Hitbox,
    HitboxBehavior, Hsla, InspectorElementId, LayoutId, ListState, Pixels, Point, Position, Size,
    Style, Window, fill, point, px, relative, size,
};
use std::{cell::Cell, panic::Location, rc::Rc, time::Duration, time::Instant};

/// A scroll position the bar reads and sets.
pub trait ScrollbarHandle: 'static {
    /// The viewport the bar overlays.
    fn viewport_bounds(&self) -> Bounds<Pixels>;
    /// How far the content is scrolled: 0 at the top, negative below it.
    fn offset(&self) -> Point<Pixels>;
    fn set_offset(&self, offset: Point<Pixels>);
    /// The whole content, padding included.
    fn content_size(&self) -> Size<Pixels>;
    fn start_drag(&self) {}
    fn end_drag(&self) {}
}

impl ScrollbarHandle for ListState {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        ListState::viewport_bounds(self)
    }

    fn offset(&self) -> Point<Pixels> {
        self.scroll_px_offset_for_scrollbar()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.set_offset_from_scrollbar(offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        self.viewport_bounds().size + self.max_offset_for_scrollbar().into()
    }

    fn start_drag(&self) {
        self.scrollbar_drag_started();
    }

    fn end_drag(&self) {
        self.scrollbar_drag_ended();
    }
}

/// A plain scrolling div's handle (a Settings page): its laid-out bounds are the viewport.
impl ScrollbarHandle for gpui::ScrollHandle {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        gpui::ScrollHandle::offset(self)
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        gpui::ScrollHandle::set_offset(self, offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        let max = self.max_offset();
        self.bounds().size + gpui::size(max.x, max.y)
    }
}

const TRACK: Pixels = px(16.);
const THUMB: Pixels = px(6.);
const THUMB_HOT: Pixels = px(8.);
const INSET: Pixels = px(4.);
const MIN_THUMB: Pixels = px(48.);
/// A thumb drag redraws at most this often; the last move always lands.
const DRAG_FRAME: Duration = Duration::from_nanos(8_333_333);

/// The vertical overlay scrollbar over a scroll area. It fills its parent (absolutely placed) and reads the viewport
/// from `handle`, or from its own layout with [`Self::viewport_from_layout`].
pub struct Scrollbar {
    id: ElementId,
    pub(super) handle: Rc<dyn ScrollbarHandle>,
    layout_viewport: bool,
}

impl Scrollbar {
    #[track_caller]
    pub fn vertical<H: ScrollbarHandle + Clone>(handle: &H) -> Self {
        Self {
            id: ElementId::CodeLocation(*Location::caller()),
            handle: Rc::new(handle.clone()),
            layout_viewport: false,
        }
    }

    /// The bar's own bounds are the viewport, for an overlay that leaves out fixed headers.
    pub fn viewport_from_layout(mut self) -> Self {
        self.layout_viewport = true;
        self
    }
}

#[derive(Clone, Copy)]
pub(super) struct Inner {
    pub(super) hovered: bool,
    pub(super) on_thumb: bool,
    pub(super) dragged: bool,
    /// Where the thumb was grabbed, from its top.
    pub(super) grab: Pixels,
    pub(super) last_offset: Point<Pixels>,
    pub(super) last_activity: Option<Instant>,
    pub(super) last_update: Instant,
    pub(super) drag_update_scheduled: bool,
    pub(super) drag_generation: u64,
    pub(super) idle_timer_scheduled: bool,
    pub(super) visibility: Visibility,
    pub(super) width: Width,
}

impl Inner {
    fn new(now: Instant) -> Self {
        Self {
            hovered: false,
            on_thumb: false,
            dragged: false,
            grab: px(0.),
            last_offset: Point::default(),
            last_activity: None,
            last_update: now,
            drag_update_scheduled: false,
            drag_generation: 0,
            idle_timer_scheduled: false,
            visibility: Visibility::hidden(now),
            width: Width::new(now),
        }
    }

    pub(super) fn start_drag(&mut self, grab: Pixels, now: Instant) {
        self.dragged = true;
        self.grab = grab;
        self.last_update = now;
        self.drag_update_scheduled = false;
        self.drag_generation = self.drag_generation.wrapping_add(1);
    }

    pub(super) fn end_drag(&mut self, now: Instant) {
        self.dragged = false;
        self.drag_update_scheduled = false;
        self.drag_generation = self.drag_generation.wrapping_add(1);
        self.last_activity = Some(now);
    }
}

pub(super) type State = Rc<Cell<Inner>>;

/// The thumb's place along the track: one geometry for painting, track clicks and drags.
#[derive(Clone, Copy)]
pub(super) struct Geometry {
    origin: Pixels,
    inset: Pixels,
    pub(super) length: Pixels,
    travel: Pixels,
    extent: Pixels,
}

impl Geometry {
    fn new(origin: Pixels, track: Pixels, viewport: Pixels, content: Pixels) -> Self {
        let logical = (viewport / content * track).max(MIN_THUMB).min(track);
        let inset = INSET.clamp(px(0.), logical / 2.);
        Self {
            origin,
            inset,
            length: logical - inset * 2.,
            travel: track - logical,
            extent: content - viewport,
        }
    }

    fn start(self, offset: Pixels) -> Pixels {
        self.origin + self.inset + (-offset / self.extent).clamp(0., 1.) * self.travel
    }

    /// The offset that puts the thumb's `grab` point under `y`.
    pub(super) fn offset_at(
        self,
        y: Pixels,
        grab: Pixels,
        mut offset: Point<Pixels>,
    ) -> Point<Pixels> {
        if self.travel > px(0.) {
            let along = (y - self.origin - self.inset - grab) / self.travel;
            offset.y = -self.extent * along.clamp(0., 1.);
        }
        offset
    }
}

#[doc(hidden)]
pub struct Prepainted {
    hitbox: Hitbox,
    state: State,
    bar: Option<Bar>,
}

pub(super) struct Bar {
    pub(super) hitbox: Hitbox,
    track: Bounds<Pixels>,
    pub(super) thumb_hit: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
    thumb_color: Hsla,
    pub(super) geometry: Geometry,
    opacity: f32,
    position: f32,
    pub(super) visible: bool,
}

/// Redraws `view` for a drag move, at most once per `DRAG_FRAME`; a later trailing redraw carries the last move.
pub(super) fn notify_drag(
    state: &State,
    now: Instant,
    view: EntityId,
    window: &mut Window,
    cx: &mut App,
) {
    let mut inner = state.get();
    if inner.drag_update_scheduled {
        return;
    }
    let elapsed = now.saturating_duration_since(inner.last_update);
    if elapsed >= DRAG_FRAME {
        inner.last_update = now;
        state.set(inner);
        cx.notify(view);
        return;
    }
    inner.drag_update_scheduled = true;
    state.set(inner);
    let generation = inner.drag_generation;
    let state = state.clone();
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(DRAG_FRAME - elapsed).await;
            let mut inner = state.get();
            if !inner.drag_update_scheduled || inner.drag_generation != generation {
                return;
            }
            inner.drag_update_scheduled = false;
            inner.last_update = cx.background_executor().now();
            state.set(inner);
            cx.update(|_, cx| cx.notify(view)).ok();
        })
        .detach();
}

impl Element for Scrollbar {
    type RequestLayoutState = ();
    type PrepaintState = Prepainted;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: Position::Absolute,
            flex_grow: 1.,
            flex_shrink: 1.,
            size: size(relative(1.).into(), relative(1.).into()),
            ..Default::default()
        };
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        layout: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepainted {
        let bounds = if self.layout_viewport {
            layout
        } else {
            self.handle.viewport_bounds()
        };
        let hitbox = window.with_content_mask(Some(ContentMask { bounds }), |window| {
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        });
        let now = cx.background_executor().now();
        let id = id.expect("Scrollbar has an id");
        let state = window.with_element_state(id, |state: Option<State>, _| {
            let state = state.unwrap_or_else(|| Rc::new(Cell::new(Inner::new(now))));
            (state.clone(), state)
        });
        let mode = motion::mode(cx);
        let (enter, exit, expand) = motion::durations(mode, cx.reduce_motion());
        let mut inner = state.get();
        let offset = self.handle.offset();
        if offset != inner.last_offset {
            inner.last_offset = offset;
            inner.last_activity = Some(now);
        }
        let hovered = inner.hovered || inner.on_thumb;
        let showing = inner.visibility.sample(now).opacity > 0.;
        let visible = wants_visible(
            mode,
            hovered,
            inner.dragged,
            inner.last_activity,
            showing,
            now,
        );
        let entrance = Entrance::of(mode, inner.on_thumb);
        inner
            .visibility
            .set_visible(visible, entrance, (enter, exit), now);
        let shown = inner.visibility.sample(now);
        if shown.running {
            window.request_animation_frame();
        }
        if !hovered
            && !inner.dragged
            && !inner.idle_timer_scheduled
            && let Some(at) = inner.last_activity
            && now.saturating_duration_since(at) < IDLE
        {
            inner.idle_timer_scheduled = true;
            let (state, view) = (state.clone(), window.current_view());
            let delay = IDLE - now.saturating_duration_since(at);
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor().timer(delay).await;
                    let mut inner = state.get();
                    inner.idle_timer_scheduled = false;
                    state.set(inner);
                    cx.update(|_, cx| cx.notify(view)).ok();
                })
                .detach();
        }
        let viewport = hitbox.size.height;
        let content = self.handle.content_size().height;
        let bar = (content > viewport).then(|| {
            let theme = ActiveTheme::theme(cx);
            let (color, width) = if inner.dragged || inner.on_thumb {
                (theme.scrollbar_thumb_hover, THUMB_HOT)
            } else {
                (theme.scrollbar_thumb, THUMB)
            };
            let (width, running) = inner.width.set_target(width, expand, now);
            if running {
                window.request_animation_frame();
            }
            let track = Bounds::new(
                point(hitbox.origin.x + hitbox.size.width - TRACK, hitbox.origin.y),
                size(TRACK, viewport),
            );
            let geometry = Geometry::new(track.origin.y, viewport, viewport, content);
            let top = geometry.start(offset.y);
            let right = track.origin.x + TRACK - INSET;
            let thumb_hit = Bounds::new(point(right - TRACK, top), size(TRACK, geometry.length));
            let thumb = Bounds::new(point(right - width, top), size(width, geometry.length));
            let hitbox = window.with_content_mask(Some(ContentMask { bounds: track }), |window| {
                window.insert_hitbox(track, HitboxBehavior::Normal)
            });
            Bar {
                hitbox,
                track,
                thumb_hit,
                thumb,
                thumb_color: color,
                geometry,
                opacity: shown.opacity,
                position: shown.position,
                visible: visible || shown.opacity > 0.,
            }
        });
        state.set(inner);
        Prepainted { hitbox, state, bar }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        prepainted: &mut Prepainted,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(bar) = prepainted.bar.take() else {
            return;
        };
        let view = window.current_view();
        let area = prepainted.hitbox.bounds;
        let mode = motion::mode(cx);
        let theme = ActiveTheme::theme(cx);
        let slide = point(TRACK * (1. - bar.position.clamp(0., 1.)), px(0.));
        let track_color = theme.scrollbar.opacity(bar.opacity);
        let thumb_color = bar.thumb_color.opacity(bar.opacity);
        let radius = theme
            .radius
            .min(bar.thumb.size.width / 2.)
            .min(bar.thumb.size.height / 2.);
        window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
            window.set_cursor_style(CursorStyle::default(), &bar.hitbox);
            window.paint_layer(|window| {
                window.paint_quad(fill(bar.track + slide, track_color));
                window.paint_quad(fill(bar.thumb + slide, thumb_color).corner_radii(radius));
            });
            self.listen(&bar, area, mode, &prepainted.state, view, window);
        });
    }
}
