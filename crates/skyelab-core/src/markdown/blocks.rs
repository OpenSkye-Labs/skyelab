//! The `markdown` crate's tree turned into [`Block`]s.

use super::inline;
use super::segments::code_segments;
use super::{Align, Block, BlockParser, Code, Definition, Mark, Paragraph, Table};
use markdown::ParseOptions;
use markdown::mdast::{self, Node};
use markdown::unist::Position;
use std::collections::BTreeMap;
use std::ops::Range;

pub(super) struct Parsed {
    pub blocks: Vec<Block>,
    pub definitions: BTreeMap<String, Definition>,
}

/// What converting one parse needs: the parsed text, where it sits in the document, its definitions and the
/// block parser.
pub(super) struct Cx<'a> {
    pub src: &'a str,
    pub offset: usize,
    pub definitions: BTreeMap<String, Definition>,
    pub parser: Option<&'a BlockParser>,
}

impl Cx<'_> {
    /// A node's span in document offsets.
    pub fn span(&self, position: Option<&Position>) -> Option<Range<usize>> {
        position.map(|p| self.offset + p.start.offset..self.offset + p.end.offset)
    }

    /// A node's own source.
    pub fn node_source(&self, node: &Node) -> Option<&str> {
        let p = node.position()?;
        self.src.get(p.start.offset..p.end.offset)
    }
}

pub(super) fn options() -> ParseOptions {
    let mut options = ParseOptions::gfm();
    options.constructs.math_text = true;
    options.constructs.math_flow = true;
    options
}

/// The crate's tree of `src`; `None` when it panicked (markdown-rs#275) or failed, since agent text is untrusted.
pub(super) fn to_mdast(src: &str, options: &ParseOptions) -> Option<Node> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        markdown::to_mdast(src, options)
    }))
    .ok()
    .and_then(Result::ok)
}

/// Parses `src`, which starts at `offset` in the document.
pub(super) fn parse(src: &str, offset: usize, parser: Option<&BlockParser>) -> Parsed {
    let options = options();
    let mut root = to_mdast(src, &options).unwrap_or_else(|| plain_text_root(src));
    let mut prose = options;
    prose.constructs.math_text = false;
    prose.constructs.math_flow = false;
    inline::flatten_unclaimed_math(&mut root, src, &prose);
    let mut definitions = BTreeMap::new();
    collect_definitions(&root, &mut definitions);
    let mut cx = Cx {
        src,
        offset,
        definitions,
        parser,
    };
    let Node::Root(root) = root else {
        return Parsed {
            blocks: Vec::new(),
            definitions: cx.definitions,
        };
    };
    let blocks = root
        .children
        .into_iter()
        .map(|n| block(n, &mut cx))
        .collect();
    Parsed {
        blocks,
        definitions: cx.definitions,
    }
}

/// `src` as one paragraph that keeps its line breaks, for text the parser can't handle.
fn plain_text_root(src: &str) -> Node {
    let mut children = Vec::new();
    let mut offset = 0;
    for (index, line) in src.split('\n').enumerate() {
        let row = index + 1;
        if index > 0 {
            children.push(Node::Break(mdast::Break {
                position: Some(Position::new(row - 1, 0, offset - 1, row, 1, offset)),
            }));
        }
        let end = offset + line.len();
        if !line.is_empty() {
            children.push(Node::Text(mdast::Text {
                value: line.to_owned(),
                position: Some(Position::new(
                    row,
                    1,
                    offset,
                    row,
                    line.chars().count() + 1,
                    end,
                )),
            }));
        }
        offset = end + 1;
    }
    let position = Position::new(1, 1, 0, 1, 1, src.len());
    Node::Root(mdast::Root {
        children: vec![Node::Paragraph(mdast::Paragraph {
            children,
            position: Some(position.clone()),
        })],
        position: Some(position),
    })
}

/// Definitions anywhere in the tree; the first of an identifier wins.
fn collect_definitions(node: &Node, out: &mut BTreeMap<String, Definition>) {
    if let Node::Definition(d) = node {
        out.entry(d.identifier.clone())
            .or_insert_with(|| Definition {
                url: d.url.clone(),
                title: d.title.clone(),
            });
    }
    for child in node.children().into_iter().flatten() {
        collect_definitions(child, out);
    }
}

fn blocks(children: Vec<Node>, cx: &mut Cx) -> Vec<Block> {
    children.into_iter().map(|n| block(n, cx)).collect()
}

fn block(node: Node, cx: &mut Cx) -> Block {
    let span = cx.span(node.position());
    if let Some(parser) = cx.parser
        && let Some(mut custom) = parser(&node, cx.node_source(&node).unwrap_or_default())
    {
        custom.span = span;
        return Block::Custom(custom);
    }
    match node {
        Node::Paragraph(p) => {
            let mut para = inline::paragraph(&p.children, cx);
            para.span = span;
            Block::Paragraph(para)
        }
        Node::Blockquote(q) => Block::Quote {
            children: blocks(q.children, cx),
            span,
        },
        Node::List(l) => Block::List {
            ordered: l.ordered,
            start: l.start,
            items: blocks(l.children, cx),
            span,
        },
        Node::ListItem(item) => {
            let task_marker = task_marker(&item, cx);
            Block::Item {
                spread: item.spread,
                checked: item.checked,
                task_marker,
                children: blocks(item.children, cx),
                span,
            }
        }
        Node::Break(_) => Block::Break { span },
        Node::Code(c) => code(c.value, c.lang, c.meta, span, cx),
        Node::Math(m) => code(m.value, None, None, span, cx),
        Node::Heading(h) => Block::Heading {
            level: h.depth,
            text: inline::paragraph(&h.children, cx),
            span,
        },
        Node::Html(h) => Block::Html { raw: h.value, span },
        Node::ThematicBreak(_) => Block::Rule { span },
        Node::Table(t) => {
            let aligns: Vec<Align> = t.align.iter().map(|a| align(*a)).collect();
            let rows = t
                .children
                .iter()
                .filter_map(|row| match row {
                    Node::TableRow(row) => Some(row),
                    _ => None,
                })
                .map(|row| {
                    let mut cells: Vec<Paragraph> = row
                        .children
                        .iter()
                        .filter_map(|cell| match cell {
                            Node::TableCell(cell) => Some(inline::paragraph(&cell.children, cx)),
                            _ => None,
                        })
                        .collect();
                    // GFM fixes the column count with the delimiter row.
                    cells.truncate(aligns.len());
                    cells
                })
                .collect();
            Block::Table(Table { aligns, rows, span })
        }
        Node::FootnoteDefinition(def) => {
            let prefix = format!("[{}]: ", def.identifier);
            let mut para = inline::paragraph_after(
                super::Inline {
                    marks: vec![(
                        0..prefix.len(),
                        Mark {
                            italic: true,
                            ..Mark::default()
                        },
                    )],
                    text: prefix,
                    ..Default::default()
                },
                &def.children,
                cx,
            );
            para.span = span;
            Block::Paragraph(para)
        }
        Node::Definition(d) => Block::Definition {
            identifier: d.identifier,
            url: d.url,
            title: d.title,
            span,
        },
        _ => Block::Unknown,
    }
}

fn code(
    value: String,
    lang: Option<String>,
    meta: Option<String>,
    span: Option<Range<usize>>,
    cx: &Cx,
) -> Block {
    let segments = code_segments(cx.src, &value, span.clone(), cx.offset);
    Block::Code(Code {
        lang,
        meta,
        code: value,
        span,
        segments,
    })
}

fn align(a: mdast::AlignKind) -> Align {
    match a {
        mdast::AlignKind::None => Align::None,
        mdast::AlignKind::Left => Align::Left,
        mdast::AlignKind::Center => Align::Center,
        mdast::AlignKind::Right => Align::Right,
    }
}

/// The `[ ]` / `[x]` of a task item, which the tree doesn't keep: the first `[` after the item's leading
/// definitions.
fn task_marker(item: &mdast::ListItem, cx: &Cx) -> Option<Range<usize>> {
    item.checked?;
    let mut from = item.position.as_ref()?.start.offset;
    for def in item
        .children
        .iter()
        .take_while(|c| !matches!(c, Node::Paragraph(_)))
    {
        from = def.position()?.end.offset;
    }
    let bytes = cx.src.as_bytes();
    let open = from + bytes.get(from..)?.iter().position(|&b| b == b'[')?;
    let close = open + bytes[open..].iter().position(|&b| b == b']')?;
    Some(cx.offset + open..cx.offset + close + 1)
}
