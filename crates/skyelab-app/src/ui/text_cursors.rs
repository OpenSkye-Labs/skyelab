//! A code editor's extra selections, beside the buffer's own (the primary): each with the column a vertical move
//! keeps, merged when they meet by gpui-component's rule. No GPUI types.

use super::text_edit::Buffer;
use std::ops::Range;

/// One selection: its ends in bytes and the column Up and Down keep (x in pixels, column in bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Sel {
    pub anchor: usize,
    pub head: usize,
    pub goal_x: Option<f32>,
    pub goal_column: Option<usize>,
}

impl Sel {
    pub fn caret(at: usize) -> Self {
        Self {
            anchor: at,
            head: at,
            ..Self::default()
        }
    }

    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    fn reversed(&self) -> bool {
        self.head < self.anchor
    }

    fn with_range(mut self, range: Range<usize>, reversed: bool) -> Self {
        (self.anchor, self.head) = match reversed && !range.is_empty() {
            true => (range.end, range.start),
            false => (range.start, range.end),
        };
        self
    }
}

/// Joins overlapping and touching selections; `all[0]` is the primary and stays first. As gpui-base's
/// `Selections::merge_overlapping` (`input/base/cursor.rs:205`): sorted by start, a join keeps the earlier one's
/// direction unless the primary joins it, a join that changes a range drops its column, and the primary is then
/// swapped back to the front.
pub(super) fn merge(all: &mut Vec<Sel>) {
    if all.len() <= 1 {
        return;
    }
    let mut tagged: Vec<(bool, Sel)> = all
        .drain(..)
        .enumerate()
        .map(|(i, s)| (i == 0, s))
        .collect();
    tagged.sort_by_key(|(_, s)| s.range().start);
    let mut merged: Vec<(bool, Sel)> = Vec::with_capacity(tagged.len());
    for (primary, sel) in tagged {
        if let Some((last_primary, last)) = merged.last_mut()
            && sel.range().start <= last.range().end
        {
            let (r, l) = (sel.range(), last.range());
            let changed = r != l;
            let reversed = if primary {
                sel.reversed()
            } else {
                last.reversed()
            };
            *last = last.with_range(l.start..l.end.max(r.end), reversed);
            if primary {
                *last_primary = true;
            }
            if changed {
                (last.goal_x, last.goal_column) = (None, None);
            }
            continue;
        }
        merged.push((primary, sel));
    }
    if let Some(p) = merged.iter().position(|(primary, _)| *primary) {
        merged.swap(0, p);
    }
    all.extend(merged.into_iter().map(|(_, s)| s));
}

impl Buffer {
    pub(super) fn has_extras(&self) -> bool {
        !self.extras.is_empty()
    }

    pub(super) fn extras(&self) -> &[Sel] {
        &self.extras
    }

    pub(super) fn set_extras(&mut self, extras: Vec<Sel>) {
        self.extras = extras;
    }

    pub(super) fn take_extras(&mut self) -> Vec<Sel> {
        std::mem::take(&mut self.extras)
    }

    /// Every selection as (anchor, head), the primary first.
    pub(super) fn selections(&self) -> Vec<(usize, usize)> {
        std::iter::once((self.anchor, self.head))
            .chain(self.extras.iter().map(|s| (s.anchor, s.head)))
            .collect()
    }

    /// Sets every selection (the primary first), joining those that meet unless `apart`.
    pub(super) fn set_selections(&mut self, all: &[(usize, usize)], apart: bool) {
        let mut sels: Vec<Sel> = (all.iter())
            .map(|&(anchor, head)| Sel {
                anchor,
                head,
                ..Sel::default()
            })
            .collect();
        if !apart {
            merge(&mut sels);
        }
        let primary = sels.remove(0);
        (self.anchor, self.head) = (primary.anchor, primary.head);
        self.extras = sels;
    }

    /// Every selection's range, the primary's first.
    pub(super) fn ranges(&self) -> Vec<Range<usize>> {
        std::iter::once(self.range())
            .chain(self.extras.iter().map(Sel::range))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(anchor: usize, head: usize) -> Sel {
        Sel {
            anchor,
            head,
            goal_x: Some(1.),
            goal_column: Some(1),
        }
    }

    fn ends(all: &[Sel]) -> Vec<(usize, usize)> {
        all.iter().map(|s| (s.anchor, s.head)).collect()
    }

    #[test]
    fn touching_and_overlapping_join_and_the_primary_comes_first() {
        // The primary (8..6, backwards) touches 4..6 and overlaps nothing else; 0 stays alone.
        let mut all = vec![sel(8, 6), sel(0, 0), sel(4, 6), sel(10, 12), sel(11, 11)];
        merge(&mut all);
        assert_eq!(ends(&all), [(8, 4), (0, 0), (10, 12)]);
        // A join that changed a range drops its column; an identical pair keeps it.
        assert_eq!(all[0].goal_x, None);
        assert_eq!(all[2].goal_x, None);
        let mut same = vec![sel(3, 3), sel(3, 3)];
        merge(&mut same);
        assert_eq!(ends(&same), [(3, 3)]);
        assert_eq!(same[0].goal_x, Some(1.));
    }

    #[test]
    fn the_primary_is_swapped_to_the_front_not_rotated() {
        // Sorted: 0, 2, 4(primary), 6 → the primary swaps with the first, as theirs does.
        let mut all = vec![sel(4, 4), sel(6, 6), sel(0, 0), sel(2, 2)];
        merge(&mut all);
        assert_eq!(ends(&all), [(4, 4), (2, 2), (0, 0), (6, 6)]);
    }

    #[test]
    fn a_join_keeps_the_earlier_direction_unless_the_primary_joins() {
        let mut all = vec![sel(0, 0), sel(5, 2), sel(3, 7)];
        merge(&mut all);
        assert_eq!(ends(&all), [(0, 0), (7, 2)]);
        let mut all = vec![sel(3, 7), sel(5, 2)];
        merge(&mut all);
        assert_eq!(ends(&all), [(2, 7)]);
    }
}
