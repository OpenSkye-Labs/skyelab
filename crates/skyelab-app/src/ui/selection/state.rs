use super::band;
use gpui::{
    App, Bounds, FocusHandle, GlobalElementId, Hitbox, Pixels, Point, SharedString, TextLayout,
    Window,
};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use unit::{Held, inside_text};

mod unit;

/// One laid-out text of an item: a whole `SelectableText`, or one piece of a markdown reply.
pub struct Run {
    pub text: SharedString,
    pub layout: TextLayout,
    /// The table cell the run sits in: a selection that starts in a cell stays in it.
    pub cell: Option<Bounds<Pixels>>,
    /// Runs of one paragraph share a group: a triple click selects the group.
    pub group: usize,
    /// One piece of an inline flow: a triple click there copies through the item's copy function, as gpui-base's
    /// flow does; on plain text it copies the text itself.
    pub flow: bool,
}

/// What an item's copy function is given: each run's selected range, and the selection's two ends in the window as
/// its runs read them (held inside a table cell when it started in one).
pub struct Picked<'a> {
    pub ranges: &'a [Option<Range<usize>>],
    pub band: Option<(Point<Pixels>, Point<Pixels>)>,
}

pub type CopyFn = Rc<dyn Fn(&Picked, &App) -> String>;

pub(super) struct Item {
    pub(super) key: GlobalElementId,
    pub(super) layer: usize,
    pub(super) runs: Vec<Run>,
    pub(super) copy: Option<CopyFn>,
    pub(super) bounds: Bounds<Pixels>,
    pub(super) hitbox: Hitbox,
}

#[derive(Clone)]
struct Endpoint {
    key: GlobalElementId,
    from_origin: Point<Pixels>,
    last_seen_at: Point<Pixels>,
}

pub struct State {
    pub(super) items: Vec<Item>,
    /// 0 for page text, 1 inside a dialog.
    pub(super) layer: usize,
    pub(super) active_layer: usize,
    anchor: Option<Endpoint>,
    cursor: Option<Endpoint>,
    pub(super) selecting: bool,
    pub(super) suppressed: bool,
    pub(super) press_ours: bool,
    pub(super) keeps: HashMap<GlobalElementId, Hitbox>,
    pub(super) focus: FocusHandle,
    /// What a double or triple click selected, which copies as it is (the clicked word or paragraph).
    unit_text: Option<String>,
    /// Whether the gesture touched text: one that never did leaves no selection when it ends (gpui-base's rule).
    hit_text: bool,
    /// Whether the press that set the anchor was on text.
    anchor_hit: bool,
    held: Option<Held>,
    pub(super) scroll: super::scroll::Scroll,
    /// The last selected text of each item the selection holds, by where it was drawn: one scrolled out of view
    /// (a long timeline is virtualized) stays in the copy, as gpui-base keeps a participant's last registration.
    kept: Vec<(GlobalElementId, Pixels, String)>,
    /// Where each item was drawn the frame before last: how far the content moved, for an end out of view.
    last_tops: Vec<(GlobalElementId, Pixels)>,
}

impl State {
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            items: Vec::new(),
            layer: 0,
            active_layer: 0,
            anchor: None,
            cursor: None,
            selecting: false,
            suppressed: false,
            press_ours: false,
            keeps: HashMap::new(),
            focus: cx.focus_handle(),
            unit_text: None,
            hit_text: false,
            anchor_hit: false,
            held: None,
            scroll: Default::default(),
            kept: Vec::new(),
            last_tops: Vec::new(),
        }
    }

    /// Each drawn item's selected text (`None`: it holds none) and top, for [`Self::frame_start`] to keep.
    pub(super) fn texts(&self, cx: &App) -> Vec<(GlobalElementId, Pixels, Option<String>)> {
        if self.anchor.is_none() || self.unit_text.is_some() {
            return Vec::new();
        }
        self.active()
            .map(|item| {
                (
                    item.key.clone(),
                    item.bounds.top(),
                    self.item_text(item, cx),
                )
            })
            .collect()
    }

    pub(super) fn frame_start(
        &mut self,
        active_layer: usize,
        last: Vec<(GlobalElementId, Pixels, Option<String>)>,
    ) {
        for (key, top, text) in last {
            self.kept.retain(|(k, ..)| *k != key);
            if let Some(text) = text {
                self.kept.push((key, top, text));
            }
        }
        self.follow_ends();
        self.last_tops = self
            .items
            .iter()
            .map(|i| (i.key.clone(), i.bounds.top()))
            .collect();
        self.items.clear();
        self.layer = 0;
        self.active_layer = active_layer;
    }

    /// An end whose text was drawn last frame takes its place there; one out of view moves as far as the drawn
    /// text did, so a selection whose start scrolled away still reaches it.
    fn follow_ends(&mut self) {
        let shift = self.items.iter().find_map(|i| {
            let (_, before) = self.last_tops.iter().find(|(k, _)| *k == i.key)?;
            Some(i.bounds.top() - *before)
        });
        for end in [self.anchor.as_mut(), self.cursor.as_mut()]
            .into_iter()
            .flatten()
        {
            match self.items.iter().find(|i| i.key == end.key) {
                Some(item) => end.last_seen_at = item.bounds.origin + end.from_origin,
                None => end.last_seen_at.y += shift.unwrap_or_default(),
            }
        }
    }

    pub(super) fn push(
        &mut self,
        key: GlobalElementId,
        bounds: Bounds<Pixels>,
        hitbox: Hitbox,
        runs: Vec<Run>,
        copy: Option<CopyFn>,
    ) {
        self.items.push(Item {
            key,
            layer: self.layer,
            runs,
            copy,
            bounds,
            hitbox,
        });
    }

    fn active(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|i| i.layer == self.active_layer)
    }

    pub(super) fn holds_text(&self) -> bool {
        self.active().next().is_some()
    }

    pub(super) fn on_text(&self, at: Point<Pixels>, window: &Window) -> bool {
        self.active()
            .any(|i| i.bounds.contains(&at) && i.hitbox.is_hovered(window))
    }

    /// Whether `at` is on a laid-out text of the item under it.
    fn on_run(&self, at: Point<Pixels>) -> bool {
        self.hit(at)
            .is_some_and(|i| i.runs.iter().any(|r| inside_text(r, at)))
    }

    /// The viewport a drag scrolls: between the nearest edges above and below the anchor's text that cut selectable
    /// text off (gpui-base's `auto_scroll_viewport`). `None` when nothing is cut off.
    pub(super) fn scroll_viewport(&self) -> Option<Bounds<Pixels>> {
        const NO_EDGE: Pixels = gpui::px(1e7);
        let anchor = self.anchor.as_ref()?;
        let mask = self
            .active()
            .find(|i| i.key == anchor.key)?
            .hitbox
            .content_mask
            .bounds;
        let (mut top, mut bottom) = (None::<Pixels>, None::<Pixels>);
        for item in self.active() {
            let m = item.hitbox.content_mask.bounds;
            if item.bounds.top() < m.top() && m.top() <= mask.top() {
                top = Some(top.map_or(m.top(), |t| t.max(m.top())));
            }
            if item.bounds.bottom() > m.bottom() && m.bottom() >= mask.bottom() {
                bottom = Some(bottom.map_or(m.bottom(), |b| b.min(m.bottom())));
            }
        }
        top.or(bottom)?;
        Some(Bounds::from_corners(
            gpui::point(mask.left(), top.unwrap_or(-NO_EDGE)),
            gpui::point(mask.right(), bottom.unwrap_or(NO_EDGE)),
        ))
    }

    /// Where the first text is drawn this frame: a drag's scroll has stalled while it stays put.
    pub(super) fn anchor_bounds(&self) -> Option<Bounds<Pixels>> {
        self.active().next().map(|i| i.bounds)
    }

    /// The gesture ended: one that touched no text selects nothing.
    pub(super) fn end(&mut self) -> bool {
        self.selecting = false;
        self.scroll.stop();
        !self.hit_text && self.clear()
    }

    pub(super) fn keeps_at(&self, window: &Window) -> bool {
        self.keeps.values().any(|h| h.is_hovered(window))
    }

    /// The smallest text under `at`.
    fn hit(&self, at: Point<Pixels>) -> Option<&Item> {
        let area = |b: &Bounds<Pixels>| f32::from(b.size.width) * f32::from(b.size.height);
        self.active()
            .filter(|i| i.bounds.contains(&at))
            .min_by(|a, b| area(&a.bounds).total_cmp(&area(&b.bounds)))
    }

    /// The text a press at `at` belongs to: the one under it, else the nearest above, else the first.
    fn endpoint(&self, at: Point<Pixels>) -> Option<Endpoint> {
        let hit = self.hit(at);
        let above = || {
            self.active()
                .filter(|i| i.bounds.top() <= at.y)
                .fold(None::<&Item>, |best, i| match best {
                    Some(b) if b.bounds.top() >= i.bounds.top() => Some(b),
                    _ => Some(i),
                })
        };
        let first = || {
            self.active().fold(None::<&Item>, |best, i| match best {
                Some(b) if b.bounds.top() <= i.bounds.top() => Some(b),
                _ => Some(i),
            })
        };
        let item = hit.or_else(above).or_else(first)?;
        Some(Endpoint {
            key: item.key.clone(),
            from_origin: at - item.bounds.origin,
            last_seen_at: at,
        })
    }

    fn resolve(&self, end: &Endpoint) -> Point<Pixels> {
        self.items
            .iter()
            .find(|i| i.key == end.key)
            .map_or(end.last_seen_at, |i| i.bounds.origin + end.from_origin)
    }

    pub(super) fn begin(&mut self, at: Point<Pixels>, extend: bool) {
        let anchor = self.anchor.take().filter(|_| extend);
        self.unit_text = None;
        let here = self.on_run(at);
        // A shift-click counts the anchor's own press and this one, not the drag between (gpui-base's rule).
        self.hit_text = here || (anchor.is_some() && self.anchor_hit);
        if anchor.is_none() {
            self.anchor_hit = here;
        }
        self.cursor = self.endpoint(at);
        let extending = anchor.is_some();
        self.anchor = anchor.or_else(|| self.cursor.clone());
        self.selecting = self.cursor.is_some();
        match self.held.clone() {
            Some(held) if extending => self.extend_unit(&held, at),
            _ => self.held = None,
        }
    }

    pub(super) fn extend_to(&mut self, at: Point<Pixels>) {
        if let Some(held) = self.held.clone() {
            return self.extend_unit(&held, at);
        }
        if let Some(end) = self.endpoint(at) {
            self.unit_text = None;
            self.hit_text |= self.on_run(at);
            self.cursor = Some(end);
        }
    }

    pub(super) fn clear(&mut self) -> bool {
        let had = self.anchor.is_some();
        self.unit_text = None;
        self.held = None;
        self.scroll.stop();
        self.kept.clear();
        self.anchor = None;
        self.cursor = None;
        self.selecting = false;
        had
    }

    pub(super) fn range_of(&self, key: &GlobalElementId, run: usize) -> Option<Range<usize>> {
        let item = self.active().find(|i| &i.key == key)?;
        self.ranges_in(item).into_iter().nth(run).flatten()
    }

    /// Each run's selected range: every character whose middle falls in the band between the ends. A selection that
    /// started in a table cell selects in that cell alone, its cursor held inside it.
    fn ranges_in(&self, item: &Item) -> Vec<Option<Range<usize>>> {
        let Some((a, c)) = self.band_in(item) else {
            return vec![None; item.runs.len()];
        };
        let cell = self.anchor_cell(item, a);
        item.runs
            .iter()
            .map(|r| {
                if cell.is_some() && r.cell != cell {
                    return None;
                }
                band::range_in(&r.text, &r.layout, a, c).filter(|r| !r.is_empty())
            })
            .collect()
    }

    /// The selection's ends as `item` reads them: a selection that started in one of its table cells keeps its
    /// cursor inside that cell.
    pub(super) fn band_in(&self, item: &Item) -> Option<(Point<Pixels>, Point<Pixels>)> {
        let ends = self.anchor.as_ref().zip(self.cursor.as_ref());
        let (a, c) = ends.map(|(a, c)| (self.resolve(a), self.resolve(c)))?;
        let c = self.anchor_cell(item, a).map_or(c, |b| {
            gpui::point(
                c.x.clamp(b.left(), b.right()),
                c.y.clamp(b.top(), b.bottom()),
            )
        });
        Some((a, c))
    }

    pub(super) fn band_of(&self, key: &GlobalElementId) -> Option<(Point<Pixels>, Point<Pixels>)> {
        self.band_in(self.active().find(|i| &i.key == key)?)
    }

    /// The table cell of `item` the selection started in, at `anchor`.
    fn anchor_cell(&self, item: &Item, anchor: Point<Pixels>) -> Option<Bounds<Pixels>> {
        let here = self.anchor.as_ref().is_some_and(|e| e.key == item.key);
        here.then(|| {
            item.runs
                .iter()
                .find_map(|r| r.cell.filter(|b| b.contains(&anchor)))
        })
        .flatten()
    }

    /// `item`'s selected text, or `None` when it holds none and no end of the selection.
    fn item_text(&self, item: &Item, cx: &App) -> Option<String> {
        let (a, c) = (self.anchor.as_ref()?, self.cursor.as_ref()?);
        let ranges = self.ranges_in(item);
        if a.key != item.key && c.key != item.key && ranges.iter().all(Option::is_none) {
            return None;
        }
        let text = match &item.copy {
            Some(copy) => copy(
                &Picked {
                    ranges: &ranges,
                    band: self.band_in(item),
                },
                cx,
            ),
            None => item
                .runs
                .iter()
                .zip(&ranges)
                .filter_map(|(run, r)| Some(&run.text[r.clone()?]))
                .collect(),
        };
        Some(text).filter(|t| !t.trim().is_empty())
    }

    pub(super) fn selected_text(&self, cx: &App) -> String {
        if let Some(text) = &self.unit_text {
            return text.clone();
        }
        let drawn: Vec<(Pixels, String)> = self
            .active()
            .filter_map(|i| Some((i.bounds.top(), self.item_text(i, cx)?)))
            .collect();
        // Items scrolled out of view keep their place: above the drawn ones if they left through the top.
        let first = drawn.first().map(|(top, _)| *top);
        let gone = self
            .kept
            .iter()
            .filter(|(key, ..)| !self.items.iter().any(|i| &i.key == key));
        let (mut above, mut below): (Vec<_>, Vec<_>) =
            gone.partition(|(_, top, _)| first.is_some_and(|f| *top < f));
        above.sort_by(|a, b| f32::from(a.1).total_cmp(&f32::from(b.1)));
        below.sort_by(|a, b| f32::from(a.1).total_cmp(&f32::from(b.1)));
        above
            .into_iter()
            .map(|(_, _, t)| t.as_str())
            .chain(drawn.iter().map(|(_, t)| t.as_str()))
            .chain(below.into_iter().map(|(_, _, t)| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[cfg(test)]
    pub(super) fn has_selection(&self) -> bool {
        self.unit_text.is_some()
            || self
                .active()
                .any(|i| self.ranges_in(i).iter().any(Option::is_some))
    }
}
