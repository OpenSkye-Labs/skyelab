//! HTML in a reply turned into blocks and inline runs the way gpui-base turns it (its `html.rs`), so a reply with
//! HTML shows the same text. Agent HTML is untrusted: only the attributes named here are read (`href`, `title`,
//! `src`, `alt`, `width`, `height`, `style`, `color`, `class`), scripts and styles drop, and parsing is bounded
//! (see `html_bounds`).

use super::html_bounds::{plain_text, within_bounds};
use super::html_space;
use super::{Block, Code, Highlight, Image, Inline, Link, Mark, Paragraph, Table};
use html5ever::tendril::TendrilSink;
use html5ever::{ParseOpts, parse_document};
use markup5ever_rcdom::{Handle, Node, NodeData, RcDom};

/// The conversion recurses once per element level: deeper HTML shows as its text.
const MAX_DEPTH: usize = 32;

/// The blocks an HTML block converts to, as gpui-base's root holds them.
pub(super) fn blocks(html: &str) -> Vec<Block> {
    let Some(dom) = within_bounds(html).then(|| tree(html)).flatten() else {
        let text = plain_text(html);
        return if text.is_empty() {
            Vec::new()
        } else {
            vec![Block::Paragraph(Paragraph {
                inlines: vec![Inline {
                    text,
                    ..Default::default()
                }],
                span: None,
            })]
        };
    };
    let mut para = HtmlParagraph::default();
    vec![compact(
        node(&dom.document, &mut para).unwrap_or(Block::Unknown),
    )]
}

/// The inline runs an inline HTML tag converts to (an `<img>`'s image; a lone tag gives nothing).
pub(super) fn inlines(html: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    inline_runs(blocks(html), &mut out);
    out
}

/// gpui-base keeps the paragraphs of an inline tag's parse and stops at its first other block.
fn inline_runs(blocks: Vec<Block>, out: &mut Vec<Inline>) -> bool {
    for block in blocks {
        match block {
            Block::Html { children, .. } => {
                if !inline_runs(children, out) {
                    return false;
                }
            }
            Block::Paragraph(p) => out.extend(p.inlines),
            Block::Break { .. } => out.push(Inline {
                text: "\n".into(),
                ..Default::default()
            }),
            _ => return false,
        }
    }
    true
}

/// `html` parsed, written back cleaned up and parsed again, as gpui-base does; `None` past [`MAX_DEPTH`].
fn tree(html: &str) -> Option<RcDom> {
    let parse = |s: &str| parse_document(RcDom::default(), ParseOpts::default()).one(s);
    let first = parse(html);
    if depth(&first.document) > MAX_DEPTH {
        return None;
    }
    // Omitted end tags can nest the second parse deeper than the first.
    let second = parse(&html_space::write(&first.document));
    (depth(&second.document) <= MAX_DEPTH).then_some(second)
}

/// The deepest element level under `root`, without recursing.
fn depth(root: &Handle) -> usize {
    let mut deepest = 0;
    let mut stack = vec![(root.clone(), 0)];
    while let Some((node, d)) = stack.pop() {
        deepest = deepest.max(d);
        if d > MAX_DEPTH {
            break;
        }
        stack.extend(node.children.borrow().iter().map(|c| (c.clone(), d + 1)));
    }
    deepest
}

/// A paragraph being built. A trailing `<br>` goes when it is taken.
#[derive(Default)]
struct HtmlParagraph {
    content: Paragraph,
    ends_with_break: bool,
}

impl HtmlParagraph {
    fn push(&mut self, inline: Inline) {
        self.content.inlines.push(inline);
        self.ends_with_break = false;
    }

    fn push_str(&mut self, text: &str) {
        if !text.is_empty() {
            self.push(Inline {
                text: text.to_owned(),
                marks: vec![(0..text.len(), Mark::default())],
                ..Default::default()
            });
        }
    }

    fn push_break(&mut self) {
        self.content.inlines.push(Inline {
            text: "\n".into(),
            ..Default::default()
        });
        self.ends_with_break = true;
    }

    fn take(&mut self) -> Paragraph {
        if std::mem::take(&mut self.ends_with_break) {
            trim_trailing_break(&mut self.content);
        }
        std::mem::take(&mut self.content)
    }
}

fn is_empty(p: &Paragraph) -> bool {
    p.inlines
        .iter()
        .all(|i| i.text.is_empty() && i.image.is_none())
}

fn trim_trailing_break(p: &mut Paragraph) {
    if let [only] = p.inlines.as_slice()
        && only.text == "\n"
    {
        return;
    }
    let Some(last) = p.inlines.last_mut() else {
        return;
    };
    let Some(text) = last.text.strip_suffix('\n').map(str::to_owned) else {
        return;
    };
    if text.is_empty() {
        p.inlines.pop();
        return;
    }
    let len = text.len();
    last.text = text;
    last.marks.retain_mut(|(range, _)| {
        range.end = range.end.min(len);
        range.start < range.end
    });
}

/// A root holding `children`: gpui-base's container for the blocks of an element.
fn root(children: Vec<Block>) -> Block {
    Block::Html {
        raw: String::new(),
        children,
        span: None,
    }
}

fn compact(block: Block) -> Block {
    match block {
        Block::Html {
            mut children, raw, ..
        } if raw.is_empty() && children.len() == 1 => compact(children.remove(0)),
        block => block,
    }
}

fn attr(node: &Node, name: &str) -> Option<String> {
    let NodeData::Element { attrs, .. } = &node.data else {
        return None;
    };
    attrs
        .borrow()
        .iter()
        .find(|a| &*a.name.local == name)
        .map(|a| a.value.to_string())
}

fn local(node: &Node) -> Option<&str> {
    match &node.data {
        NodeData::Element { name, .. } => Some(&name.local),
        _ => None,
    }
}

/// Pushes the paragraph built so far, when it holds anything, as a block of `children`.
fn consume(children: &mut Vec<Block>, para: &mut HtmlParagraph) {
    if !is_empty(&para.content) {
        children.push(Block::Paragraph(para.take()));
    }
}

fn consume_children(node: &Node, para: &mut HtmlParagraph) -> Vec<Block> {
    let mut children = Vec::new();
    consume(&mut children, para);
    for child in node.children.borrow().iter() {
        if let Some(block) = self::node(child, para) {
            children.push(block);
        }
        consume(&mut children, para);
    }
    children
}

/// `block`, after the paragraph built so far when that holds anything.
fn after_paragraph(para: &mut HtmlParagraph, block: Block) -> Block {
    let mut children = Vec::new();
    consume(&mut children, para);
    if children.is_empty() {
        block
    } else {
        children.push(block);
        root(children)
    }
}

const BLOCK_ELEMENTS: [&str; 34] = [
    "html",
    "body",
    "head",
    "address",
    "article",
    "aside",
    "blockquote",
    "details",
    "summary",
    "dialog",
    "div",
    "dl",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "main",
    "nav",
    "ol",
    "p",
    "section",
    "table",
    "ul",
    "style",
    "script",
];

fn node(node: &Node, para: &mut HtmlParagraph) -> Option<Block> {
    match &node.data {
        NodeData::Text { contents } => {
            para.push_str(&contents.borrow());
            None
        }
        NodeData::Document => Some(root(consume_children(node, para))),
        NodeData::Element { name, .. } => match &*name.local {
            "br" => {
                para.push_break();
                None
            }
            tag @ ("h1" | "h2" | "h3" | "h4" | "h5" | "h6") => {
                let level = tag[1..].parse().unwrap_or(6);
                let mut text = HtmlParagraph::default();
                for child in node.children.borrow().iter() {
                    inline(&mut text, child);
                }
                let text = text.take();
                Some(after_paragraph(
                    para,
                    Block::Heading {
                        level,
                        text,
                        span: None,
                    },
                ))
            }
            "img" => {
                let mut before = Vec::new();
                consume(&mut before, para);
                let image = image(node)?;
                let mut img = HtmlParagraph::default();
                img.push(image);
                let block = Block::Paragraph(img.take());
                if before.is_empty() {
                    Some(block)
                } else {
                    before.push(block);
                    Some(root(before))
                }
            }
            tag @ ("ul" | "ol") => Some(Block::List {
                ordered: tag == "ol",
                start: None,
                items: consume_children(node, para),
                span: None,
            }),
            "li" => Some(item(node, para)),
            "table" => {
                let mut before = Vec::new();
                consume(&mut before, para);
                let mut table = Table::default();
                for child in node.children.borrow().iter() {
                    if matches!(local(child), Some("tbody" | "thead")) {
                        for row in child.children.borrow().iter() {
                            table_row(&mut table, row);
                        }
                    } else {
                        table_row(&mut table, child);
                    }
                }
                consume(&mut before, para);
                if before.is_empty() {
                    Some(Block::Table(table))
                } else {
                    before.push(Block::Table(table));
                    Some(root(before))
                }
            }
            "blockquote" => Some(Block::Quote {
                children: consume_children(node, para),
                span: None,
            }),
            "pre" => {
                let mut code = HtmlParagraph::default();
                for child in node.children.borrow().iter() {
                    inline(&mut code, child);
                }
                let code = std::mem::take(&mut code.content).text();
                // A browser draws no line after the last line feed; a fence's code has no final one either.
                let code = code.strip_suffix('\n').unwrap_or(&code).to_owned();
                if code.is_empty() {
                    return None;
                }
                let block = Block::Code(Code {
                    lang: pre_lang(node),
                    code,
                    ..Code::default()
                });
                Some(after_paragraph(para, block))
            }
            "style" | "script" => None,
            tag if BLOCK_ELEMENTS.contains(&tag.trim()) => {
                let mut children = Vec::new();
                consume(&mut children, para);
                for child in node.children.borrow().iter() {
                    if let Some(block) = self::node(child, para) {
                        children.push(block);
                    }
                }
                consume(&mut children, para);
                (!children.is_empty()).then(|| root(children))
            }
            _ => {
                inline(para, node);
                None
            }
        },
        _ => None,
    }
}

fn item(node: &Node, para: &mut HtmlParagraph) -> Block {
    let mut children = Vec::new();
    consume(&mut children, para);
    let mut ends_with_break = false;
    for child in node.children.borrow().iter() {
        let mut child_para = HtmlParagraph::default();
        if let Some(block) = self::node(child, &mut child_para) {
            children.push(block);
            ends_with_break = false;
        }
        if child_para
            .content
            .inlines
            .iter()
            .any(|i| !i.text.is_empty())
        {
            ends_with_break = child_para.ends_with_break;
            if let Some(Block::Paragraph(last)) = children.last_mut() {
                last.inlines.extend(child_para.content.inlines);
                continue;
            }
            children.push(Block::Paragraph(child_para.content));
        }
    }
    if ends_with_break && let Some(Block::Paragraph(last)) = children.last_mut() {
        trim_trailing_break(last);
    }
    consume(&mut children, para);
    Block::Item {
        children,
        spread: false,
        checked: None,
        task_marker: None,
        span: None,
    }
}

fn table_row(table: &mut Table, node: &Node) {
    let mut row = Vec::new();
    for cell in node.children.borrow().iter() {
        if !matches!(local(cell), Some("td" | "th")) || cell.children.borrow().is_empty() {
            continue;
        }
        let mut para = HtmlParagraph::default();
        for child in cell.children.borrow().iter() {
            inline(&mut para, child);
        }
        row.push(para.take());
    }
    if !row.is_empty() {
        table.rows.push(row);
    }
}

/// The language a `language-x` or `lang-x` class names, on the `<code>` inside a `<pre>` or else on the `<pre>`.
fn pre_lang(pre: &Node) -> Option<String> {
    let class_lang = |node: &Node| {
        attr(node, "class")?.split_whitespace().find_map(|class| {
            class
                .strip_prefix("language-")
                .or_else(|| class.strip_prefix("lang-"))
                .filter(|lang| !lang.is_empty())
                .map(str::to_owned)
        })
    };
    let code = pre
        .children
        .borrow()
        .iter()
        .find_map(|c| (local(c) == Some("code")).then(|| class_lang(c)).flatten());
    code.or_else(|| class_lang(pre))
}

fn image(node: &Node) -> Option<Inline> {
    let style = attr(node, "style")
        .map(|css| styles(&css))
        .unwrap_or_default();
    let size = |name: &str| {
        attr(node, name).filter(|v| is_length(v)).or_else(|| {
            style
                .iter()
                .rev()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
                .filter(|v| is_length(v))
        })
    };
    Some(Inline {
        image: Some(Image {
            url: attr(node, "src")?,
            title: attr(node, "title"),
            alt: attr(node, "alt"),
            width: size("width"),
            height: size("height"),
            ..Image::default()
        }),
        ..Default::default()
    })
}

/// A `style` attribute's declarations, names lowercased, in order (the last of a name wins).
fn styles(css: &str) -> Vec<(String, String)> {
    css.split(';')
        .filter_map(|decl| {
            let (key, value) = decl.split_once(':')?;
            Some((key.trim().to_lowercase(), value.trim().to_owned()))
        })
        .collect()
}

/// A length gpui-base can draw: a number, with `%` or `px` after it or nothing.
fn is_length(value: &str) -> bool {
    match value.strip_suffix('%') {
        Some(_) => value.trim_end_matches('%').parse::<f32>().is_ok(),
        None => value.trim_end_matches("px").parse::<f32>().is_ok(),
    }
}

/// Inline content of `node` into `para`.
fn inline(para: &mut HtmlParagraph, node: &Node) {
    let mark = |set: fn(&mut Mark)| {
        let mut mark = Mark::default();
        set(&mut mark);
        Some(mark)
    };
    let NodeData::Element { name, .. } = &node.data else {
        if let NodeData::Text { contents } = &node.data {
            return para.push_str(&contents.borrow());
        }
        return marked(node, para, None);
    };
    match &*name.local {
        "em" | "i" => marked(node, para, mark(|m| m.italic = true)),
        "strong" | "b" => marked(node, para, mark(|m| m.bold = true)),
        "del" | "s" => marked(node, para, mark(|m| m.strikethrough = true)),
        "u" => marked(node, para, mark(|m| m.underline = true)),
        "code" => marked(node, para, mark(|m| m.code = true)),
        "mark" => {
            let highlight = Highlight {
                color: attr(node, "color"),
                style: attr(node, "style"),
            };
            marked(
                node,
                para,
                Some(Mark {
                    highlight: Some(highlight),
                    ..Mark::default()
                }),
            );
        }
        "a" => {
            let link = Link {
                url: attr(node, "href").unwrap_or_default(),
                title: attr(node, "title"),
                identifier: None,
            };
            marked(
                node,
                para,
                Some(Mark {
                    link: Some(link),
                    ..Mark::default()
                }),
            );
        }
        // gpui-base drops these only as blocks; inside inline HTML it showed their source as text. Ours never does.
        "script" | "style" => {}
        "br" => para.push_break(),
        "img" => {
            if let Some(image) = image(node) {
                para.push(image);
            }
        }
        _ => marked(node, para, None),
    }
}

/// `node`'s children as one run with `mark` over it (merged into the run's last mark when that covers it all); an
/// image splits the run and takes the mark's link.
fn marked(node: &Node, para: &mut HtmlParagraph, mark: Option<Mark>) {
    let mut run = Inline::default();
    let mut ends_with_break = None;
    for child in node.children.borrow().iter() {
        let mut child_para = HtmlParagraph::default();
        inline(&mut child_para, child);
        if !is_empty(&child_para.content) {
            ends_with_break = Some(child_para.ends_with_break);
        }
        for inline in child_para.content.inlines {
            let at = run.text.len();
            run.text.push_str(&inline.text);
            run.marks.extend(
                inline
                    .marks
                    .into_iter()
                    .map(|(r, m)| (r.start + at..r.end + at, m)),
            );
            if let Some(mut image) = inline.image {
                if let Some(link) = mark.as_ref().and_then(|m| m.link.clone()) {
                    image.link = Some(link);
                }
                push_merged(para, std::mem::take(&mut run), mark.as_ref());
                para.push(Inline {
                    image: Some(image),
                    ..Default::default()
                });
            }
        }
    }
    push_merged(para, run, mark.as_ref());
    if let Some(ends) = ends_with_break {
        para.ends_with_break = ends;
    }
}

fn push_merged(para: &mut HtmlParagraph, mut run: Inline, mark: Option<&Mark>) {
    if run.text.is_empty() {
        return;
    }
    if let Some(mark) = mark {
        let len = run.text.len();
        match run.marks.last_mut() {
            Some((range, last)) if range.start == 0 && range.end == len => last.merge(mark),
            _ => run.marks.push((0..len, mark.clone())),
        }
    }
    para.push(run);
}
