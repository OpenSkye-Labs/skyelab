//! SkyeLab's own markdown drawing (own UI kit, stage 7d): our model (`skyelab_core::markdown`) drawn with our
//! elements, under the names the app uses of the engine in [`super`], so stage 7d-2 swaps by re-export. Until then
//! the timeline draws with it only when a debug build asks (`SKYELAB_VERIFY_MARKDOWN=own`, [`set_on`]).
//! Drawn here: paragraphs and inline marks, inline code and images (the engine's inline flow), headings, lists and
//! task boxes, quotes, rules, code blocks, tables, HTML blocks, custom blocks, find marks and the stream fade.

mod blocks;
mod copy;
pub mod fade;
mod flow;
mod flow_layout;
mod image;
mod list;
mod paragraph;
mod select;
mod state;
mod style;
mod table;
mod text;
mod view;
mod wrap;

pub use fade::Motion as TextViewMotion;
pub use skyelab_core::markdown::TableData;
pub use state::{RangeHighlight, RenderedText, TextViewState};
pub use style::mark_colors;
pub use view::TextView;

use gpui::{App, Global, SharedString};
use skyelab_core::markdown::{Code, Custom};

/// The motion for a reply: `live` words fade in as they stream, as the engine's skin times them; a finished reply
/// shows at once.
pub fn stream_fade(live: bool) -> TextViewMotion {
    if !live {
        return TextViewMotion::default();
    }
    TextViewMotion {
        fade: super::FADE,
        stagger: super::STAGGER,
    }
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
    #[cfg(test)]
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

/// Whether the timeline draws markdown with ours (a debug-build switch until 7d-2 makes ours the only path).
struct On(bool);

impl Global for On {}

pub fn set_on(cx: &mut App, on: bool) {
    cx.set_global(On(on));
}

pub fn is_on(cx: &App) -> bool {
    cx.try_global::<On>().is_some_and(|o| o.0)
}

/// The switch for `SKYELAB_VERIFY_MARKDOWN`'s `value`: on only for `own`, and only in a debug build.
pub fn from_env(value: Option<&str>, debug: bool) -> bool {
    debug && value == Some("own")
}
