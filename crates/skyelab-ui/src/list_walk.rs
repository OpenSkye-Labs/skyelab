//! Tab and Shift-Tab walk a GPUI `list` as if every row were drawn (docs/gpui/keyboard.md, "Focus model", rule 3).
//! A `list` paints only the rows in view and tab stops are registered at paint, so a step from a row's control past
//! the drawn rows left the list while rows with controls sat undrawn beyond them (#209). A list registers its state
//! and a handle containing its rows ([`ListWalk::walks_tab`]); when a step started inside it leaves it while rows
//! remain that way, the list scrolls about one row through its own API, the focus goes back, and the step runs again
//! once that row is drawn. A press made while that runs waits its turn.

use crate::FocusableRows;
use gpui::{
    App, FocusHandle, InteractiveElement, ListState, ParentElement, Styled, WeakFocusHandle,
    Window, WindowId, canvas, px,
};
use std::cell::RefCell;

/// Rows climbed for one key press before giving up (each takes a frame).
const MAX_STEPS: u8 = 8;

thread_local! {
    /// The lists drawn so far, by window: their rows' handle and state. A list's entry is replaced each frame.
    static LISTS: RefCell<Vec<(WindowId, WeakFocusHandle, ListState, FocusableRows)>> =
        const { RefCell::new(Vec::new()) };
    /// Per window: the press being replayed (rows climbed so far) and the presses queued behind it.
    static PENDING: RefCell<Vec<(WindowId, Pending)>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Copy, Default)]
struct Pending {
    climbed: u8,
    queued: u8,
    /// The step to run again once the list has drawn the row it scrolled in (Shift-Tab when true).
    replay: Option<bool>,
    /// A key press to send again then, through its action ([`replay_after_draw`]).
    resend: Option<bool>,
}

pub trait ListWalk: InteractiveElement + ParentElement + Styled + Sized {
    /// Tab and Shift-Tab started on a control inside `focus` (a handle this list's wrapper tracks) walk `list`'s
    /// undrawn rows too, and one started in a row scrolled out of view (kept drawn by `rows`) brings it back first.
    fn walks_tab(self, list: &ListState, rows: &FocusableRows, focus: &FocusHandle) -> Self {
        let (list, rows, focus) = (list.clone(), rows.clone(), focus.downgrade());
        self.child(
            canvas(
                move |_, window, _| {
                    let id = window.window_handle().window_id();
                    LISTS.with_borrow_mut(|lists| {
                        lists.retain(|(_, h, _, _)| h.upgrade().is_some() && *h != focus);
                        lists.push((id, focus, list, rows));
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
) -> Option<(FocusHandle, ListState, FocusableRows)> {
    let id = window.window_handle().window_id();
    LISTS.with_borrow(|lists| {
        lists.iter().rev().find_map(|(w, h, list, rows)| {
            let h = h
                .upgrade()
                .filter(|h| *w == id && h.contains_focused(window, cx))?;
            Some((h, list.clone(), rows.clone()))
        })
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
    let (back, resend) = match (p.replay.take(), p.resend.take()) {
        (Some(back), _) => (back, false),
        (None, Some(back)) => (back, true),
        (None, None) => return None,
    };
    set_pending(window, Some(p));
    Some((back, resend))
}

fn pending(window: &Window) -> Option<Pending> {
    let id = window.window_handle().window_id();
    PENDING.with_borrow(|p| p.iter().find(|(w, _)| *w == id).map(|(_, p)| *p))
}

fn set_pending(window: &Window, value: Option<Pending>) {
    let id = window.window_handle().window_id();
    PENDING.with_borrow_mut(|p| {
        p.retain(|(w, _)| *w != id);
        if let Some(v) = value {
            p.push((id, v));
        }
    });
}

/// Whether a press must wait: a replay is under way. The press is queued behind it.
pub(crate) fn queue_behind_replay(window: &Window) -> bool {
    let Some(p) = pending(window).filter(|p| p.climbed > 0) else {
        return false;
    };
    set_pending(
        window,
        Some(Pending {
            queued: p.queued.saturating_add(1),
            ..p
        }),
    );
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
    // A focused row scrolled wholly out (GPUI keeps it drawn below the rest): bring it back, then step from it.
    if let Some((_, list, rows)) = &start
        && let Some(ix) = rows.focused_row(window, cx)
        && (list.item_is_above_viewport(ix) == Some(true)
            || list.item_is_below_viewport(ix) == Some(true))
        && p.climbed < MAX_STEPS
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
    step(window, cx);
    let Some(((area, list, _), from)) = start.zip(from) else {
        return finish(window, cx, back, p.queued);
    };
    let more = if back {
        list.logical_scroll_top().item_ix > 0
    } else {
        let last = list.item_count().saturating_sub(1);
        list.bounds_for_item(last)
            .is_none_or(|b| b.bottom() > list.viewport_bounds().bottom() + px(0.5))
    };
    if area.contains_focused(window, cx) || !more || p.climbed >= MAX_STEPS {
        return finish(window, cx, back, p.queued);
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

/// A press done: the next queued one runs.
fn finish(window: &mut Window, cx: &mut App, back: bool, queued: u8) -> bool {
    if queued == 0 {
        set_pending(window, None);
        return true;
    }
    set_pending(
        window,
        Some(Pending {
            climbed: 0,
            queued: queued - 1,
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
