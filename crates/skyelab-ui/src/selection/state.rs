use super::band;
use gpui::{
    App, Bounds, FocusHandle, GlobalElementId, Hitbox, Pixels, Point, SharedString, TextLayout,
    Window,
};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::{Rc, Weak};
use unit::{Held, inside_text};

mod keyed;
mod unit;

pub use keyed::Keyed;

/// One laid-out text of an item: a whole `SelectableText`, or one piece of a markdown reply.
pub struct Run {
    pub text: SharedString,
    pub layout: TextLayout,
    /// The table cell the run sits in: a selection that starts in a cell stays in it.
    pub cell: Option<Bounds<Pixels>>,
    /// Runs of one paragraph share a group: a triple click selects the group.
    pub group: usize,
    /// One piece of an inline flow: a triple click there copies through the item's copy function, as the old kit's
    /// flow does; on plain text it copies the text itself.
    pub flow: bool,
    /// Where the run shows (its content mask): glyphs outside it are scrolled out of sight, and can't be hit (#339).
    pub clip: Bounds<Pixels>,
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
    /// Text addressed by content keys (the diff viewer's virtualized rows): ends keep a key, copy reads from keys.
    pub(super) keyed: Option<Keyed>,
    pub(super) bounds: Bounds<Pixels>,
    pub(super) hitbox: Hitbox,
    /// Lives while the element that drew the item keeps its element state: through frames that reuse its view's
    /// prepaint, and no longer once it isn't drawn.
    pub(super) drawn: Weak<()>,
}

#[derive(Clone)]
struct Endpoint {
    key: GlobalElementId,
    from_origin: Point<Pixels>,
    last_seen_at: Point<Pixels>,
    /// A keyed item's content key for this end, fixed when the end was set.
    content: Option<u64>,
    pin: Option<Pin>,
}

/// The run an end sits on, by index and length, and the end's place from that run's origin: the end follows its
/// characters when the run moves inside the item (a code block or table scrolled sideways, #339).
#[derive(Clone, Copy)]
struct Pin {
    run: usize,
    len: usize,
    from_run: Point<Pixels>,
}

impl Pin {
    /// `at` pinned to `item`'s run `run`, else to the run whose layout holds it, else to the nearest run on its row
    /// that shows there (a press in a code block's padding or past a line's end). A keyed item's rows are virtualized
    /// (their indices change as it scrolls), so its ends stay on the item.
    fn at(item: &Item, run: Option<usize>, at: Point<Pixels>) -> Option<Self> {
        if item.keyed.is_some() {
            return None;
        }
        let gap = |b: Bounds<Pixels>| {
            f32::from((b.left() - at.x).max(at.x - b.right()).max(Pixels::ZERO))
        };
        let on_row = || {
            let rows = item.runs.iter().enumerate().filter(|(_, r)| {
                let b = r.layout.bounds();
                r.clip.contains(&at) && at.y >= b.top() && at.y < b.bottom()
            });
            rows.min_by(|a, b| gap(a.1.layout.bounds()).total_cmp(&gap(b.1.layout.bounds())))
                .map(|(ix, _)| ix)
        };
        let run = run
            .or_else(|| {
                item.runs
                    .iter()
                    .position(|r| r.layout.bounds().contains(&at))
            })
            .or_else(on_row)?;
        let text = item.runs.get(run)?;
        Some(Self {
            run,
            len: text.text.len(),
            from_run: at - text.layout.bounds().origin,
        })
    }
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
    /// Whether the gesture touched text: one that never did leaves no selection when it ends (the old kit's rule).
    hit_text: bool,
    /// Whether the press that set the anchor was on text.
    anchor_hit: bool,
    held: Option<Held>,
    pub(super) scroll: super::scroll::Scroll,
    /// Items of earlier frames whose views were reused since (their prepaint didn't run again).
    carried: Vec<Item>,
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
            carried: Vec::new(),
        }
    }

    /// A frame starts: last frame's items are carried while their elements live, and a selection whose end's text
    /// is no longer drawn clears, as the old kit clears one whose endpoint's participant departed.
    pub(super) fn frame_start(&mut self, active_layer: usize) {
        let mut carried = std::mem::take(&mut self.items);
        for old in self.carried.drain(..) {
            if !carried.iter().any(|i| i.key == old.key) {
                carried.push(old);
            }
        }
        carried.retain(|i| i.drawn.strong_count() > 0);
        self.carried = carried;
        let departed = |e: &Option<Endpoint>| {
            e.as_ref()
                .is_some_and(|e| !self.carried.iter().any(|i| i.key == e.key))
        };
        if departed(&self.anchor) || departed(&self.cursor) {
            self.clear();
        }
        self.layer = 0;
        self.active_layer = active_layer;
    }

    pub(super) fn push(
        &mut self,
        key: GlobalElementId,
        bounds: Bounds<Pixels>,
        hitbox: Hitbox,
        runs: Vec<Run>,
        (copy, keyed): (Option<CopyFn>, Option<Keyed>),
        drawn: Weak<()>,
    ) {
        self.items.push(Item {
            key,
            layer: self.layer,
            runs,
            copy,
            keyed,
            bounds,
            hitbox,
            drawn,
        });
    }

    /// This frame's items: those drawn, and those whose view was reused.
    fn all(&self) -> impl Iterator<Item = &Item> {
        let reused = self
            .carried
            .iter()
            .filter(|c| c.drawn.strong_count() > 0 && !self.items.iter().any(|i| i.key == c.key));
        self.items.iter().chain(reused)
    }

    fn active(&self) -> impl Iterator<Item = &Item> {
        self.all().filter(|i| i.layer == self.active_layer)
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
    /// text off (the old kit's `auto_scroll_viewport`). `None` when nothing is cut off.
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

    /// Where the anchor's text is drawn this frame: a drag's scroll has stalled while it stays put.
    pub(super) fn anchor_bounds(&self) -> Option<Bounds<Pixels>> {
        let anchor = self.anchor.as_ref()?;
        self.active()
            .find(|i| i.key == anchor.key)
            .map(|i| i.bounds)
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
        Some(self.keyed(Endpoint {
            key: item.key.clone(),
            from_origin: at - item.bounds.origin,
            last_seen_at: at,
            content: None,
            pin: Pin::at(item, None, at),
        }))
    }

    /// Where `end` is this frame: on its pinned run while that run still holds the same text, else from its item.
    fn resolve(&self, end: &Endpoint) -> Point<Pixels> {
        let Some(item) = self.all().find(|i| i.key == end.key) else {
            return end.last_seen_at;
        };
        end.pin
            .and_then(|p| {
                let run = item.runs.get(p.run).filter(|r| r.text.len() == p.len)?;
                Some(run.layout.bounds().origin + p.from_run)
            })
            .unwrap_or(item.bounds.origin + end.from_origin)
    }

    pub(super) fn begin(&mut self, at: Point<Pixels>, extend: bool) {
        let anchor = self.anchor.take().filter(|_| extend);
        self.unit_text = None;
        let here = self.on_run(at);
        // A shift-click counts the anchor's own press and this one, not the drag between (the old kit's rule).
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

    /// `item`'s selected text, or `None` when it holds no visible text.
    fn item_text(&self, item: &Item, cx: &App) -> Option<String> {
        if let Some(keyed) = &item.keyed {
            return Some((keyed.copy)(self.keys_in(item)?, cx)).filter(|t| !t.trim().is_empty());
        }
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
        // Top to bottom, as the items read (a reused view's item is listed after the drawn ones).
        let mut texts: Vec<(Pixels, String)> = self
            .active()
            .filter_map(|i| Some((i.bounds.top(), self.item_text(i, cx)?)))
            .collect();
        texts.sort_by(|a, b| f32::from(a.0).total_cmp(&f32::from(b.0)));
        texts
            .into_iter()
            .map(|(_, t)| t)
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn has_selection(&self) -> bool {
        self.unit_text.is_some()
            || self.active().any(|i| match i.keyed {
                Some(_) => self.keys_in(i).is_some(),
                None => self.ranges_in(i).iter().any(Option::is_some),
            })
    }
}
