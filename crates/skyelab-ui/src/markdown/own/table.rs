//! A table as the engine draws one under our skin (it sets no horizontal scroll): text a step smaller than the body,
//! columns measured from their widest cell line, rows of cells and slack on one grid, the header filled, body rows
//! hovered, and the table actions below.

use super::blocks::{Draw, Opts, gapped};
use super::flow::Item;
use super::image;
use super::wrap::{inset, shape, size_ranges, slice};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Styled as _,
    TextStyle, TextStyleRefinement, Window, div, px, rems,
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
        let widths = window.with_text_style(Some(size), |window| {
            self.measure(table, col_count, window, cx)
        });
        let floor_cap = f32::from(rems(4.).to_pixels(window.rem_size()));
        let scale = window.scale_factor();
        // Rounded up to device pixels: a column that lost a fraction of one would wrap its widest line.
        let ceil = |w: f32| (w * scale).ceil() / scale;
        let columns: Vec<Column> = widths
            .iter()
            .enumerate()
            .map(|(ix, &w)| {
                let divider = if ix + 1 < col_count { DIVIDER } else { 0. };
                let max = ceil(w - divider);
                Column {
                    min: ceil(w.min(floor_cap) - divider).min(max),
                    max,
                }
            })
            .collect();
        // shortcut: a table without a span (in HTML) is keyed by its place among its siblings, as the engine keyed it,
        // so two such tables in two HTML blocks share their ids (and their copy button's); a stable unique key needs
        // spans for HTML children (the parse's node addresses change with every parse).
        let id = table.span.as_ref().map_or(opts.ix, |s| s.start);
        let frame = div()
            .id(("table", id))
            .debug_selector(|| "own-table".into())
            .w_full()
            .overflow_hidden()
            .text_size(text_size)
            .bg(self.style.table_background)
            .border_1()
            .border_color(self.style.border)
            .rounded(self.style.radius)
            .children(self.rows(table, &columns, window, cx));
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

    /// Every column's content width: the widest line of its cells (inline code at its size with its insets; a cell
    /// with an image as the inline flow lays it out) plus the cell's padding and the divider, at least
    /// [`CELL_MIN`].
    fn measure(
        &self,
        table: &Table,
        col_count: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<f32> {
        let style = window.text_style();
        let mut widths = vec![CELL_MIN; col_count];
        for row in &table.rows {
            for (ix, cell) in row.iter().enumerate() {
                let w = if cell.inlines.iter().any(|i| i.image.is_some()) {
                    self.flow_width(cell, &style, window, cx)
                } else {
                    self.text_width(cell, &style, window)
                };
                let divider = if ix + 1 < col_count { DIVIDER } else { 0. };
                widths[ix] = widths[ix].max(w + CELL_PAD + divider);
            }
        }
        widths
    }

    /// The widest line of a text cell, each line trimmed, each piece of one size shaped on its own.
    fn text_width(&self, cell: &Paragraph, style: &TextStyle, window: &Window) -> f32 {
        let font_size = style.font_size.to_pixels(window.rem_size());
        let (text, runs, _) = self.text_runs(cell);
        let mut widest = 0f32;
        let mut line_start = 0;
        for line in text.split('\n') {
            let start = line_start + (line.len() - line.trim_start().len());
            line_start += line.len() + 1;
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let line_runs = slice(&runs, start, start + line.len());
            let mut w = Pixels::ZERO;
            for (range, scale) in size_ranges(line.len(), &line_runs, font_size) {
                let piece = slice(&line_runs, range.start, range.end);
                w += inset(&piece) * 2.;
                let text_runs = super::text::text_runs(range.len(), style, &piece);
                w += shape(&line[range], font_size * scale, &text_runs, window).width;
            }
            widest = widest.max(f32::from(w));
        }
        widest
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
