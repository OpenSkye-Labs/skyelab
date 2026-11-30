//! What a palette page opens with: its rows, search, hint and highlighted row.

use super::super::{Entry, Search};
use gpui::SharedString;

/// A page to open: its title, fixed rows, the rows found for each query (the empty one too), the field's hint.
#[derive(Clone)]
pub struct PageSpec {
    pub title: SharedString,
    pub entries: Vec<Entry>,
    pub search: Option<Search>,
    pub placeholder: Option<SharedString>,
    /// The row highlighted when the page opens.
    pub highlight: Highlight,
}

/// Which row a page opens on. Enter picks it, so a page whose choice has no safe default opens on none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Highlight {
    #[default]
    First,
    /// Nothing: Enter picks nothing until ↑/↓, a hover or a query highlights a row.
    Nothing,
    /// The entry at this index of the page's entries.
    Entry(usize),
}

impl PageSpec {
    pub fn new(title: impl Into<SharedString>, entries: Vec<Entry>) -> Self {
        Self {
            title: title.into(),
            entries,
            search: None,
            placeholder: None,
            highlight: Highlight::First,
        }
    }

    pub fn highlight(mut self, highlight: Highlight) -> Self {
        self.highlight = highlight;
        self
    }

    pub fn search(mut self, search: Search) -> Self {
        self.search = Some(search);
        self
    }

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = Some(text.into());
        self
    }
}
