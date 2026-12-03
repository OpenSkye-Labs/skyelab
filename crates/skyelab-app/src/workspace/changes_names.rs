//! A Changes row's name, in two parts so a narrow list cuts it where names differ (#78, #104).

use crate::ui::h_flex;
use crate::workspace::changes_tree::slash_path;
use gpui::{IntoElement, ParentElement as _, Styled as _, prelude::FluentBuilder as _, px};

/// A folder row's name (`src/deep/nested/folder` when a chain is compacted): the chain before the last folder gives
/// way first, so the folder the files sit in stays whole (#78).
pub(super) fn folder_label(
    path: &std::path::Path,
    label: &str,
    window: &gpui::Window,
) -> impl IntoElement {
    let (head, last) = match label.rsplit_once('/') {
        Some((head, last)) => (Some(format!("{head}/")), last),
        None => (None, label),
    };
    two_part(
        format!("dir-head:{}", slash_path(path)),
        head,
        format!("dir:{}", slash_path(path)),
        last,
        Some(window),
        px(0.),
    )
}

/// A file row's name: the stem gives way first, so names that differ in their extension chain (`name-one.ts`,
/// `name-one.test.ts`) or at the stem's end still read differently in a narrow list (#78).
pub(super) fn file_label(
    path: &std::path::Path,
    label: &str,
    window: &gpui::Window,
) -> impl IntoElement {
    // From the first dot after the first character: `.gitignore` and `Makefile` have no extension chain, so the
    // whole name is one part.
    let first = label.chars().next().map_or(0, char::len_utf8);
    let (head, tail) = match label[first..].find('.') {
        Some(at) => (Some(label[..first + at].to_owned()), &label[first + at..]),
        None => (None, label),
    };
    // The stem keeps `MIN_SHOWN` letters (#201: a 20-letter name read "ab…cd.test.ts"); the Changes list stacks
    // above the diff where its column can't give it that (`changes_fit.rs`).
    let floor = head.as_deref().map_or(px(0.), |h| {
        text_width(&crate::ui::shown_text::readable_prefix(h), window)
    });
    two_part(
        format!("file-stem:{}", slash_path(path)),
        head,
        format!("file:{}", slash_path(path)),
        tail,
        None,
        floor,
    )
}

/// `head` then `tail` on one line, each cut in the middle when it doesn't fit; `head` gives way first. The tail never
/// shares the shrink with a head (GPUI cuts a text even a fraction of a pixel short), it is only capped at 80% of the
/// row's room; alone it is cut only when the room is smaller (capped, `scripts` read `sc…s`, #104).
/// One line of a row's name or the Changes heading (its text's line height).
const LINE: gpui::Pixels = px(20.);

/// `label` on a line it shows only while it fits there (its basis, at least): a one-line `flex_wrap` box whose first
/// item, a spacer as tall as the line, keeps line one, so a label without room wraps onto a second line the box hides
/// (#184: a stub, or a name clipped mid-letter, says nothing). The caller sizes the box in its row.
fn whole_or_gone(label: gpui::Div) -> gpui::Div {
    gpui::div()
        .flex()
        .flex_wrap()
        .h(LINE)
        .overflow_hidden()
        .min_w_0()
        .child(gpui::div().h(LINE))
        .child(label)
}

/// A heading cut at its end, given only the room its row leaves (zero basis): it keeps about `MIN_SHOWN` letters
/// or wraps out of sight, never a stub like "P…" (the stub rule, #184). The tab's tooltip keeps the whole title.
pub(in crate::workspace) fn readable_or_gone(label: gpui::Div) -> gpui::Div {
    // About six letters and the ellipsis at the heading's body size.
    const READABLE: gpui::Pixels = px(56.);
    gpui::div()
        .flex()
        .flex_wrap()
        .h(LINE)
        .overflow_hidden()
        .flex_basis(px(0.))
        .flex_grow(1.)
        .min_w_0()
        .child(gpui::div().h(LINE))
        .child(label.flex_1().min_w(READABLE).text_ellipsis())
}

/// The Changes heading's folder: its name (T3's repository name), whole or not at all; cut from its start it read
/// "…tics" (#184). The heading's tooltip keeps the whole path.
pub(in crate::workspace) fn heading_folder(dir: &std::path::Path, color: gpui::Hsla) -> gpui::Div {
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.display().to_string());
    whole_or_gone(
        crate::workspace::shown_text::label("changes-folder", name)
            .flex_shrink_0()
            .text_size(crate::ui::META)
            .text_color(color),
    )
    .flex_1()
}

fn two_part(
    head_key: String,
    head: Option<String>,
    tail_key: String,
    tail: &str,
    // `Some`: the head keeps `MIN_SHOWN` letters or goes (a folder chain, whose last folder names the row).
    measure_head: Option<&gpui::Window>,
    // `None` above: the stem's narrowest, its readable first letters.
    stem_floor: gpui::Pixels,
) -> impl IntoElement {
    let lone = head.is_none();
    h_flex()
        .flex_1()
        .min_w_0()
        .children(head.map(|head| {
            let Some(window) = measure_head else {
                // A file's stem keeps its readable first letters: the extension chain alone doesn't name the file.
                return crate::workspace::shown_text::label(head_key, head)
                    .min_w(stem_floor)
                    .flex_shrink(100.)
                    .text_right()
                    .text_ellipsis_middle()
                    .into_any_element();
            };
            // The head keeps `MIN_SHOWN` letters or goes (#184: "sr…/" said nothing): its box wraps onto a second
            // line it hides once the head's readable width no longer fits. The row's tooltip has the whole path.
            let (readable, whole) = (
                text_width(&crate::ui::shown_text::readable_prefix(&head), window),
                text_width(&head, window),
            );
            whole_or_gone(
                crate::workspace::shown_text::label(head_key, head)
                    .flex_basis(readable)
                    .flex_grow(1.)
                    .min_w_0()
                    .max_w(whole)
                    // A cut text comes out a little narrower than its box: the slack goes before it.
                    .text_right()
                    .text_ellipsis_middle(),
            )
            // Whole when there's room; it gives way first (a wrapping box has no max-content basis of its own).
            .flex_basis(whole)
            .flex_shrink(100.)
            .into_any_element()
        }))
        .child(
            crate::workspace::shown_text::label(tail_key, tail.to_owned())
                .text_ellipsis_middle()
                .map(|t| {
                    if lone {
                        t.min_w_0()
                    } else {
                        t.flex_shrink_0().max_w(gpui::relative(0.8))
                    }
                }),
        )
}

/// `text`'s width in a row's name (`META`), with a pixel of slack: GPUI cuts a text even a fraction short.
fn text_width(text: &str, window: &gpui::Window) -> gpui::Pixels {
    let size = crate::ui::META.to_pixels(window.rem_size());
    let run = window.text_style().to_run(text.len());
    window
        .text_system()
        .shape_line(text.to_owned().into(), size, &[run], None)
        .width
        + px(1.)
}
