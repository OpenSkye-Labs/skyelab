//! A table: text a step smaller than the body, columns measured from their widest cell line and never narrower than
//! their widest word (T3's `word-break: normal`, #187), rows of cells and slack on one grid, the header filled, body
//! rows hovered, and the table actions below. A table whose words can't fit scrolls sideways, its hiding edges faded
//! (#199).

use super::blocks::{Draw, Opts, gapped};
use super::flow::Item;
use super::image;
use super::wrap::{inset, shape, size_ranges, slice};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    StatefulInteractiveElement as _, Styled as _, TextStyle, TextStyleRefinement, Window, div, px,
    rems,
};
use skyelab_core::markdown::{Align, Paragraph, Table};

/// A cell's horizontal padding (`px_3` each side), the narrowest a column measures, and the divider after every
/// column but the last.
const CELL_PAD: f32 = 24.;
const CELL_MIN: f32 = 48.;
const DIVIDER: f32 = 1.;
/// Cells grow first (all at once, each frozen at its content width), the slack beside them only after.
const CELL_GROW: f32 = 1e6;
const SLACK_GROW: f32 = 1.;

/// A column's layout widths, the divider after it left out.
struct Column {
    min: f32,
    max: f32,
}

impl Draw<'_> {
    pub fn table(
        &self,
        table: &Table,
        opts: &Opts,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let text_size = self.body * (14. / 15.);
        let col_count = table.rows.iter().map(Vec::len).max().unwrap_or(0);
        let size = TextStyleRefinement {
            font_size: Some(text_size.into()),
            ..Default::default()
        };
        // shortcut: columns are measured every frame; the engine keeps them on the parsed table. 7d-1c-2's perf run
        // matched main without it; add a cache if a profile shows the measure.
        let measured = window.with_text_style(Some(size), |window| {
            self.measure(table, col_count, window, cx)
        });
        let floor_cap = f32::from(rems(4.).to_pixels(window.rem_size()));
        let scale = window.scale_factor();
        // Rounded up to device pixels: a column that lost a fraction of one would wrap its widest line.
        let ceil = |w: f32| (w * scale).ceil() / scale;
        let columns: Vec<Column> = measured
            .iter()
            .enumerate()
            .map(|(ix, &(w, word))| {
                let divider = if ix + 1 < col_count { DIVIDER } else { 0. };
                let max = ceil(w - divider);
                Column {
                    min: ceil(w.min(floor_cap).max(word) - divider).min(max),
                    max,
                }
            })
            .collect();
        // The cells never shrink under their floors: past the frame's width the content scrolls sideways.
        let floor = columns.iter().map(|c| c.min).sum::<f32>()
            + DIVIDER * col_count.saturating_sub(1) as f32;
        // shortcut: a table without a span (in HTML) is keyed by its place among its siblings, as the engine keyed it,
        // so two such tables in two HTML blocks share their ids (their copy button's and their sideways scroll
        // offset); a stable unique key needs spans for HTML children (the parse's node addresses change with every
        // parse).
        let id = table.span.as_ref().map_or(opts.ix, |s| s.start);
        // #199: the scroll offset outlives the frame, so the edge fades (T3's scroll fade) can read what hides.
        let scroll = window
            .use_keyed_state(("own-table-scroll", id), cx, |_, _| {
                gpui::ScrollHandle::new()
            })
            .read(cx)
            .clone();
        let (left, right, fades_check) =
            crate::edge_fade::edge_fades(&scroll, px(0.), self.style.table_background, window);
        let corner = self.style.radius - px(1.);
        // The border and fill sit on a box around the scroller, so the fades lie inside the border and stay put.
        let frame = div()
            .debug_selector(|| "own-table".into())
            .relative()
            .w_full()
            .text_size(text_size)
            .bg(self.style.table_background)
            .border_1()
            .border_color(self.style.border)
            .rounded(self.style.radius)
            .child(
                div()
                    .id(("table", id))
                    .w_full()
                    // Clipped inside the border as before; a vertical wheel passes on to the timeline.
                    .overflow_hidden()
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&scroll)
                    .child(
                        div()
                            .debug_selector(|| "own-table-content".into())
                            .w_full()
                            .min_w(px(floor))
                            .children(self.rows(table, &columns, window, cx)),
                    ),
            )
            .children(left.map(|d| {
                d.debug_selector(|| "own-table-fade-left".into())
                    .rounded_l(corner)
            }))
            .children(right.map(|d| {
                d.debug_selector(|| "own-table-fade-right".into())
                    .rounded_r(corner)
            }))
            .child(fades_check);
        let actions = self.hooks.table_actions.as_ref().map(|actions| {
            div()
                .id(("table-actions", id))
                .mt_1()
                .child(actions(&table.data(), window, cx))
        });
        gapped(
            div()
                .w_full()
                .child(frame)
                .children(actions)
                .into_any_element(),
            self.gap(opts),
        )
    }

    /// Each row a flex row on the columns' grid: a cell grows to its content width and never below its floor, its
    /// slack (carrying the divider) placed by the column's alignment takes what is left. A ragged row keeps empty
    /// cells in place.
    fn rows(
        &self,
        table: &Table,
        columns: &[Column],
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let total = columns.iter().map(|c| c.max).sum::<f32>().max(1.);
        let border = self.style.border;
        let slack = |grow: f32| {
            div()
                .flex_basis(px(0.))
                .flex_grow(grow)
                .flex_shrink(0.)
                .border_color(border)
        };
        // The first and last rows' corners follow the frame's, inside its 1 px border.
        let corner = (self.style.radius - px(1.)).max(Pixels::ZERO);
        let (count, last_col) = (table.rows.len(), columns.len().saturating_sub(1));
        let mut ordinal = 0;
        let mut rows = Vec::with_capacity(count);
        for (row_ix, row) in table.rows.iter().enumerate() {
            let mut cells = Vec::with_capacity(columns.len() * 2);
            for (ix, column) in columns.iter().enumerate() {
                let mut leaf = None;
                let content = row.get(ix).map(|cell| {
                    ordinal += 1;
                    let key = table.span.as_ref().map(|s| (s.start, ordinal));
                    leaf = Some(super::select::leaf_key(key, cell));
                    self.paragraph(cell, key, window, cx)
                });
                let align = table.aligns.get(ix).copied().unwrap_or_default();
                let grow = SLACK_GROW * column.max / total;
                let (lead, trail) = match align {
                    Align::None | Align::Left => (0., grow),
                    Align::Center => (grow / 2., grow / 2.),
                    Align::Right => (grow, 0.),
                };
                if lead > 0. {
                    cells.push(slack(lead).into_any_element());
                }
                let cell = div()
                    // Scopes the ids in the cell (a paragraph's is its table's start).
                    .id(("cell", ix))
                    .flex_basis(px(0.))
                    .flex_grow(CELL_GROW)
                    .min_w(px(column.min))
                    .max_w(px(column.max))
                    .overflow_hidden()
                    .when(align == Align::Center, |d| {
                        d.flex().flex_col().items_center()
                    })
                    .when(align == Align::Right, |d| d.flex().flex_col().items_end())
                    .px_3()
                    .py(px(7.))
                    .children(content)
                    .into_any_element();
                // The cell's box, padding and all, holds a selection that starts in it.
                cells.push(match (self.frame, leaf) {
                    (Some(frame), Some(leaf)) => super::select::Mark {
                        frame: frame.clone(),
                        what: super::select::Marked::Cell(leaf),
                        child: cell,
                    }
                    .into_any_element(),
                    _ => cell,
                });
                if trail > 0. || ix < last_col {
                    cells.push(
                        slack(trail)
                            .when(ix < last_col, |d| d.border_r_1())
                            .into_any_element(),
                    );
                }
            }
            rows.push(
                div()
                    .id(("row", row_ix))
                    .w_full()
                    .when(row_ix + 1 < count, |d| d.border_b_1())
                    .border_color(border)
                    .flex()
                    .flex_row()
                    .when(row_ix == 0, |d| {
                        d.bg(self.style.table_head)
                            .text_color(self.style.table_head_foreground)
                            .rounded_tl(corner)
                            .rounded_tr(corner)
                    })
                    .when(row_ix + 1 == count, |d| {
                        d.rounded_bl(corner).rounded_br(corner)
                    })
                    .when(row_ix > 0, |d| {
                        let hover = self.style.table_hover;
                        d.hover(move |d| d.bg(hover))
                    })
                    .children(cells)
                    .into_any_element(),
            );
        }
        rows
    }

    /// Every column's content width and its widest word: the widest line of its cells (inline code at its size with
    /// its insets; a cell with an image as the inline flow lays it out) plus the cell's padding and the divider, at
    /// least [`CELL_MIN`]; the widest word likewise (a cell with an image counts none: it shrinks as before).
    fn measure(
        &self,
        table: &Table,
        col_count: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<(f32, f32)> {
        let style = window.text_style();
        let mut widths = vec![(CELL_MIN, 0f32); col_count];
        for row in &table.rows {
            for (ix, cell) in row.iter().enumerate() {
                let (w, word) = if cell.inlines.iter().any(|i| i.image.is_some()) {
                    (self.flow_width(cell, &style, window, cx), 0.)
                } else {
                    self.text_width(cell, &style, window)
                };
                let divider = if ix + 1 < col_count { DIVIDER } else { 0. };
                let (width, widest) = &mut widths[ix];
                *width = width.max(w + CELL_PAD + divider);
                if word > 0. {
                    *widest = widest.max(word + CELL_PAD + divider);
                }
            }
        }
        widths
    }

    /// The widest line of a text cell, each line trimmed, and its widest word (a run between white space), each
    /// piece of one size shaped on its own.
    fn text_width(&self, cell: &Paragraph, style: &TextStyle, window: &Window) -> (f32, f32) {
        let font_size = style.font_size.to_pixels(window.rem_size());
        let (text, runs, _) = self.text_runs(cell);
        let width = |start: usize, end: usize| {
            let span_runs = slice(&runs, start, end);
            let mut w = Pixels::ZERO;
            for (range, scale) in size_ranges(end - start, &span_runs, font_size) {
                let piece = slice(&span_runs, range.start, range.end);
                w += inset(&piece) * 2.;
                let text_runs = super::text::text_runs(range.len(), style, &piece);
                let at = start + range.start..start + range.end;
                w += shape(&text[at], font_size * scale, &text_runs, window).width;
            }
            f32::from(w)
        };
        let (mut widest, mut widest_word) = (0f32, 0f32);
        let mut line_start = 0;
        for line in text.split('\n') {
            let start = line_start + (line.len() - line.trim_start().len());
            line_start += line.len() + 1;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            widest = widest.max(width(start, start + trimmed.len()));
            for word in words(trimmed) {
                widest_word = widest_word.max(width(start + word.start, start + word.end));
            }
        }
        (widest, widest_word)
    }

    /// A cell holding an image: its unwrapped inline flow's width, images at their measured size.
    fn flow_width(
        &self,
        cell: &Paragraph,
        style: &TextStyle,
        window: &mut Window,
        cx: &mut App,
    ) -> f32 {
        let items = self.flow_items(cell, None);
        let line_height = window.line_height();
        let images: Vec<_> = items
            .iter()
            .enumerate()
            .map(|(ix, item)| match item {
                Item::Image(i) => Some(image::measure(
                    ix,
                    &i.source,
                    i.size,
                    line_height,
                    window,
                    cx,
                )),
                Item::Text(_) => None,
            })
            .collect();
        let laid = super::flow_layout::layout(&items, &images, style, None, window);
        f32::from(laid.size.width)
    }
}

/// The words a line breaks between: runs without white space, each CJK character a word of its own (it breaks
/// anywhere, as a browser breaks it).
fn words(line: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
    for (ix, ch) in line.char_indices() {
        let alone = !ch.is_whitespace() && is_cjk(ch);
        if ch.is_whitespace() || alone {
            if let Some(s) = start.take() {
                out.push(s..ix);
            }
            if alone {
                out.push(ix..ix + ch.len_utf8());
            }
        } else if start.is_none() {
            start = Some(ix);
        }
    }
    if let Some(s) = start {
        out.push(s..line.len());
    }
    out
}

fn is_cjk(ch: char) -> bool {
    matches!(ch as u32,
        0x2E80..=0x303F | 0x3040..=0x30FF | 0x3100..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF
        | 0x20000..=0x3FFFF)
}

#[cfg(test)]
mod tests {
    #[test]
    fn words_split_at_white_space_and_between_cjk_characters() {
        let line = "see scripts/check-intents.ts:13 表格 x";
        let words: Vec<&str> = super::words(line).into_iter().map(|r| &line[r]).collect();
        assert_eq!(
            words,
            ["see", "scripts/check-intents.ts:13", "表", "格", "x"]
        );
        // The ideographic space is a break, not a word.
        let line = "表\u{3000}格";
        let words: Vec<&str> = super::words(line).into_iter().map(|r| &line[r]).collect();
        assert_eq!(words, ["表", "格"]);
    }
}
