//! SkyeLab's own markdown drawing (own UI kit, stage 7d): our model (`skyelab_core::markdown`) drawn with our
//! elements, under the names the old kit's engine used (re-exported by [`super`]), and its text on the window's
//! selection (`select.rs`, `copy.rs`).
//! Drawn here: paragraphs and inline marks, inline code and images (the engine's inline flow), headings, lists and
//! task boxes, quotes, rules, code blocks, tables, HTML blocks, custom blocks, find marks and the stream fade.

mod blocks;
mod code_block;
mod copy;
pub mod fade;
mod flow;
mod flow_layout;
#[cfg(test)]
mod flow_links_test;
mod image;
#[cfg(test)]
mod image_bombs_test;
mod link_nodes;
#[cfg(test)]
mod link_right_click_test;
mod list;
mod paragraph;
mod select;
mod state;
mod style;
mod table;
mod text;
#[cfg(test)]
mod text_a11y_name_test;
mod view;
mod wrap;

pub use fade::Motion as TextViewMotion;
pub use skyelab_core::markdown::TableData;
pub use state::{RangeHighlight, RenderedText, TextViewState};
pub use style::mark_colors;
pub use view::TextView;

use gpui::SharedString;
use skyelab_core::markdown::{Code, Custom};

/// The motion for a reply: while `live`, each block fades in as it starts (T3's stream fade); a finished reply shows
/// at once.
pub fn stream_fade(live: bool) -> TextViewMotion {
    if !live {
        return TextViewMotion::default();
    }
    TextViewMotion { fade: super::FADE }
}

/// A fenced or indented code block, as the code block actions hook sees it.
pub struct CodeBlock<'a>(&'a Code);

impl CodeBlock<'_> {
    pub fn code(&self) -> SharedString {
        self.0.code.clone().into()
    }
}

/// A block a block parser claimed (the mermaid card), with the data its renderer draws.
#[derive(Clone, Debug)]
pub struct MarkdownNode(Custom);

impl MarkdownNode {
    pub fn new<T: std::any::Any + Send + Sync>(name: impl Into<String>, data: T) -> Self {
        Self(Custom {
            name: name.into(),
            text: String::new(),
            markdown: String::new(),
            data: std::sync::Arc::new(data),
            span: None,
        })
    }

    /// What find and copy see of the block.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.0.text = text.into();
        self
    }

    pub fn markdown(mut self, markdown: impl Into<String>) -> Self {
        self.0.markdown = markdown.into();
        self
    }

    pub fn data<T: 'static>(&self) -> Option<&T> {
        self.0.data.downcast_ref()
    }

    /// What find and copy see of the block.
    #[cfg(any(test, feature = "test-support"))]
    pub fn as_text(&self) -> &str {
        &self.0.text
    }

    pub fn source_range(&self) -> Option<std::ops::Range<usize>> {
        self.0.span.clone()
    }
}

/// What a block parser is given besides the node: its source.
pub struct MarkdownParseContext<'a> {
    raw: &'a str,
}

impl MarkdownParseContext<'_> {
    pub fn node_source(&self, _node: &markdown::mdast::Node) -> Option<&str> {
        Some(self.raw)
    }
}
