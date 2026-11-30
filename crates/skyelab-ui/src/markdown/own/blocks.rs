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

/// A leaf's key, as the engine keys it: its block's source start and 0, or a table's start and its cell's ordinal + 1.
pub(super) type Key = (usize, usize);

/// A leaf of the rendered text: a paragraph's, heading's, code block's or table cell's text, by [`Key`], and where
/// it starts in the rendered text.
pub(super) struct Leaf {
    pub key: Key,
    pub start: usize,
    pub text: String,
}

/// The leaves of `blocks`, at the offsets the rendered text gives them (`Rendered`: each block's text then a newline,
/// quotes adding theirs after their children, lists not).
pub(super) fn leaves(blocks: &[Block]) -> Vec<Leaf> {
    fn walk(block: &Block, at: &mut usize, out: &mut Vec<Leaf>) {
        let start = *at;
        let leaf = |key: Option<Key>, text: String, at: &mut usize, out: &mut Vec<Leaf>| {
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
            Block::Quote { children, .. } | Block::Html { children, .. } => {
                children.iter().for_each(|c| walk(c, at, out))
            }
            Block::List {
                items: children, ..
            }
            | Block::Item { children, .. } => {
                return children.iter().for_each(|c| walk(c, at, out));
            }
            Block::Paragraph(p) => leaf(block_key(&p.span), p.text(), at, out),
            Block::Heading { text, span, .. } => leaf(block_key(span), text.text(), at, out),
            Block::Code(c) => leaf(block_key(&c.span), c.code.clone(), at, out),
            Block::Table(t) => {
                let mut ordinal = 0;
                for row in t.rows.iter().filter(|r| !r.is_empty()) {
                    for (i, cell) in row.iter().enumerate() {
                        *at += usize::from(i > 0);
                        ordinal += 1;
                        let key = t.span.as_ref().map(|s| (s.start, ordinal));
                        leaf(key, cell.text(), at, out);
                    }
                    *at += 1;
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

/// The key of a block's own leaf.
pub(super) fn block_key(span: &Option<Range<usize>>) -> Option<Key> {
    span.as_ref().map(|s| (s.start, 0))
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
    pub leaves: &'a HashMap<Key, usize>,
    pub marks: &'a [(Range<usize>, Hsla)],
    pub fades: &'a HashMap<Key, Vec<(Range<usize>, f32)>>,
    pub highlights: &'a std::cell::RefCell<HighlightCache>,
    pub images: &'a std::cell::RefCell<super::image::ImageCache>,
    /// How many leaves without a span (HTML children) this frame has drawn: their element ids.
    pub spanless: std::cell::Cell<usize>,
    /// The frame a selectable view's text joins.
    pub frame: Option<&'a super::select::FrameRef>,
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
                let (above, below) = self.hooks.joined;
                let opts = Opts {
                    ix,
                    is_last: ix + 1 == blocks.len() && !below,
                    is_first: is_first && !above,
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
            Block::Paragraph(p) => gapped(self.paragraph(p, block_key(&p.span), window, cx), mb),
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
                    .child(self.paragraph(text, block_key(span), window, cx))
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
                let inner = match self.frame {
                    Some(frame) => super::select::Mark {
                        frame: frame.clone(),
                        what: super::select::Marked::Custom(std::ptr::from_ref(custom).addr()),
                        child: inner,
                    }
                    .into_any_element(),
                    None => inner,
                };
                div().pb(mb).child(inner).into_any_element()
            }
            Block::Table(table) => self.table(table, &opts, window, cx),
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
            // As the engine's nested root: each child stands where the container stands until it shows a block of
            // its own.
            Block::Html { children, .. } => div()
                .children(children.iter().enumerate().map(|(ix, child)| {
                    let (is_first, prev) = match flow(children, ix) {
                        (true, _) => (opts.is_first, opts.prev),
                        (false, prev) => (false, prev),
                    };
                    let opts = Opts {
                        ix,
                        is_first,
                        prev,
                        is_last: opts.is_last && ix + 1 == children.len(),
                        ..opts
                    };
                    self.block(child, opts, window, cx)
                }))
                .into_any_element(),
            Block::Item { .. }
            | Block::Break { .. }
            | Block::Definition { .. }
            | Block::Unknown => div().into_any_element(),
        }
    }
}
