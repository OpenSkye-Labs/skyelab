//! Double and triple clicks: the unit they select, and a drag or Shift-click that extends by it.

use super::{Endpoint, Pin, Run, State, band};
use gpui::{Pixels, Point};

/// The word or paragraph a multi-click selected: a drag or Shift-click from it extends by that unit.
#[derive(Clone)]
pub(super) struct Held {
    /// The carets at its two ends, at the top of their rows, and those rows' heights.
    pub(super) start: Endpoint,
    pub(super) end: Endpoint,
    pub(super) rows: (Pixels, Pixels),
    pub(super) clicks: usize,
}

impl State {
    pub(in crate::selection) fn select_unit(&mut self, at: Point<Pixels>, clicks: usize) {
        let Some(item) = self.hit(at) else {
            return;
        };
        let hit = item.runs.iter().enumerate().find_map(|(ix, run)| {
            let bounds = run.layout.bounds();
            // A reply's text is hit on the piece under the pointer, as the old kit's inline hitboxes are; plain text
            // anywhere right of its start.
            let near = |p: Point<Pixels>| match item.copy {
                Some(_) => bounds.contains(&p),
                None => {
                    p.y >= bounds.top()
                        && p.y < bounds.bottom()
                        && p.x >= bounds.left() - gpui::px(1.)
                }
            };
            // Glyphs scrolled out of the run's clip are out of sight: a click there selects nothing (#339).
            (near(at) && run.clip.contains(&at)).then(|| (ix, run.layout.index_for_position(at)))
        });
        let Some((ix, found)) = hit else { return };
        let run = &item.runs[ix];
        // A reply's double click needs a glyph under it (the old kit `inline.rs` 1696). A triple click off a glyph,
        // or on an inline flow, is the window layer's: it selects the paragraph and copies it as a drag would.
        let on_glyph = found.is_ok();
        let offset = match found {
            Ok(offset) => offset,
            Err(nearest) if clicks >= 3 && (item.copy.is_none() || inside_text(run, at)) => nearest,
            Err(_) => return,
        };
        // A triple click takes every run of the paragraph, from its first run's start to its last run's end.
        let (first, last, range) = if clicks == 2 {
            let Some(r) = band::word_at(&run.text, offset) else {
                return;
            };
            (ix, ix, r)
        } else if item.copy.is_none() {
            (ix, ix, band::line_at(&run.text, offset))
        } else {
            let of = |i: &usize| item.runs[*i].group == run.group;
            let first = (0..=ix).rev().take_while(of).last().unwrap_or(ix);
            let last = (ix..item.runs.len()).take_while(of).last().unwrap_or(ix);
            (first, last, 0..item.runs[last].text.len())
        };
        let (start, end) = if first == last {
            (range.start, range.end)
        } else {
            (0, range.end)
        };
        if start >= end {
            return;
        }
        let rows = (
            item.runs[first].layout.line_height(),
            item.runs[last].layout.line_height(),
        );
        let half = |r: &Run| gpui::point(Pixels::ZERO, r.layout.line_height() / 2.);
        let caret = |ix: usize, i| {
            let r = &item.runs[ix];
            r.layout.position_for_index(i).map(|p| {
                self.keyed(Endpoint {
                    key: item.key.clone(),
                    from_origin: p + half(r) - item.bounds.origin,
                    last_seen_at: p + half(r),
                    content: None,
                    pin: Pin::at(item, Some(ix), p + half(r)),
                })
            })
        };
        let text: String = (first..=last)
            .map(|i| {
                let t = &item.runs[i].text;
                let from = if i == first { start } else { 0 };
                let to = if i == last { end } else { t.len() };
                &t[from..to]
            })
            .collect();
        // A reply's double click on spaces paints them but copies nothing, as the old kit's markdown does.
        let blank = item.copy.is_some() && text.trim().is_empty();
        let stored = (clicks == 2 || item.copy.is_none() || (on_glyph && !run.flow))
            .then(|| if blank { String::new() } else { text });
        let top = |ix: usize, i| {
            let r = &item.runs[ix];
            r.layout.position_for_index(i).map(|p| {
                // A keyed item's key is read at the row's middle; the end itself sits at its top.
                let middle = self.keyed(Endpoint {
                    key: item.key.clone(),
                    from_origin: p - item.bounds.origin,
                    last_seen_at: p + half(r),
                    content: None,
                    pin: Pin::at(item, Some(ix), p),
                });
                Endpoint {
                    last_seen_at: p,
                    ..middle
                }
            })
        };
        let held = top(first, start)
            .zip(top(last, end))
            .map(|(start, end)| Held {
                start,
                end,
                rows,
                clicks,
            });
        if let (Some(a), Some(c)) = (caret(first, start), caret(last, end)) {
            self.anchor = Some(a);
            self.cursor = Some(c);
            self.held = held;
            self.selecting = true;
            self.hit_text = true;
            self.anchor_hit = true;
            self.unit_text = stored;
        }
    }

    /// Extends a multi-click's unit to the unit under `at`, from the held unit's far edge.
    pub(super) fn extend_unit(&mut self, held: &Held, at: Point<Pixels>) {
        let (start, end) = (self.resolve(&held.start), self.resolve(&held.end));
        let before = at.y < start.y || (at.y < start.y + held.rows.0 && at.x < start.x);
        let after = at.y >= end.y + held.rows.1 || (at.y >= end.y && at.x > end.x);
        let down = |h: Pixels| gpui::point(Pixels::ZERO, h / 2.);
        let mid = |e: &Endpoint, h: Pixels| Endpoint {
            from_origin: e.from_origin + down(h),
            last_seen_at: e.last_seen_at + down(h),
            key: e.key.clone(),
            content: e.content,
            pin: e.pin.map(|p| Pin {
                from_run: p.from_run + down(h),
                ..p
            }),
        };
        self.hit_text = true;
        if !before && !after {
            self.anchor = Some(mid(&held.start, held.rows.0));
            self.cursor = Some(mid(&held.end, held.rows.1));
            return;
        }
        self.unit_text = None;
        self.anchor = Some(if before {
            mid(&held.end, held.rows.1)
        } else {
            mid(&held.start, held.rows.0)
        });
        self.cursor = self
            .unit_edge_at(at, held.clicks, before)
            .or_else(|| self.endpoint(at));
    }

    /// The caret at the start (`before`) or end of the word or paragraph under `at`.
    fn unit_edge_at(&self, at: Point<Pixels>, clicks: usize, before: bool) -> Option<Endpoint> {
        let item = self.hit(at)?;
        let (ix, run) = item
            .runs
            .iter()
            .enumerate()
            .find(|(_, r)| r.layout.bounds().contains(&at))?;
        if run.text.len() != run.layout.len() {
            return None;
        }
        let offset = run.layout.index_for_position(at).unwrap_or_else(|c| c);
        let (ix, range) = if clicks == 2 {
            (
                ix,
                band::word_at(&run.text, offset).unwrap_or(offset..offset),
            )
        } else if item.copy.is_none() {
            (ix, band::line_at(&run.text, offset))
        } else {
            let of = |i: &usize| item.runs[*i].group == run.group;
            let edge = if before {
                (0..=ix).rev().take_while(of).last().unwrap_or(ix)
            } else {
                (ix..item.runs.len()).take_while(of).last().unwrap_or(ix)
            };
            (edge, 0..item.runs[edge].text.len())
        };
        let run = &item.runs[ix];
        let i = if before { range.start } else { range.end };
        let p = run.layout.position_for_index(i)?
            + gpui::point(Pixels::ZERO, run.layout.line_height() / 2.);
        Some(self.keyed(Endpoint {
            key: item.key.clone(),
            from_origin: p - item.bounds.origin,
            last_seen_at: p,
            content: None,
            pin: Pin::at(item, Some(ix), p),
        }))
    }
}

/// Whether `at` is on `run`'s text: over a glyph, or in the slot of the newline that ends its line (half a line
/// wide), as the old kit's text line boxes count it.
pub(super) fn inside_text(run: &Run, at: Point<Pixels>) -> bool {
    let layout = &run.layout;
    if !layout.bounds().contains(&at) {
        return false;
    }
    // GPUI finds no row for a point exactly on the line between two rows; the old kit's row boxes give it the lower.
    let lower = at + gpui::point(Pixels::ZERO, gpui::px(0.01));
    match layout
        .index_for_position(at)
        .or_else(|_| layout.index_for_position(lower))
    {
        Ok(_) => true,
        Err(near) => {
            let line_height = layout.line_height();
            run.text
                .get(near..)
                .is_some_and(|rest| rest.starts_with('\n'))
                && layout.position_for_index(near).is_some_and(|p| {
                    at.y >= p.y
                        && at.y <= p.y + line_height
                        && at.x >= p.x
                        && at.x < p.x + line_height / 2.
                })
        }
    }
}
