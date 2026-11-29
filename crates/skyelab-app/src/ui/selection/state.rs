//! One window's selection: the texts drawn this frame, and the anchor and cursor between them. An endpoint is kept
//! relative to the text it snapped to, so a selection follows its text when the page scrolls.

use super::band;
use gpui::{
    App, Bounds, FocusHandle, GlobalElementId, Hitbox, Pixels, Point, SharedString, TextLayout,
    Window,
};
use std::collections::HashMap;
use std::ops::Range;

pub(super) struct Item {
    pub(super) key: GlobalElementId,
    pub(super) layer: usize,
    pub(super) text: SharedString,
    pub(super) layout: TextLayout,
    pub(super) bounds: Bounds<Pixels>,
    pub(super) hitbox: Hitbox,
}

#[derive(Clone)]
struct Endpoint {
    key: GlobalElementId,
    /// From the text's origin.
    at: Point<Pixels>,
    /// Where it was last seen, for a text no longer drawn.
    window_at: Point<Pixels>,
}

pub struct State {
    pub(super) items: Vec<Item>,
    /// The layer texts prepainted now belong to: 0 the page, 1 and up inside dialogs.
    pub(super) layer: usize,
    /// The layer a selection lives in this frame: the dialogs' while one is open.
    pub(super) active_layer: usize,
    anchor: Option<Endpoint>,
    cursor: Option<Endpoint>,
    pub(super) selecting: bool,
    pub(super) suppressed: bool,
    /// Whether this press is ours (taken in the capture phase, read in the bubble phase).
    pub(super) press_ours: bool,
    pub(super) keeps: HashMap<GlobalElementId, Hitbox>,
    pub(super) focus: FocusHandle,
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
        }
    }

    pub(super) fn frame_start(&mut self, active_layer: usize) {
        self.items.clear();
        self.layer = 0;
        self.active_layer = active_layer;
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

    pub(super) fn keeps_at(&self, window: &Window) -> bool {
        self.keeps.values().any(|h| h.is_hovered(window))
    }

    /// The text a press at `at` belongs to: the smallest one under it, else the nearest above, else the first.
    fn endpoint(&self, at: Point<Pixels>) -> Option<Endpoint> {
        let area = |b: &Bounds<Pixels>| f32::from(b.size.width) * f32::from(b.size.height);
        let hit = self
            .active()
            .filter(|i| i.bounds.contains(&at))
            .min_by(|a, b| area(&a.bounds).total_cmp(&area(&b.bounds)));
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
            at: at - item.bounds.origin,
            window_at: at,
        })
    }

    fn resolve(&self, end: &Endpoint) -> Point<Pixels> {
        self.items
            .iter()
            .find(|i| i.key == end.key)
            .map_or(end.window_at, |i| i.bounds.origin + end.at)
    }

    pub(super) fn begin(&mut self, at: Point<Pixels>, extend: bool) {
        let anchor = self.anchor.take().filter(|_| extend);
        self.cursor = self.endpoint(at);
        self.anchor = anchor.or_else(|| self.cursor.clone());
        self.selecting = self.cursor.is_some();
    }

    pub(super) fn extend_to(&mut self, at: Point<Pixels>) {
        if let Some(end) = self.endpoint(at) {
            self.cursor = Some(end);
        }
    }

    /// A double (word) or triple (line) click on a text.
    pub(super) fn select_unit(&mut self, at: Point<Pixels>, clicks: usize) {
        let Some(item) = self.active().find(|i| i.bounds.contains(&at)) else {
            return;
        };
        let offset = match item.layout.index_for_position(at) {
            Ok(offset) => offset,
            Err(nearest) if clicks >= 3 => nearest,
            Err(_) => return,
        };
        let range = if clicks == 2 {
            band::word_at(&item.text, offset)
        } else {
            Some(band::line_at(&item.text, offset))
        };
        let Some(range) = range.filter(|r| !r.is_empty()) else {
            return;
        };
        let half = gpui::point(Pixels::ZERO, item.layout.line_height() / 2.);
        let caret = |ix| {
            item.layout.position_for_index(ix).map(|p| Endpoint {
                key: item.key.clone(),
                at: p + half - item.bounds.origin,
                window_at: p + half,
            })
        };
        if let (Some(a), Some(c)) = (caret(range.start), caret(range.end)) {
            self.anchor = Some(a);
            self.cursor = Some(c);
            self.selecting = false;
        }
    }

    pub(super) fn clear(&mut self) -> bool {
        let had = self.anchor.is_some();
        self.anchor = None;
        self.cursor = None;
        self.selecting = false;
        had
    }

    /// The selected range of the text `key`, if any of it is.
    pub(super) fn range_of(&self, key: &GlobalElementId) -> Option<Range<usize>> {
        let item = self.active().find(|i| &i.key == key)?;
        self.range_in(item)
    }

    fn range_in(&self, item: &Item) -> Option<Range<usize>> {
        let (a, c) = (self.anchor.as_ref()?, self.cursor.as_ref()?);
        band::range_in(&item.text, &item.layout, self.resolve(a), self.resolve(c))
            .filter(|r| !r.is_empty())
    }

    /// The selection's text: each text's selected part in drawing order, blank parts dropped, one per line.
    pub(super) fn selected_text(&self) -> String {
        self.active()
            .filter_map(|i| Some(i.text[self.range_in(i)?].to_string()))
            .filter(|t| !t.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[cfg(test)]
    pub(super) fn has_selection(&self) -> bool {
        self.active().any(|i| self.range_in(i).is_some())
    }
}
