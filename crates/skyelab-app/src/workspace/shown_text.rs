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
    record(&key, &text);
    div()
        .whitespace_nowrap()
        .overflow_hidden()
        .debug_selector(move || key)
        .child(text.into_any_element())
}

#[cfg(test)]
thread_local! {
    static SHOWN: std::cell::RefCell<Vec<(String, gpui::TextLayout)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
fn record(key: &str, text: &StyledText) {
    SHOWN.with(|s| s.borrow_mut().push((key.to_owned(), text.layout().clone())));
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
            .filter(|(k, _)| k == key)
            .filter_map(|(_, l)| {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    l.bounds(); // panics for a layout that was never painted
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
        let mut keys: Vec<String> = s.borrow().iter().map(|(k, _)| k.clone()).collect();
        keys.sort();
        keys.dedup();
        keys
    })
}
