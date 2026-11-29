//! What a table's copy actions take: its cells as text and the table written back as markdown.

use super::{Align, Paragraph, Table};
use std::ops::Range;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableData {
    /// The first row's cells, as text.
    pub headers: Vec<String>,
    /// The other rows' cells, as text; ragged while a table streams in.
    pub rows: Vec<Vec<String>>,
    /// The table as GFM pipe-table markdown; a column with no alignment is written left-aligned.
    pub markdown: String,
    pub span: Option<Range<usize>>,
}

impl Table {
    pub fn data(&self) -> TableData {
        let text = |row: &Vec<Paragraph>| {
            row.iter()
                .map(|c| c.text().trim().to_owned())
                .collect::<Vec<_>>()
        };
        TableData {
            headers: self.rows.first().map(text).unwrap_or_default(),
            rows: self.rows.iter().skip(1).map(text).collect(),
            markdown: self.markdown(),
            span: self.span.clone(),
        }
    }

    /// Cell newlines become spaces and `|` is escaped, so rows stay whole.
    fn markdown(&self) -> String {
        let mut lines = Vec::with_capacity(self.rows.len() + 1);
        for (i, row) in self.rows.iter().enumerate() {
            let cells: Vec<String> = row
                .iter()
                .map(|c| {
                    cell_markdown(c)
                        .trim()
                        .replace('\n', " ")
                        .replace('|', "\\|")
                })
                .collect();
            lines.push(format!("| {} |", cells.join(" | ")));
            if i == 0 {
                let aligns: Vec<&str> = (0..row.len())
                    .map(|i| match self.aligns.get(i).copied().unwrap_or_default() {
                        Align::None | Align::Left => ":--",
                        Align::Center => ":-:",
                        Align::Right => "--:",
                    })
                    .collect();
                lines.push(format!("| {} |", aligns.join(" | ")));
            }
        }
        lines.join("\n")
    }
}

/// A cell written back as markdown: each run as the last of its marks spells it, over that mark's text alone, which
/// is how table copy has always written it (stage 7c matches it; changing it changes what copy gives).
fn cell_markdown(p: &Paragraph) -> String {
    let mut out = String::new();
    for inline in &p.inlines {
        let mut text = inline.text.clone();
        for (range, mark) in &inline.marks {
            let part = &inline.text[range.clone()];
            if mark.bold {
                text = format!("**{part}**");
            }
            if mark.italic {
                text = format!("*{part}*");
            }
            if mark.strikethrough {
                text = format!("~~{part}~~");
            }
            if mark.code {
                text = format!("`{part}`");
            }
            if mark.highlight.is_some() {
                text = format!("=={part}==");
            }
            if let Some(link) = &mark.link {
                text = format!("[{part}]({})", link.url);
            }
        }
        if let Some(image) = &inline.image {
            let alt = image.alt.clone().unwrap_or_default();
            let title = image
                .title
                .as_ref()
                .map_or(String::new(), |t| format!(" \"{t}\""));
            text.push_str(&format!("![{alt}]({}{title})", image.url));
        }
        out.push_str(&text);
    }
    out.push_str("\n\n");
    out
}
