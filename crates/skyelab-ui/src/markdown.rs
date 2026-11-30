//! Agent replies' markdown: our parse (`skyelab_core::markdown`) drawn by our elements ([`own`]), selectable on the
//! window's selection (`ui::selection`). The app imports the names from here.

pub use own::{
    MarkdownNode, MarkdownParseContext, RangeHighlight, RenderedText, TableData, TextView,
    TextViewState, stream_fade,
};

use std::time::Duration;

pub mod own;

#[cfg(test)]
mod markdown_code_test;
#[cfg(test)]
mod own_a11y_test;
#[cfg(test)]
mod own_block_fade_test;
#[cfg(test)]
mod own_fade_test;
#[cfg(test)]
mod own_mark_test;

/// How long a block that starts streaming takes to reach full color (T3's `.chat-markdown[data-streaming] > *`).
const FADE: Duration = Duration::from_millis(600);
