//! A one-line label whose drawn text tests can read back. GPUI cuts an overflowing label at paint time
//! (`text_ellipsis*`), so only the laid-out text says what a narrow row really shows (#78, #83).

use gpui::{
    Div, InteractiveElement as _, IntoElement, ParentElement, SharedString, Styled, StyledText, div,
};

/// `text` in a div tests find by `key` (`debug_selector`); the caller sets how it is cut.
pub(crate) fn label(key: impl Into<String>, text: impl Into<SharedString>) -> Div {
    let key = key.into();
    let text = StyledText::new(text.into());
    #[cfg(test)]
    let painted = record(&key, &text);
    let label = div()
        .whitespace_nowrap()
        .overflow_hidden()
        .debug_selector(move || key)
        .child(text.into_any_element());
    // A copy laid out only to measure it (a dock tab's title) is never prepainted: tests skip it.
    #[cfg(test)]
    let label = label.child(crate::ui::on_prepaint(move |_, _, _| painted.set(true)));
    label
}

#[cfg(test)]
thread_local! {
    static SHOWN: std::cell::RefCell<Vec<Shown>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A label's key, its text layout, and whether it was painted.
#[cfg(test)]
type Shown = (String, gpui::TextLayout, std::rc::Rc<std::cell::Cell<bool>>);

#[cfg(test)]
fn record(key: &str, text: &StyledText) -> std::rc::Rc<std::cell::Cell<bool>> {
    let painted = std::rc::Rc::default();
    SHOWN.with(|s| {
        s.borrow_mut().push((
            key.to_owned(),
            text.layout().clone(),
            std::rc::Rc::clone(&painted),
        ))
    });
    painted
}

/// Forgets what was drawn, so the next frame's labels are the only ones [`shown`] reads.
#[cfg(test)]
pub(crate) fn clear() {
    SHOWN.with(|s| s.borrow_mut().clear());
}

/// The text each label under `key` was drawn with (cut included) and its widest line, newest draw first; labels
/// built but never painted are skipped (a dock tab's title is also laid out alone, uncut, only to measure it).
#[cfg(test)]
pub(crate) fn shown(key: &str) -> Vec<(String, gpui::Pixels)> {
    SHOWN.with(|s| {
        s.borrow()
            .iter()
            .rev()
            .filter(|(k, _, painted)| k == key && painted.get())
            .filter_map(|(_, l, _)| {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let width = l
                        .line_layouts()
                        .iter()
                        .map(|w| w.width())
                        .fold(gpui::px(0.), gpui::Pixels::max);
                    (l.text(), width)
                }))
                .ok()
            })
            .collect()
    })
}

/// Every key drawn since the last [`clear`], once each.
#[cfg(all(test, unix))] // read only by narrow_stress_fit_test, which runs the unix-only fake agent
pub(crate) fn keys() -> Vec<String> {
    SHOWN.with(|s| {
        let mut keys: Vec<String> = s.borrow().iter().map(|(k, _, _)| k.clone()).collect();
        keys.sort();
        keys.dedup();
        keys
    })
}
