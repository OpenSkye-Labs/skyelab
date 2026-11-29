use super::segments::Segment;
use super::{Block, Paragraph};
use std::ops::Range;

/// The text a document renders (what find searches and plain copy writes) and where each piece came from: each
/// block's text then a newline (blocks without text add nothing); table cells joined by a space, each row
/// ended by a newline; heading and list markers left out.
#[derive(Clone, Debug, Default)]
pub struct Rendered {
    text: String,
    source: String,
    map: Vec<Segment>,
}

impl Rendered {
    pub(super) fn new(source: &str, blocks: &[Block]) -> Self {
        let mut out = Self {
            source: source.to_owned(),
            ..Self::default()
        };
        for block in blocks {
            out.push_block(block);
        }
        out
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The smallest range of the text holding every character drawn from `source` (a byte range of the document's
    /// source). `None` when the range is empty, out of bounds, off a char boundary, or renders nothing.
    pub fn range_for_source(&self, source: Range<usize>) -> Option<Range<usize>> {
        if source.start >= source.end
            || source.end > self.source.len()
            || !self.source.is_char_boundary(source.start)
            || !self.source.is_char_boundary(source.end)
        {
            return None;
        }
        self.map
            .iter()
            .filter(|s| s.source.start < source.end && s.source.end > source.start)
            .map(|s| {
                if !s.linear {
                    return s.rendered.clone();
                }
                let start = s.source.start.max(source.start) - s.source.start;
                let end = s.source.end.min(source.end) - s.source.start;
                self.text.floor_char_boundary(s.rendered.start + start)
                    ..self.text.ceil_char_boundary(s.rendered.start + end)
            })
            .reduce(|a, b| a.start.min(b.start)..a.end.max(b.end))
    }

    fn push_block(&mut self, block: &Block) {
        let start = self.text.len();
        match block {
            Block::Quote { children, .. } => {
                for child in children {
                    self.push_block(child);
                }
            }
            Block::List {
                items: children, ..
            }
            | Block::Item { children, .. } => {
                for child in children {
                    self.push_block(child);
                }
                return;
            }
            Block::Paragraph(p) => self.push_paragraph(p),
            Block::Heading { text, .. } => self.push_paragraph(text),
            Block::Table(table) => {
                for row in table.rows.iter().filter(|r| !r.is_empty()) {
                    for (i, cell) in row.iter().enumerate() {
                        if i > 0 {
                            self.text.push(' ');
                        }
                        self.push_paragraph(cell);
                    }
                    self.text.push('\n');
                }
            }
            Block::Code(code) => {
                self.push_segments(&code.code, &code.segments);
                self.text.push_str(&code.code);
            }
            Block::Custom(custom) => {
                if let Some(span) = &custom.span {
                    let whole = [Segment {
                        rendered: 0..custom.text.len(),
                        source: span.clone(),
                        linear: false,
                    }];
                    self.push_segments(&custom.text, &whole);
                }
                self.text.push_str(&custom.text);
            }
            // shortcut: HTML blocks render no text until their conversion lands (stage 7e).
            Block::Html { .. }
            | Block::Definition { .. }
            | Block::Break { .. }
            | Block::Rule { .. }
            | Block::Unknown => {}
        }
        if self.text.len() > start {
            self.text.push('\n');
        }
    }

    fn push_paragraph(&mut self, p: &Paragraph) {
        for inline in &p.inlines {
            self.push_segments(&inline.text, &inline.segments);
            self.text.push_str(&inline.text);
        }
    }

    /// Records `segments` of `text`, about to be pushed; one that maps nothing or doesn't address `text` is left out.
    fn push_segments(&mut self, text: &str, segments: &[Segment]) {
        let at = self.text.len();
        self.map.extend(
            segments
                .iter()
                .filter(|s| {
                    !s.rendered.is_empty()
                        && !s.source.is_empty()
                        && s.rendered.end <= text.len()
                        && text.is_char_boundary(s.rendered.start)
                        && text.is_char_boundary(s.rendered.end)
                })
                .map(|s| Segment {
                    rendered: at + s.rendered.start..at + s.rendered.end,
                    ..s.clone()
                }),
        );
    }
}
