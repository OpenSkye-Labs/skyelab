//! SkyeLab's markdown model: a reply parsed into blocks and inline runs, with the rendered text find and copy use
//! and where each rendered piece came from in the source. Parsing is the `markdown` crate's (GFM plus math); this
//! module turns its tree into what the timeline draws, and appends streamed text by reparsing only the last block.

mod blocks;
mod fence;
#[cfg(test)]
mod fence_test;
mod html;
mod html_bounds;
mod html_space;
mod inline;
mod plain;
mod rendered;
mod segments;
mod table;

pub use plain::plain_line;
pub use rendered::Rendered;
pub use table::TableData;

use std::any::Any;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

/// Claims a block for a custom renderer (the mermaid card): given a node and its source, the block to draw instead.
pub type BlockParser = dyn Fn(&markdown::mdast::Node, &str) -> Option<Custom> + Send + Sync;

#[derive(Clone, Debug, Default)]
pub struct Document {
    source: String,
    blocks: Vec<Block>,
    definitions: BTreeMap<String, Definition>,
    last_parse: Range<usize>,
}

/// A link reference definition (`[id]: url "title"`).
#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub url: String,
    pub title: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Block {
    Paragraph(Paragraph),
    Heading {
        level: u8,
        text: Paragraph,
        span: Option<Range<usize>>,
    },
    Quote {
        children: Vec<Block>,
        span: Option<Range<usize>>,
    },
    List {
        ordered: bool,
        /// The first number of an ordered list.
        start: Option<u32>,
        items: Vec<Block>,
        span: Option<Range<usize>>,
    },
    Item {
        children: Vec<Block>,
        spread: bool,
        /// A task item's box, when it has one.
        checked: Option<bool>,
        /// The source of the task box (`[ ]` / `[x]`).
        task_marker: Option<Range<usize>>,
        span: Option<Range<usize>>,
    },
    Code(Code),
    Table(Table),
    Rule {
        span: Option<Range<usize>>,
    },
    Break {
        span: Option<Range<usize>>,
    },
    Definition {
        identifier: String,
        url: String,
        title: Option<String>,
        span: Option<Range<usize>>,
    },
    Custom(Custom),
    /// An HTML block as written (`raw`) and converted (`children`). An element inside it that holds blocks is a
    /// nested `Html` with an empty `raw` and no span, as the old kit nests its roots (each adds a line to the text).
    Html {
        raw: String,
        children: Vec<Block>,
        span: Option<Range<usize>>,
    },
    Unknown,
}

/// A run of inline content: marked text, an image, or raw inline HTML.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inline {
    pub text: String,
    /// Byte ranges of `text` and their marks.
    pub marks: Vec<(Range<usize>, Mark)>,
    pub image: Option<Image>,
    /// Inline HTML other than the tag pairs and `<br>` the model understands, kept as written.
    pub html: Option<String>,
    pub(crate) segments: Vec<segments::Segment>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paragraph {
    pub inlines: Vec<Inline>,
    pub span: Option<Range<usize>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mark {
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
    pub underline: bool,
    pub code: bool,
    pub highlight: Option<Highlight>,
    pub link: Option<Link>,
}

/// A `<mark>` highlight, with the `color` and `style` attributes it was written with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Highlight {
    pub color: Option<String>,
    pub style: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    /// Empty for a reference link, which names its definition in `identifier`.
    pub url: String,
    pub title: Option<String>,
    pub identifier: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Image {
    pub url: String,
    pub title: Option<String>,
    pub alt: Option<String>,
    pub link: Option<Link>,
    pub span: Option<Range<usize>>,
    /// An HTML image's size as CSS (`40`, `20px`, `50%`): its `width` / `height` attribute when that is a length,
    /// else its `style`'s.
    pub width: Option<String>,
    pub height: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Code {
    pub lang: Option<String>,
    /// The fence's info string after the language.
    pub meta: Option<String>,
    pub code: String,
    pub span: Option<Range<usize>>,
    pub(crate) segments: Vec<segments::Segment>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Align {
    #[default]
    None,
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub aligns: Vec<Align>,
    /// One paragraph per cell; rows may be ragged while a table streams in.
    pub rows: Vec<Vec<Paragraph>>,
    pub span: Option<Range<usize>>,
}

/// A block a [`BlockParser`] claimed.
#[derive(Clone)]
pub struct Custom {
    pub name: String,
    /// What find and copy see of it.
    pub text: String,
    pub markdown: String,
    pub data: Arc<dyn Any + Send + Sync>,
    /// Set by the model to the claimed block's source.
    pub span: Option<Range<usize>>,
}

impl std::fmt::Debug for Custom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Custom")
            .field("name", &self.name)
            .field("text", &self.text)
            .field("span", &self.span)
            .finish_non_exhaustive()
    }
}

impl Document {
    pub fn parse(source: &str, parser: Option<&BlockParser>) -> Self {
        let mut doc = Self {
            source: source.to_owned(),
            ..Self::default()
        };
        doc.reparse_from(0, parser);
        doc
    }

    /// Appends streamed text: the last top-level block is parsed again together with it, so a block the text
    /// continues (an open fence or list) stays one block, and nothing before it is parsed again.
    pub fn append(&mut self, delta: &str, parser: Option<&BlockParser>) {
        if delta.is_empty() {
            return;
        }
        let start = match self.blocks.last().and_then(Block::span) {
            Some(span) => {
                self.blocks.pop();
                span.start
            }
            None => self.source.len(),
        };
        self.source.push_str(delta);
        self.reparse_from(start, parser);
    }

    fn reparse_from(&mut self, start: usize, parser: Option<&BlockParser>) {
        self.blocks
            .extend(blocks::parse(&self.source[start..], start, parser));
        // Rebuilt from the blocks, so a definition the reparse completed replaces its streamed start.
        self.definitions.clear();
        let found: Vec<(String, Definition)> = self
            .walk()
            .filter_map(|b| match b {
                Block::Definition {
                    identifier,
                    url,
                    title,
                    ..
                } => Some((
                    identifier.clone(),
                    Definition {
                        url: url.clone(),
                        title: title.clone(),
                    },
                )),
                _ => None,
            })
            .collect();
        for (id, def) in found {
            self.definitions.entry(id).or_insert(def);
        }
        self.last_parse = start..self.source.len();
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Every block, depth first, each before its children.
    pub fn walk(&self) -> impl Iterator<Item = &Block> {
        let mut stack: Vec<&Block> = self.blocks.iter().rev().collect();
        std::iter::from_fn(move || {
            let block = stack.pop()?;
            if let Block::Quote { children, .. }
            | Block::List {
                items: children, ..
            }
            | Block::Item { children, .. }
            | Block::Html { children, .. } = block
            {
                stack.extend(children.iter().rev());
            }
            Some(block)
        })
    }

    /// The definition a reference link or image names.
    pub fn definition(&self, identifier: &str) -> Option<&Definition> {
        self.definitions.get(identifier)
    }

    /// The source range the last parse or append handed to the parser.
    pub fn last_parse(&self) -> Range<usize> {
        self.last_parse.clone()
    }

    pub fn rendered(&self) -> Rendered {
        Rendered::new(&self.source, &self.blocks)
    }
}

impl Block {
    pub fn span(&self) -> Option<Range<usize>> {
        match self {
            Block::Paragraph(p) => p.span.clone(),
            Block::Code(c) => c.span.clone(),
            Block::Table(t) => t.span.clone(),
            Block::Custom(c) => c.span.clone(),
            Block::Heading { span, .. }
            | Block::Quote { span, .. }
            | Block::List { span, .. }
            | Block::Item { span, .. }
            | Block::Rule { span }
            | Block::Break { span }
            | Block::Definition { span, .. }
            | Block::Html { span, .. } => span.clone(),
            Block::Unknown => None,
        }
    }
}

impl Paragraph {
    /// The rendered text of the paragraph's runs.
    pub fn text(&self) -> String {
        self.inlines.iter().map(|i| i.text.as_str()).collect()
    }
}

impl Mark {
    /// Adds `other`'s marks; its highlight and link replace this one's.
    pub(crate) fn merge(&mut self, other: &Mark) {
        self.bold |= other.bold;
        self.italic |= other.italic;
        self.strikethrough |= other.strikethrough;
        self.underline |= other.underline;
        self.code |= other.code;
        if other.highlight.is_some() {
            self.highlight.clone_from(&other.highlight);
        }
        if other.link.is_some() {
            self.link.clone_from(&other.link);
        }
    }
}
