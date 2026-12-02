//! Tab and Shift-Tab walk a GPUI `list` as if every row were drawn (docs/gpui/keyboard.md, "Focus model", rule 3).
//! A `list` paints only the rows in view and tab stops are registered at paint, so a step from a row's control past
//! the drawn rows left the list while rows with controls sat undrawn beyond them (#209). A list registers its state
//! and a handle containing its rows ([`ListWalk::walks_tab`]); when a step started inside it leaves it while rows
//! remain that way, the list scrolls half a view through its own API, the focus goes back, and the step runs again
//! once that row is drawn. A press made while that runs waits its turn, and keeps its own direction.

use crate::FocusableRows;
use gpui::{
    App, FocusHandle, InteractiveElement, ListOffset, ListState, ParentElement, Styled,
    WeakFocusHandle, Window, WindowId, canvas, px,
};
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// Scrolls for one key press before giving up (each takes a frame).
const MAX_STEPS: u8 = 8;
/// A climb whose list stopped painting (its thread closed mid-climb) is dropped after this, so Tab never stays queued.
const STALE: Duration = Duration::from_millis(500);

thread_local! {
    /// The lists drawn so far, by window: their rows' handle, state and entry stop. A list's record is replaced each
    /// frame.
    static LISTS: RefCell<Vec<Listed>> = const { RefCell::new(Vec::new()) };
    /// Per window: the press being replayed (rows climbed so far), the presses queued behind it, and when it was set.
    static PENDING: RefCell<Vec<(WindowId, Pending, Instant)>> = const { RefCell::new(Vec::new()) };
}

type Listed = (
    WindowId,
    WeakFocusHandle,
    ListState,
    FocusableRows,
    FocusHandle,
);

#[derive(Clone, Copy, Default)]
struct Pending {
    climbed: u8,
    queued: u8,
    /// The queued presses' directions, oldest in the lowest bit (Shift-Tab when set).
    queued_back: u8,
    /// The step to run again once the list has drawn the row it scrolled in (Shift-Tab when true).
    replay: Option<bool>,
    /// A key press to send again then, through its action ([`replay_after_draw`]).
    resend: Option<bool>,
}

pub trait ListWalk: InteractiveElement + ParentElement + Styled + Sized {
    /// Tab and Shift-Tab started on a control inside `focus` (a handle this list's wrapper tracks) walk `list`'s
    /// undrawn rows too, and one started in a row scrolled out of view (kept drawn by `rows`) brings it back first.
    /// Tab from above enters on `entry`, a tab stop drawn here ahead of the rows, and the walk starts from the list's
    /// first row, as if every row were drawn. Call this before adding the list.
    fn walks_tab(
        self,
        list: &ListState,
        rows: &FocusableRows,
        focus: &FocusHandle,
        entry: &FocusHandle,
    ) -> Self {
        let (list, rows, focus, stop) =
            (list.clone(), rows.clone(), focus.downgrade(), entry.clone());
        let this = self.child(gpui::div().absolute().size_0().track_focus(entry));
        this.child(
            canvas(
                move |_, window, _| {
                    let id = window.window_handle().window_id();
                    LISTS.with_borrow_mut(|lists| {
                        lists.retain(|(w, h, ..)| {
                            h.upgrade().is_some() && !(*w == id && *h == focus)
                        });
                        lists.push((id, focus, list, rows, stop));
                    });
                },
                // Painted with the rows: once this frame is done, the row scrolled in has its tab stops.
                |_, _, window, cx| {
                    if let Some((back, resend)) = take_replay(window) {
                        let handle = window.window_handle();
                        cx.defer(move |cx| {
                            let _ = handle.update(cx, |_, window, cx| {
                                if !resend {
                                    crate::focus_trap::replay(window, cx, back)
                                } else if back {
                                    window
                                        .dispatch_action(Box::new(crate::window_root::TabPrev), cx)
                                } else {
                                    window.dispatch_action(Box::new(crate::window_root::Tab), cx)
                                }
                            });
                        });
                    }
                },
            )
            .absolute()
            .size_0(),
        )
    }
}

impl<E: InteractiveElement + ParentElement + Styled> ListWalk for E {}

/// The registered list whose rows hold the focus.
fn list_holding_focus(
    window: &Window,
    cx: &App,
) -> Option<(FocusHandle, ListState, FocusableRows, FocusHandle)> {
    let id = window.window_handle().window_id();
    LISTS.with_borrow(|lists| {
        lists.iter().rev().find_map(|(w, h, list, rows, entry)| {
            let h = h
                .upgrade()
                .filter(|h| *w == id && h.contains_focused(window, cx))?;
            Some((h, list.clone(), rows.clone(), entry.clone()))
        })
    })
}

/// The registered list whose entry stop has the focus.
fn list_entered(window: &Window) -> Option<ListState> {
    let id = window.window_handle().window_id();
    LISTS.with_borrow(|lists| {
        lists
            .iter()
            .rev()
            .find(|(w, .., entry)| *w == id && entry.is_focused(window))
            .map(|(_, _, list, ..)| list.clone())
    })
}

/// Runs Tab (or Shift-Tab when `back`) again once a registered list in `window` next paints: for a caller that
/// scrolled the list itself to draw a row (the timeline's entry from its composer, #190).
pub fn replay_after_draw(window: &mut Window, back: bool) {
    let p = pending(window).unwrap_or_default();
    set_pending(
        window,
        Some(Pending {
            resend: Some(back),
            ..p
        }),
    );
    window.refresh();
}

/// The step to replay (Shift-Tab when true) and whether it is resent as a key press.
fn take_replay(window: &Window) -> Option<(bool, bool)> {
    let mut p = pending(window)?;
    let (back, resend) = match p.replay.take() {
        Some(back) => (back, false),
        None => (p.resend.take()?, true),
    };
    set_pending(window, Some(p));
    Some((back, resend))
}

fn pending(window: &Window) -> Option<Pending> {
    let id = window.window_handle().window_id();
    PENDING.with_borrow(|p| {
        p.iter()
            .find(|(w, _, at)| *w == id && at.elapsed() < STALE)
            .map(|(_, p, _)| *p)
    })
}

fn set_pending(window: &Window, value: Option<Pending>) {
    let id = window.window_handle().window_id();
    PENDING.with_borrow_mut(|p| {
        p.retain(|(w, ..)| *w != id);
        if let Some(v) = value {
            p.push((id, v, Instant::now()));
        }
    });
}

/// Whether a press must wait: a replay is under way. The press (Shift-Tab when `back`) is queued behind it; past
/// eight queued presses, more are dropped.
pub(crate) fn queue_behind_replay(window: &Window, back: bool) -> bool {
    let Some(p) = pending(window).filter(|p| p.climbed > 0) else {
        return false;
    };
    if p.queued < 8 {
        set_pending(
            window,
            Some(Pending {
                queued: p.queued + 1,
                queued_back: p.queued_back | (u8::from(back) << p.queued),
                ..p
            }),
        );
    }
    true
}

/// Moves the focus one stop with `step` (Shift-Tab when `back`). Returns false when it scrolled the list to draw the
/// next row instead and will run the step again (`crate::focus_trap::replay`) once that row is drawn.
pub(crate) fn step(
    window: &mut Window,
    cx: &mut App,
    back: bool,
    step: fn(&mut Window, &mut App),
) -> bool {
    let p = pending(window).unwrap_or_default();
    let start = list_holding_focus(window, cx);
    let out_of_view = |above: bool, window: &Window, cx: &App| {
        start.as_ref().and_then(|(_, list, rows, _)| {
            let ix = rows.focused_row(window, cx)?;
            let out = if above {
                list.item_is_above_viewport(ix)
            } else {
                list.item_is_below_viewport(ix)
            };
            out.filter(|out| *out).map(|_| (list.clone(), ix))
        })
    };
    // A focused row the reader scrolled wholly out (GPUI keeps it drawn below the rest): bring it back, then step
    // from it.
    if p.climbed == 0
        && let Some((list, ix)) =
            out_of_view(true, window, cx).or_else(|| out_of_view(false, window, cx))
    {
        list.scroll_to_reveal_item(ix);
        list.scroll_to(list.logical_scroll_top());
        set_pending(
            window,
            Some(Pending {
                climbed: p.climbed + 1,
                replay: Some(back),
                ..p
            }),
        );
        window.refresh();
        return false;
    }
    let from = window.focused(cx);
    // The walk's own climb scrolled the focused row out above, and it is drawn after the rest: step on from the
    // list's entry stop, so its first drawn row comes next.
    let left_row = (!back && p.climbed > 0)
        .then(|| out_of_view(true, window, cx))
        .flatten()
        .map(|(_, ix)| ix);
    if let (Some(_), Some((.., entry))) = (left_row, &start) {
        window.focus(entry, cx);
    }
    step(window, cx);
    let in_left_row = |window: &Window, cx: &App| {
        left_row.is_some()
            && start
                .as_ref()
                .and_then(|(_, _, rows, _)| rows.focused_row(window, cx))
                == left_row
    };
    for _ in 0..MAX_STEPS {
        if !in_left_row(window, cx) {
            break;
        }
        step(window, cx);
    }
    // Tab from above lands on a list's entry stop: the walk goes on from its first row, as in a fully drawn list.
    // Shift-Tab passes it.
    if left_row.is_none()
        && let Some(list) = list_entered(window)
    {
        if back || p.climbed >= MAX_STEPS {
            step(window, cx);
        } else {
            list.scroll_to(ListOffset {
                item_ix: 0,
                offset_in_item: px(0.),
            });
            set_pending(
                window,
                Some(Pending {
                    climbed: p.climbed + 1,
                    replay: Some(back),
                    ..p
                }),
            );
            window.refresh();
            return false;
        }
    }
    let moved = window
        .focused(cx)
        .is_some_and(|now| Some(&now) != from.as_ref())
        && !in_left_row(window, cx);
    let Some(((area, list, ..), from)) = start.zip(from) else {
        return finish(window, cx, p);
    };
    let more = if back {
        list.logical_scroll_top().item_ix > 0
    } else {
        let last = list.item_count().saturating_sub(1);
        list.bounds_for_item(last)
            .is_none_or(|b| b.bottom() > list.viewport_bounds().bottom() + px(0.5))
    };
    if (moved && area.contains_focused(window, cx)) || !more || p.climbed >= MAX_STEPS {
        return finish(window, cx, p);
    }
    let dy = if back {
        -(list.logical_scroll_top().offset_in_item + px(1.))
    } else {
        list.viewport_bounds().size.height / 2.
    };
    list.scroll_by(dy);
    // The user's own move, as a reveal is: a list following its end stops following.
    list.scroll_to(list.logical_scroll_top());
    set_pending(
        window,
        Some(Pending {
            climbed: p.climbed + 1,
            replay: Some(back),
            ..p
        }),
    );
    window.focus(&from, cx);
    window.refresh();
    false
}

/// A press done: the next queued one runs, in its own direction.
fn finish(window: &mut Window, cx: &mut App, p: Pending) -> bool {
    if p.queued == 0 {
        set_pending(window, None);
        return true;
    }
    let back = p.queued_back & 1 == 1;
    set_pending(
        window,
        Some(Pending {
            queued: p.queued - 1,
            queued_back: p.queued_back >> 1,
            ..Pending::default()
        }),
    );
    let handle = window.window_handle();
    cx.defer(move |cx| {
        let _ = handle.update(cx, |_, window, cx| {
            crate::focus_trap::replay(window, cx, back)
        });
    });
    true
}
