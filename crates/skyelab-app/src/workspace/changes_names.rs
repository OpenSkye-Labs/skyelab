//! A Changes row's name, in two parts so a narrow list cuts it where names differ (#78, #104).

use crate::ui::h_flex;
use crate::workspace::changes_tree::slash_path;
use gpui::{IntoElement, ParentElement as _, Styled as _, prelude::FluentBuilder as _, px};

/// A folder row's name (`src/deep/nested/folder` when a chain is compacted): the chain before the last folder gives
/// way first, so the folder the files sit in stays whole (#78).
pub(super) fn folder_label(path: &std::path::Path, label: &str) -> impl IntoElement {
    let (head, last) = match label.rsplit_once('/') {
        Some((head, last)) => (Some(format!("{head}/")), last),
        None => (None, label),
    };
    two_part(
        format!("dir-head:{}", slash_path(path)),
        head,
        format!("dir:{}", slash_path(path)),
        last,
    )
}

/// A file row's name: the stem gives way first, so names that differ in their extension chain (`name-one.ts`,
/// `name-one.test.ts`) or at the stem's end still read differently in a narrow list (#78).
pub(super) fn file_label(path: &std::path::Path, label: &str) -> impl IntoElement {
    // From the first dot after the first character: `.gitignore` and `Makefile` have no extension chain, so the
    // whole name is one part.
    let first = label.chars().next().map_or(0, char::len_utf8);
    let (head, tail) = match label[first..].find('.') {
        Some(at) => (Some(label[..first + at].to_owned()), &label[first + at..]),
        None => (None, label),
    };
    two_part(
        format!("file-stem:{}", slash_path(path)),
        head,
        format!("file:{}", slash_path(path)),
        tail,
    )
}

/// `head` then `tail` on one line, each cut in the middle when it doesn't fit; `head` gives way first. The tail never
/// shares the shrink with a head (GPUI cuts a text even a fraction of a pixel short), it is only capped at 80% of the
/// row's room; alone it is cut only when the room is smaller (capped, `scripts` read `sc…s`, #104).
fn two_part(
    head_key: String,
    head: Option<String>,
    tail_key: String,
    tail: &str,
) -> impl IntoElement {
    let lone = head.is_none();
    h_flex()
        .flex_1()
        .min_w_0()
        .children(head.map(|head| {
            // Never only an ellipsis: a letter or two of the head stays.
            crate::workspace::shown_text::label(head_key, head)
                .min_w(px(16.))
                .flex_shrink(100.)
                // A cut text comes out a little narrower than its box: the slack goes before it, not into the name.
                .text_right()
                .text_ellipsis_middle()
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
