//! A one-line label whose drawn text tests can read back, the kit's and the app's (`test-support` records it). GPUI
//! cuts an overflowing label at paint time (`text_ellipsis*`), so only the laid-out text says what a narrow row really
//! shows (#78, #83).

use gpui::{
    Div, InteractiveElement as _, IntoElement, ParentElement, SharedString, Styled, StyledText, div,
};

/// `text` in a div tests find by `key` (`debug_selector`); the caller sets how it is cut.
pub fn label(key: impl Into<String>, text: impl Into<SharedString>) -> Div {
    let key = key.into();
    let text = StyledText::new(text.into());
    #[cfg(any(test, feature = "test-support"))]
    let painted = record(&key, &text);
    let label = div()
        .whitespace_nowrap()
        .overflow_hidden()
        .debug_selector(move || key)
        .child(text.into_any_element());
    // A copy laid out only to measure it (a dock tab's title) is never prepainted, and one its clip hides (wrapped out
    // of a one-line box) shows nothing: tests skip both.
    #[cfg(any(test, feature = "test-support"))]
    let label = label.child(crate::on_prepaint(move |at, window, _| {
        let clip = window.content_mask().bounds;
        if clip.intersect(&at).size.width > gpui::px(0.)
            && clip.intersect(&at).size.height > gpui::px(0.)
        {
            painted.set(Some(at));
        }
    }));
    label
}

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    static SHOWN: std::cell::RefCell<Vec<Shown>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A label's key, its text layout, and where it was painted (`None`: never).
#[cfg(any(test, feature = "test-support"))]
type Painted = std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>;
#[cfg(any(test, feature = "test-support"))]
type Shown = (String, gpui::TextLayout, Painted);

#[cfg(any(test, feature = "test-support"))]
fn record(key: &str, text: &StyledText) -> Painted {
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
#[cfg(any(test, feature = "test-support"))]
pub fn clear() {
    SHOWN.with(|s| s.borrow_mut().clear());
}

/// The text each label under `key` was drawn with (cut included) and its widest line, newest draw first; labels
/// built but never painted are skipped (a dock tab's title is also laid out alone, uncut, only to measure it).
#[cfg(any(test, feature = "test-support"))]
pub fn shown(key: &str) -> Vec<(String, gpui::Pixels)> {
    SHOWN.with(|s| {
        s.borrow()
            .iter()
            .rev()
            .filter(|(k, _, painted)| k == key && painted.get().is_some())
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

/// The text each label under `key` was drawn with and where its box was painted, newest draw first.
#[cfg(any(test, feature = "test-support"))]
pub fn shown_at(key: &str) -> Vec<(String, gpui::Bounds<gpui::Pixels>)> {
    SHOWN.with(|s| {
        s.borrow()
            .iter()
            .rev()
            .filter(|(k, _, _)| k == key)
            .filter_map(|(_, l, painted)| {
                let at = painted.get()?;
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| l.text()))
                    .ok()
                    .map(|t| (t, at))
            })
            .collect()
    })
}

/// Every key drawn since the last [`clear`], once each.
#[cfg(any(test, feature = "test-support"))]
pub fn keys() -> Vec<String> {
    SHOWN.with(|s| {
        let mut keys: Vec<String> = s.borrow().iter().map(|(k, _, _)| k.clone()).collect();
        keys.sort();
        keys.dedup();
        keys
    })
}

/// The fewest letters a cut label keeps (#184): fewer ("● …", "…tics") names nothing, so a label that can't keep
/// them shows its short form instead (an icon, the account's dot), with the whole text in its tooltip and name.
pub const MIN_SHOWN: usize = 6;

/// `text` cut to its first [`MIN_SHOWN`] letters and "…", or whole when that's no shorter: the narrowest form a
/// label may draw, to measure its floor.
pub fn readable_prefix(text: &str) -> String {
    if text.chars().count() <= MIN_SHOWN + 1 {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(MIN_SHOWN).collect();
    cut.push('…');
    cut
}

/// `text` cut to "…" and its last [`MIN_SHOWN`] letters, or whole when that's no shorter: the floor of a label cut
/// at its start (a branch, whose end tells it apart).
pub fn readable_suffix(text: &str) -> String {
    let n = text.chars().count();
    if n <= MIN_SHOWN + 1 {
        return text.to_owned();
    }
    std::iter::once('…')
        .chain(text.chars().skip(n - MIN_SHOWN))
        .collect()
}

/// Whether `drawn` is a cut label left with fewer than [`MIN_SHOWN`] letters.
pub fn is_stub(drawn: &str) -> bool {
    drawn.contains('…')
        && drawn
            .chars()
            .filter(|c| *c != '…' && !c.is_whitespace())
            .count()
            < MIN_SHOWN
}

#[cfg(test)]
mod stub_tests {
    #[test]
    fn a_cut_label_keeps_six_letters_or_is_a_stub() {
        for stub in ["…", "● …", "…tics", "Ch…s", "Claud…"] {
            assert!(super::is_stub(stub), "{stub:?} is a stub");
        }
        for fine in [
            "Claude",
            "Claude…",
            "…analytics",
            "Side c…t 2",
            "Files",
            "Go",
        ] {
            assert!(!super::is_stub(fine), "{fine:?} is readable");
        }
        assert_eq!(super::readable_prefix("Claude (work laptop)"), "Claude…");
        assert!(!super::is_stub(&super::readable_prefix(
            "Claude (work laptop)"
        )));
        assert_eq!(
            super::readable_prefix("Persona"),
            "Persona",
            "seven letters: whole, as short as a cut"
        );
    }
}
