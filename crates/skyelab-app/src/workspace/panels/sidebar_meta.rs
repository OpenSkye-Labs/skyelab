//! Sizing the names on a sidebar row's meta line (#104).

use crate::ui;
use gpui::Styled as _;

/// A thread row's meta line text: a step under the title's time and status, so the title carries the row.
pub(super) const ROW_META: gpui::Rems = ui::MICRO;

/// `text`'s width in `META` (+1 px for rounding, `docs/gpui/fitting.md`).
pub(in crate::workspace) fn meta_width(text: &str, window: &gpui::Window) -> gpui::Pixels {
    text_width(text, ui::META, window)
}

pub(super) fn row_meta_width(text: &str, window: &gpui::Window) -> gpui::Pixels {
    text_width(text, ROW_META, window)
}

fn text_width(text: &str, size: gpui::Rems, window: &gpui::Window) -> gpui::Pixels {
    let style = window.text_style();
    let size = size.to_pixels(window.rem_size());
    window
        .text_system()
        .shape_line(
            text.to_owned().into(),
            size,
            &[style.to_run(text.len())],
            None,
        )
        .width
        + gpui::px(1.)
}

/// The meta line's names (#104): each starts at its full width (`fixed`, an icon, plus its `text`), and a crowded line
/// takes room from the account chip first ([`gives_way`]), then from the names by `shrink`, never below `floor` of
/// text (or its whole text when shorter). The project shrinks least, so two projects that share a start stay apart.
pub(super) fn shares_line(
    el: gpui::Div,
    fixed: gpui::Pixels,
    text: gpui::Pixels,
    shrink: f32,
    floor: gpui::Pixels,
) -> gpui::Div {
    el.flex_basis(fixed + text)
        .flex_shrink(shrink)
        .min_w(fixed + text.min(floor))
        .max_w(fixed + text)
}

/// The account chip on a crowded meta line: it gives way before the names, down to `readable` (its dot and
/// `MIN_SHOWN` letters, #184), never to a stub; [`account_named`] says when even that doesn't fit.
pub(super) fn gives_way(el: gpui::Div, readable: gpui::Pixels) -> gpui::Div {
    el.flex_shrink(1000.).min_w(readable)
}

/// A name's narrowest readable width on a meta line: its first `MIN_SHOWN` letters and "…" (all of a short one).
pub(super) fn readable_width(label: &str, window: &gpui::Window) -> gpui::Pixels {
    row_meta_width(&ui::shown_text::readable_prefix(label), window)
        .min(row_meta_width(label, window))
}

/// The account's narrowest readable width on a meta line: its dot, the badge's gap and the name's first letters.
pub(super) fn account_readable(label: &str, window: &gpui::Window) -> gpui::Pixels {
    gpui::px(6. + 6.) + row_meta_width(&ui::shown_text::readable_prefix(label), window)
}

/// Whether the account keeps its name: a `meta` line (unknown before the first frame: yes) less what the other items
/// need at their floors leaves its readable width. Otherwise it shows its dot alone (#184).
pub(super) fn account_named(
    meta: gpui::Pixels,
    others: gpui::Pixels,
    readable: gpui::Pixels,
) -> bool {
    meta <= gpui::Pixels::ZERO || meta - others >= readable
}

/// How wide an un-nested thread row's meta line was last frame. Rows share the sidebar's width, so one value serves
/// them all; the sidebar redraws when it moves (`docs/gpui/fitting.md`: a width one frame old).
#[derive(Clone, Default)]
pub(in crate::workspace) struct MetaWidth(std::rc::Rc<std::cell::Cell<gpui::Pixels>>);

/// What a nested row (under its group's row) gives up on the left: its 26 px indent for the row's own 10.
pub(super) const NESTED_INDENT: gpui::Pixels = gpui::px(16.);

impl MetaWidth {
    pub(super) fn get(&self, nested: bool) -> gpui::Pixels {
        let w = self.0.get();
        if nested { w - NESTED_INDENT } else { w }
    }

    /// Records an un-nested row's meta line width (place it inside the line, absolute and full size) and redraws
    /// `sidebar` when it moves by more than a pixel. Nested rows only read it: two sources could redraw each other.
    pub(super) fn recorder(
        &self,
        nested: bool,
        sidebar: gpui::WeakEntity<super::sidebar::Sidebar>,
    ) -> Option<impl gpui::IntoElement> {
        if nested {
            return None;
        }
        let cell = self.0.clone();
        let canvas = gpui::canvas(
            move |bounds, _, cx| {
                let w = bounds.size.width;
                if (w - cell.get()).abs() > gpui::px(1.) {
                    cell.set(w);
                    // Deferred: a notify sent mid-draw can be lost (docs/gpui/fitting.md).
                    cx.defer(move |cx| {
                        let _ = sidebar.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, _, _, _| {},
        );
        Some(canvas.absolute().size_full())
    }
}

/// The branch's icon (`size_3`) and its gap (`gap_0p5`): its own room, so only the names split the line.
pub(super) fn branch_icon_width(window: &gpui::Window) -> gpui::Pixels {
    gpui::rems(0.75 + 0.125).to_pixels(window.rem_size())
}

/// What line 3's items other than the account and the machine's name need at their floors, with the line's gaps: the
/// machine's icon, the spacer, the pull request, the branch's end (up to 56 px) and the provider's logo, as
/// `thread_row` lays them out.
pub(super) fn meta_floors(
    item: &super::sidebar::SidebarItem,
    marks: &super::sidebar::RowMarks,
    window: &gpui::Window,
) -> gpui::Pixels {
    use gpui::px;
    let (icon, gap) = (px(12.), px(2.));
    let mut items = vec![px(0.)]; // the spacer
    items.push(branch_icon_width(window) + px(2.)); // the machine's icon and its `gap_1`
    if let Some(pr) = &marks.pr {
        items.push(icon + gap + row_meta_width(&pr.label, window) + icon + gap);
    }
    if let Some(b) = &marks.branch {
        let end = b.rsplit_once('/').map_or(b.as_ref(), |(_, end)| end);
        items.push(branch_icon_width(window) + row_meta_width(end, window).min(px(56.)));
    }
    if matches!(item.account, Some(super::sidebar::RowAccount::Bound(_))) {
        items.push(icon);
    }
    // One gap (`gap_1`) between each pair, the account included, and the account's own margin (`ml_1`).
    items.iter().copied().fold(px(0.), |a, b| a + b) + px(4.) * (items.len() + 1) as f32
}

#[cfg(test)]
mod tests {
    use gpui::px;

    #[test]
    fn the_account_keeps_its_name_only_with_room_for_six_letters() {
        assert!(
            super::account_named(px(0.), px(500.), px(60.)),
            "before the first frame: the name"
        );
        assert!(super::account_named(px(220.), px(160.), px(60.)));
        assert!(
            !super::account_named(px(220.), px(161.), px(60.)),
            "short of room: the dot (#184)"
        );
    }
}
