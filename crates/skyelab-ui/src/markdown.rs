//! Agent replies' markdown: our parse (`skyelab_core::markdown`) drawn by our elements ([`own`]), selectable on the
//! window's selection (`ui::selection`). The app imports the names from here.

pub use own::{
    MarkdownNode, MarkdownParseContext, RangeHighlight, RenderedText, TableData, TextView,
    TextViewState, stream_fade,
};

use std::time::Duration;

#[cfg(any(test, feature = "test-support"))]
pub mod engine;
pub mod own;

#[cfg(test)]
mod markdown_code_test;
#[cfg(test)]
mod own_a11y_test;
#[cfg(test)]
mod own_fade_test;
#[cfg(test)]
mod own_mark_test;

/// How long a streamed word takes to reach full color, and how much later each next word of a chunk starts: a chunk
/// lights up as one gesture, while the fade outlasts the pause between chunks.
const FADE: Duration = Duration::from_millis(280);
const STAGGER: Duration = Duration::from_millis(10);
