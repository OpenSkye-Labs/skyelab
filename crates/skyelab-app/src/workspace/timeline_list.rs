//! Keeping a timeline `ListState` steady while its rows change or finish laying out late (docs/gpui/redraw.md).

#[path = "timeline_follow.rs"]
pub(in crate::workspace) mod follow;

use follow::{Frame, Step, Target, reveal_delta};
use gpui::ListState;
use std::ops::Range;

/// How many rows above the first drawn one are measured again on each render.
const SETTLE_ROWS: usize = 8;

/// Rows `old` were replaced by `count` rows. Rows changed in place are measured again, keeping the reader's offset
/// inside the row they are reading (`splice` would put them back at its top); only rows added or removed are spliced.
pub(in crate::workspace) fn splice(
    list: &ListState,
    rows: Option<(&crate::ui::FocusableRows, &gpui::App)>,
    old: Range<usize>,
    count: usize,
) {
    // Rows added or removed get their focus handles with them (`ui::FocusableRows`, #194).
    let splice = |old: Range<usize>, count: usize| match rows {
        Some((rows, cx)) => rows.splice(list, old, count, cx),
        None => list.splice(old, count),
    };
    let same = old.len().min(count);
    // A reader in rows that go (a fold merged them) lands on the first changed row, as a plain splice puts them.
    if (old.start + same..old.end).contains(&list.logical_scroll_top().item_ix) {
        return splice(old, count);
    }
    if same > 0 {
        list.remeasure_items(old.start..old.start + same);
    }
    if old.len() != count {
        splice(old.start + same..old.end, count - same);
    }
}

/// The first row of the run of streamed rows of one kind that row `ix` is in; `None` when `ix` is no streamed row.
pub(in crate::workspace) fn live_run_start(
    items: &super::thread_model::Items,
    ix: usize,
) -> Option<usize> {
    use super::thread_model::Item;
    let Some(Item::Live { kind, .. }) = items.get(ix) else {
        return None;
    };
    let same = |i: &Item| matches!(i, Item::Live { kind: k, .. } if k == kind);
    Some(ix - items[..ix].iter().rev().take_while(|i| same(i)).count())
}

/// How long a [`Hold`] keeps a reader in place at most: a merged row that really is shorter never pins the list.
const HOLD_FOR: std::time::Duration = std::time::Duration::from_millis(500);

/// A reader kept on the same text through streamed rows merging into one. The merged row lays out short until its
/// text parses in the background, and GPUI clamps the list to that short end and follows its end again; the hold
/// puts the reader back each frame until the row is tall enough, the user moves the list, or [`HOLD_FOR`] passes.
#[derive(Clone, Copy, Debug)]
pub(in crate::workspace) struct Hold {
    want: gpui::ListOffset,
    /// Where the last layout clamped the list to: the list elsewhere next frame means the user moved it.
    clamped: Option<gpui::ListOffset>,
    since: Option<std::time::Instant>,
}

impl Hold {
    pub(in crate::workspace) fn new(want: gpui::ListOffset) -> Self {
        Self {
            want,
            clamped: None,
            since: None,
        }
    }
}

/// `at` as an offset into row `row` at or above it, through the heights the list measured. It moves the list's
/// anchor to read them and puts it back at `at`.
pub(in crate::workspace) fn within(
    list: &ListState,
    row: usize,
    at: gpui::ListOffset,
) -> gpui::ListOffset {
    let px_of = |offset| {
        list.scroll_to(offset);
        -f32::from(list.scroll_px_offset_for_scrollbar().y)
    };
    let start = gpui::ListOffset {
        item_ix: row,
        offset_in_item: gpui::px(0.),
    };
    let below = px_of(at) - px_of(start);
    list.scroll_to(at);
    gpui::ListOffset {
        item_ix: row,
        offset_in_item: gpui::px(below.max(0.)),
    }
}

/// Before the list lays out: a held reader the last layout clamped goes back where they were (see [`Hold`]).
fn keep_held(list: &ListState, m: &mut super::thread::Motion, now: std::time::Instant) {
    let Some(mut hold) = m.hold else {
        return;
    };
    let since = *hold.since.get_or_insert(now);
    let top = list.logical_scroll_top();
    // Scroll to end and an ask's reveal send the list to its end on purpose.
    let to_end = m.glide.is_active() || top.item_ix >= list.item_count();
    m.hold = match hold.clamped {
        _ if to_end || now.saturating_duration_since(since) > HOLD_FOR => None,
        Some(clamped) if clamped != top => None,
        Some(_) => {
            list.pause_following_tail();
            list.scroll_to(hold.want);
            Some(hold)
        }
        None => Some(hold),
    };
}

/// After the list laid out: a held reader that stayed put is done; one the layout clamped is put back next frame.
fn check_held(list: &ListState, m: &mut super::thread::Motion, window: &mut gpui::Window) {
    let Some(mut hold) = m.hold else {
        return;
    };
    let top = list.logical_scroll_top();
    m.hold = (top != hold.want).then(|| {
        hold.clamped = Some(top);
        window.request_animation_frame();
        hold
    });
}

/// Rows just above the first drawn one are kept at the height they had when the list measured them in its leading
/// overdraw. A row that finishes laying out later (a reply over 4 KB parses in the background, a diagram or image
/// lands) keeps a stale height there, and the next wheel step into it jumps. Measuring them again on each render
/// fixes their heights before the reader gets there; heights above the first drawn row never move what is shown.
pub(in crate::workspace) fn settle_rows_above(list: &ListState) {
    let top = list.logical_scroll_top().item_ix.min(list.item_count());
    if top > 0 {
        list.remeasure_items(top.saturating_sub(SETTLE_ROWS)..top);
    }
}

/// Where `list` drew this frame (its top and its end, in pixels; its row count; whether GPUI follows its end; whether
/// a turn runs), as a `scroll` event in a `SKYELAB_TRACE` trace: `scripts/perf.sh` reads the per-frame moves from
/// it. Never row text.
pub(in crate::workspace) fn trace_scroll(list: &ListState, turn: bool) {
    tracing::info!(
        target: "skyelab::scroll",
        top = f32::from(-list.scroll_px_offset_for_scrollbar().y),
        end = f32::from(list.max_offset_for_scrollbar().y),
        rows = list.item_count(),
        following = list.is_following_tail(),
        turn,
        "scroll"
    );
}

/// The list's top in pixels, and the top at which it rests at its end. GPUI's maximum leaves out the list's own
/// padding (`pads`, top and bottom together), which its end includes.
fn tops(list: &ListState, pads: f32) -> (f32, f32) {
    let max = f32::from(list.max_offset_for_scrollbar().y);
    let rest = max + pads;
    // `scroll_to_end` (a send) anchors past the last row until the next layout: the list is at its end.
    if list.logical_scroll_top().item_ix >= list.item_count() {
        return (rest.max(0.), rest.max(0.));
    }
    let top = f32::from(-list.scroll_px_offset_for_scrollbar().y);
    (top, if max > 0. { rest } else { top })
}

/// Before the list lays out: moves it one glide step (`timeline_follow`). While a turn runs, a list that follows
/// its end glides there instead of letting GPUI's tail follow snap to it. GPUI follows again once the list rests at
/// its end, and the next frame hands it back to the glide.
pub(in crate::workspace) fn glide(
    timeline: &super::thread::Timeline,
    turn_running: bool,
    pads: f32,
    now: std::time::Instant,
    reduce_motion: bool,
) {
    let list = &timeline.list;
    let mut m = timeline.motion.get();
    keep_held(list, &mut m, now);
    timeline.motion.set(m);
    let laid_out = list.viewport_bounds().size.height > gpui::px(0.);
    if turn_running && !reduce_motion && laid_out && list.is_following_tail() {
        m.glide.start(Target::End);
    }
    if !m.glide.is_active() {
        return;
    }
    let follows_end = m.glide.follows_end();
    list.pause_following_tail();
    let (top, rest) = tops(list, pads);
    let step = m.glide.step(Frame {
        top,
        rest,
        viewport: f32::from(list.viewport_bounds().size.height),
        now,
        reduce_motion,
        keep_following: turn_running,
        moved: m.left.is_some_and(|left| left != list.logical_scroll_top()),
    });
    match step {
        Step::Idle => {}
        Step::Move(d) => list.scroll_by(gpui::px(d)),
        // A glide to the end that ended hands the end back to GPUI's tail follow.
        Step::Rest(_) if follows_end && !m.glide.is_active() => list.scroll_to_end(),
        Step::Rest(d) => list.scroll_by(gpui::px(d)),
    }
    m.left = m.glide.is_active().then(|| list.logical_scroll_top());
    timeline.motion.set(m);
}

/// After the list laid out: asks for the next frame while a glide still has a way to go, and turns a row that just
/// opened into a glide that brings it into view: above `cover`, what floats over the list's bottom (the composer).
pub(in crate::workspace) fn after_layout(
    timeline: &super::thread::Timeline,
    (pads, cover): (f32, f32),
    window: &mut gpui::Window,
) {
    let list = &timeline.list;
    let mut m = timeline.motion.get();
    check_held(list, &mut m, window);
    if let Some((head, last)) = m.reveal.take()
        && let Some(head) = list.bounds_for_item(head)
    {
        let view = list.viewport_bounds();
        // A last row past the overdraw isn't laid out: reveal as far as the header allows.
        let bottom = list
            .bounds_for_item(last)
            .map_or(f32::MAX, |r| f32::from(r.bottom()));
        let d = reveal_delta(
            (f32::from(head.top()), bottom),
            (f32::from(view.top()), f32::from(view.bottom()) - cover),
        );
        if d > 0.5 {
            m.glide.start(Target::Top(tops(list, pads).0 + d));
        }
    }
    timeline.motion.set(m);
    let (top, rest) = tops(list, pads);
    if m.glide.is_active() && ((rest - top).abs() > 0.5 || !m.glide.follows_end()) {
        window.request_animation_frame();
    }
}

/// How long after the reader leaves the end Scroll to end shows (T3 waits as long, so it doesn't flash).
pub(in crate::workspace) const SCROLL_TO_END_AFTER: std::time::Duration =
    std::time::Duration::from_millis(150);

/// Since when the reader has been away from the end, as of the list's last layout; `None` at the end or following it.
/// The second value says they just left (this frame), so the caller can wake up when the button is due.
pub(in crate::workspace) fn away_since(
    timeline: &super::thread::Timeline,
    pads: f32,
    now: std::time::Instant,
) -> (Option<std::time::Instant>, bool) {
    let list = &timeline.list;
    let (top, rest) = tops(list, pads);
    let away = !timeline.following()
        && list.viewport_bounds().size.height > gpui::px(0.)
        && rest - top > 0.5;
    let mut m = timeline.motion.get();
    let just_left = away && m.left_end_at.is_none();
    m.left_end_at = if away {
        m.left_end_at.or(Some(now))
    } else {
        None
    };
    timeline.motion.set(m);
    (m.left_end_at, just_left)
}

/// Rows `old` are about to change with the reader's top inside them (a finished turn folding its work): the last of
/// them on screen and how far below the view's top it is, so it can stay there (T3's
/// `maintainVisibleContentPosition`). `None` when the top isn't in them or no later one of them is drawn.
pub(in crate::workspace) fn reader_to_keep(
    list: &ListState,
    old: Range<usize>,
) -> Option<(usize, f32)> {
    let top = list.logical_scroll_top().item_ix;
    if !old.contains(&top) {
        return None;
    }
    let view = list.viewport_bounds();
    (top + 1..old.end.min(list.item_count()))
        .rev()
        .find_map(|ix| {
            let row = list.bounds_for_item(ix)?;
            (row.top() < view.bottom()).then(|| (ix, f32::from(row.top() - view.top())))
        })
}

/// Before the list lays out: puts its top where row `ix` stays `below` px under the view's top, laying out the rows
/// above it with `row_height` (their heights may have just changed). Rows above the first are not there to fill.
pub(in crate::workspace) fn keep_reader(
    list: &ListState,
    (ix, below): (usize, f32),
    mut row_height: impl FnMut(usize) -> f32,
) {
    if ix >= list.item_count() {
        return;
    }
    let mut at = gpui::ListOffset {
        item_ix: ix,
        offset_in_item: gpui::px((-below).max(0.)),
    };
    let mut need = below;
    let mut row = ix;
    while need > 0. && row > 0 {
        row -= 1;
        let h = row_height(row);
        at = gpui::ListOffset {
            item_ix: row,
            offset_in_item: gpui::px((h - need).max(0.)),
        };
        need -= h;
    }
    list.scroll_to(at);
}
