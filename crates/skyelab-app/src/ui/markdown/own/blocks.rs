//! Our parse drawn as blocks: the gaps between them, headings, quotes, rules and custom blocks; paragraphs and code
//! blocks are in `paragraph.rs`, lists in `list.rs`. Metrics are relative to the body text, as the engine's.

use super::style::Style;
use super::view::Hooks;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FontWeight, Hsla, IntoElement, ParentElement as _, Pixels, Rems, Styled as _,
    Window, div, px, relative, rems,
};
use skyelab_core::markdown::{Block, Document};
use std::collections::HashMap;
use std::ops::Range;

pub(super) use super::paragraph::HighlightCache;

/// A leaf of the rendered text: a paragraph's, heading's or code block's text, keyed by its block's source start,
/// and where it starts in the rendered text.
pub(super) struct Leaf {
    pub key: usize,
    pub start: usize,
    pub text: String,
}

/// The leaves of `blocks`, at the offsets the rendered text gives them (`Rendered`: each block's text then a newline,
/// quotes adding theirs after their children, lists not).
pub(super) fn leaves(blocks: &[Block]) -> Vec<Leaf> {
    fn walk(block: &Block, at: &mut usize, out: &mut Vec<Leaf>) {
        let start = *at;
        let leaf = |key: Option<usize>, text: String, at: &mut usize, out: &mut Vec<Leaf>| {
            if let Some(key) = key {
                out.push(Leaf {
                    key,
                    start: *at,
                    text: text.clone(),
                });
            }
            *at += text.len();
        };
        match block {
            Block::Quote { children, .. } => children.iter().for_each(|c| walk(c, at, out)),
            Block::List {
                items: children, ..
            }
            | Block::Item { children, .. } => {
                return children.iter().for_each(|c| walk(c, at, out));
            }
            Block::Paragraph(p) => leaf(p.span.as_ref().map(|s| s.start), p.text(), at, out),
            Block::Heading { text, span, .. } => {
                leaf(span.as_ref().map(|s| s.start), text.text(), at, out)
            }
            Block::Code(c) => leaf(c.span.as_ref().map(|s| s.start), c.code.clone(), at, out),
            Block::Table(t) => {
                for row in t.rows.iter().filter(|r| !r.is_empty()) {
                    let cells: Vec<String> = row.iter().map(|c| c.text()).collect();
                    *at += cells.join(" ").len() + 1;
                }
            }
            Block::Custom(c) => *at += c.text.len(),
            _ => {}
        }
        if *at > start {
            *at += 1;
        }
    }
    let (mut at, mut out) = (0, Vec::new());
    for block in blocks {
        walk(block, &mut at, &mut out);
    }
    out
}

/// The kind of the visible block before one, as far as the gaps of headings and rules care.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Prev {
    #[default]
    Other,
    Heading(u8),
    Rule,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Opts {
    pub ix: usize,
    pub todo: bool,
    pub ordered: bool,
    pub start: Option<u32>,
    pub depth: usize,
    pub is_last: bool,
    pub is_first: bool,
    pub prev: Prev,
}

/// Whether the block at `ix` opens its flow, and the visible block before it (definitions and breaks show nothing).
pub(super) fn flow(blocks: &[Block], ix: usize) -> (bool, Prev) {
    let prev = blocks[..ix].iter().rev().find(|b| {
        !matches!(
            b,
            Block::Definition { .. } | Block::Break { .. } | Block::Unknown
        )
    });
    match prev {
        None => (true, Prev::Other),
        Some(Block::Heading { level, .. }) => (false, Prev::Heading(*level)),
        Some(Block::Rule { .. }) => (false, Prev::Rule),
        Some(_) => (false, Prev::Other),
    }
}

/// A heading's size relative to the body, its line height, and the gap above it relative to its size.
fn heading_metrics(level: u8) -> (f32, f32, f32) {
    match level {
        1 => (1.8, 1.25, 1.1),
        2 => (4. / 3., 1.35, 1.6),
        3 => (17. / 15., 1.35, 1.4),
        4 => (1., 1.35, 1.4),
        5 => (14. / 15., 1.35, 1.4),
        _ => (13. / 15., 1.35, 1.4),
    }
}

const HEADING_BOTTOM_GAP: f32 = 0.35;

/// What one frame draws with.
pub(super) struct Draw<'a> {
    pub doc: &'a Document,
    pub hooks: &'a Hooks,
    pub style: Style,
    pub body: Pixels,
    pub rem: Pixels,
    /// Each leaf's start in the rendered text, by its key.
    pub leaves: &'a HashMap<usize, usize>,
    pub marks: &'a [(Range<usize>, Hsla)],
    pub fades: &'a HashMap<usize, Vec<(Range<usize>, f32)>>,
    pub highlights: &'a std::cell::RefCell<HighlightCache>,
    pub images: &'a std::cell::RefCell<super::image::ImageCache>,
}

/// `block` with `gap` below it; a block with none is returned as it is.
pub(super) fn gapped(block: AnyElement, gap: Rems) -> AnyElement {
    if gap.0 == 0. {
        block
    } else {
        div().pb(gap).child(block).into_any_element()
    }
}

impl Draw<'_> {
    pub fn document(&self, window: &mut Window, cx: &mut App) -> AnyElement {
        let blocks = self.doc.blocks();
        let children: Vec<AnyElement> = (0..blocks.len())
            .map(|ix| {
                let (is_first, prev) = flow(blocks, ix);
                let opts = Opts {
                    ix,
                    is_last: ix + 1 == blocks.len(),
                    is_first,
                    prev,
                    ..Opts::default()
                };
                self.block(&blocks[ix], opts, window, cx)
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .child(div().children(children))
            .into_any_element()
    }

    pub fn gap(&self, opts: &Opts) -> Rems {
        if opts.is_last {
            rems(0.)
        } else {
            self.style.paragraph_gap
        }
    }

    fn rule_space(&self) -> Pixels {
        self.body * 1.6
    }

    fn heading_size(&self, level: u8) -> Pixels {
        self.body * heading_metrics(level).0
    }

    pub fn block(
        &self,
        block: &Block,
        opts: Opts,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let mb = self.gap(&opts);
        match block {
            Block::Paragraph(p) => gapped(
                self.paragraph(p, p.span.as_ref().map(|s| s.start), window, cx),
                mb,
            ),
            Block::Heading { level, text, span } => {
                let (_, line_height, section_gap) = heading_metrics(*level);
                let size = self.heading_size(*level);
                let top = if opts.is_first || opts.depth > 0 {
                    px(0.)
                } else {
                    match opts.prev {
                        Prev::Heading(_) => size * 0.25,
                        Prev::Rule => (size * section_gap - self.rule_space()).max(px(0.)),
                        Prev::Other => (size * section_gap
                            - self.style.paragraph_gap.to_pixels(self.rem))
                        .max(px(0.)),
                    }
                };
                let bottom = if opts.is_last {
                    px(0.)
                } else {
                    size * HEADING_BOTTOM_GAP
                };
                div()
                    .pt(top)
                    .pb(bottom)
                    .whitespace_normal()
                    .text_size(size)
                    .line_height(relative(line_height))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(*level >= 6, |d| d.text_color(self.style.muted))
                    .child(self.paragraph(text, span.as_ref().map(|s| s.start), window, cx))
                    .into_any_element()
            }
            Block::Quote { children, .. } => {
                let last = children.len().saturating_sub(1);
                let inner: Vec<AnyElement> = children
                    .iter()
                    .enumerate()
                    .map(|(ix, c)| {
                        let (is_first, prev) = flow(children, ix);
                        let opts = Opts {
                            is_first,
                            prev,
                            is_last: ix == last,
                            ..opts
                        };
                        self.block(c, opts, window, cx)
                    })
                    .collect();
                gapped(
                    div()
                        .w_full()
                        .text_color(self.style.muted)
                        .border_l_2()
                        .border_color(self.style.border)
                        .pl(self.body * 0.9)
                        .children(inner)
                        .into_any_element(),
                    mb,
                )
            }
            Block::List {
                ordered,
                start,
                items,
                ..
            } => self.list(*ordered, *start, items, opts, window, cx),
            Block::Code(code) => self.code_block(code, &opts, window, cx),
            Block::Custom(custom) => {
                let node = super::MarkdownNode(custom.clone());
                let inner = match self
                    .hooks
                    .renderers
                    .iter()
                    .find(|(name, _)| *name == custom.name)
                {
                    Some((_, render)) => render(&node, window, cx),
                    None => div().child(custom.text.clone()).into_any_element(),
                };
                div().pb(mb).child(inner).into_any_element()
            }
            Block::Table(table) => self.table_plainly(table, mb, window, cx),
            Block::Rule { .. } => {
                let space = self.rule_space();
                let top = if opts.is_first || opts.depth > 0 {
                    px(0.)
                } else {
                    let above = match opts.prev {
                        Prev::Rule => space,
                        Prev::Heading(level) => self.heading_size(level) * HEADING_BOTTOM_GAP,
                        Prev::Other => self.style.paragraph_gap.to_pixels(self.rem),
                    };
                    (space - above).max(px(0.))
                };
                div()
                    .pt(top)
                    .when(!opts.is_last, |d| d.pb(space))
                    .child(div().bg(self.style.border).h(px(1.)))
                    .into_any_element()
            }
            Block::Item { .. }
            | Block::Break { .. }
            | Block::Definition { .. }
            | Block::Html { .. }
            | Block::Unknown => div().into_any_element(),
        }
    }

    /// shortcut: a table draws as its rows of cell text, with the table actions, until 7d-1c draws it as the engine.
    fn table_plainly(
        &self,
        table: &skyelab_core::markdown::Table,
        mb: Rems,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let rows: Vec<AnyElement> = table
            .rows
            .iter()
            .map(|row| {
                let cells: Vec<AnyElement> = row
                    .iter()
                    .map(|cell| {
                        div()
                            .flex_1()
                            .child(self.paragraph(cell, None, window, cx))
                            .into_any_element()
                    })
                    .collect();
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .children(cells)
                    .into_any_element()
            })
            .collect();
        let actions = self
            .hooks
            .table_actions
            .as_ref()
            .map(|f| f(&table.data(), window, cx));
        div()
            .pb(mb)
            .w_full()
            .children(rows)
            .children(actions)
            .into_any_element()
    }
}
