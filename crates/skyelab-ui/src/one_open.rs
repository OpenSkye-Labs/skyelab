//! One open popup at a time (#253): opening a menu or popover closes the ones already open in its window, except
//! those the new one opens from inside (a field's menu in a picker popover keeps the picker).

use gpui::{App, FocusHandle, Global, Pixels, Point, Window, WindowId};
use std::collections::HashMap;

type Contains = Box<dyn Fn(Point<Pixels>, &App) -> bool>;
type Close = Box<dyn FnOnce(&mut Window, &mut App)>;

struct Entry {
    key: FocusHandle,
    contains: Contains,
    close: Close,
}

/// Each window's open popups, the newest last.
#[derive(Default)]
struct Open(HashMap<WindowId, Vec<Entry>>);

impl Global for Open {}

/// Records the popup `key` (its focus handle, as an id), opened from `at`, after closing every open one that doesn't contain `at`. `contains`
/// says whether a point falls on the popup; `close` closes it.
pub(crate) fn claim(
    key: FocusHandle,
    at: Point<Pixels>,
    contains: impl Fn(Point<Pixels>, &App) -> bool + 'static,
    close: impl FnOnce(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let id = window.window_handle().window_id();
    let mut stack = cx
        .default_global::<Open>()
        .0
        .remove(&id)
        .unwrap_or_default();
    let mut closing = Vec::new();
    while let Some(top) = stack.last() {
        if top.key == key || (top.contains)(at, cx) {
            break;
        }
        closing.extend(stack.pop());
    }
    stack.retain(|e| e.key != key);
    stack.push(Entry {
        key,
        contains: Box::new(contains),
        close: Box::new(close),
    });
    cx.default_global::<Open>().0.insert(id, stack);
    for e in closing {
        (e.close)(window, cx);
    }
}

/// Forgets the popup `key` once it has closed.
pub(crate) fn release(key: &FocusHandle, window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    if let Some(stack) = cx.default_global::<Open>().0.get_mut(&id) {
        stack.retain(|e| &e.key != key);
    }
}
