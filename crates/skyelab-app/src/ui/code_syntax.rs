//! A code editor's colors: the whole text parsed with `ui::syntax`, as gpui-component's syntect highlighter does.
//! Up to [`SYNC_PARSE_MAX_BYTES`] it parses again on each change; a bigger text keeps its colors, moved by each
//! edit (the spans an edit touched dropped), until a background parse [`PARSE_DEBOUNCE`] after the last edit. The
//! fold candidates are made with the colors and move with them.

use super::TextInput;
use super::code_fold::{self, Fold};
use super::text_edit::{Buffer, Change};
use gpui::{AppContext as _, Context, Task};
use std::ops::Range;
use std::time::Duration;

const SYNC_PARSE_MAX_BYTES: usize = 64 * 1024;
const PARSE_DEBOUNCE: Duration = Duration::from_millis(150);

/// Highlight names over byte ranges of the whole text, in order.
type Spans = Vec<(Range<usize>, &'static str)>;

#[derive(Default)]
pub(super) struct Syntax {
    language: String,
    spans: Spans,
    version: Option<u64>,
    parse: Option<Task<()>>,
    pub candidates: Vec<Fold>,
    /// Counts each time `candidates` were made again.
    pub generation: u64,
}

/// The colors and, for a language syntect knows, the folds of `text`.
fn parse_all(language: &str, text: &str) -> (Spans, Vec<Fold>) {
    let folds = match super::syntax::known(language) {
        true => code_fold::candidates(text),
        false => Vec::new(),
    };
    (parse(language, text), folds)
}

fn parse(language: &str, text: &str) -> Spans {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Spans::new();
    let mut start = 0;
    for (line, spans) in lines.iter().zip(super::syntax::highlight_editor(
        language,
        lines.iter().copied(),
    )) {
        out.extend(
            spans
                .into_iter()
                .map(|(r, n)| (start + r.start..start + r.end, n)),
        );
        start += line.len() + 1;
    }
    out
}

fn shift(spans: &mut Spans, c: &Change) {
    let (start, end) = (c.start, c.start + c.removed);
    spans.retain_mut(|(r, _)| {
        if r.end <= start {
            true
        } else if r.start >= end {
            *r = r.start - c.removed + c.inserted..r.end - c.removed + c.inserted;
            true
        } else {
            false
        }
    });
}

impl Syntax {
    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn set_language(&mut self, language: &str) {
        *self = Self {
            language: language.to_owned(),
            generation: self.generation + 1,
            ..Self::default()
        };
    }

    /// Follows `buffer`'s text: moves the colors by its changes and parses again, now or in the background.
    pub fn sync(&mut self, buffer: &Buffer, cx: &mut Context<TextInput>) {
        if self.version == Some(buffer.version()) {
            return;
        }
        match self.version.and_then(|v| buffer.changes_since(v)) {
            Some(changes) => changes.iter().for_each(|c| {
                shift(&mut self.spans, c);
                code_fold::shift(&mut self.candidates, c);
            }),
            None => {
                self.spans.clear();
                self.candidates.clear();
            }
        }
        self.version = Some(buffer.version());
        let text = buffer.text();
        if text.len() <= SYNC_PARSE_MAX_BYTES {
            self.parse = None;
            (self.spans, self.candidates) = parse_all(&self.language, text);
            self.generation += 1;
            return;
        }
        let (language, text) = (self.language.clone(), text.to_owned());
        // Replacing the task drops the one before, still waiting out its debounce or parsing.
        self.parse = Some(cx.spawn(async move |input, cx| {
            cx.background_executor().timer(PARSE_DEBOUNCE).await;
            let (spans, candidates) = cx
                .background_spawn(async move { parse_all(&language, &text) })
                .await;
            let _ = input.update(cx, |input, cx| {
                if let Some(code) = input.code.as_mut() {
                    code.syntax.spans = spans;
                    code.syntax.candidates = candidates;
                    code.syntax.generation += 1;
                    cx.notify();
                }
            });
        }));
    }

    /// The names over `range` of the text, as ranges from its start.
    pub fn spans_in(&self, range: Range<usize>) -> Vec<(Range<usize>, &'static str)> {
        let from = self.spans.partition_point(|(r, _)| r.end <= range.start);
        self.spans[from..]
            .iter()
            .take_while(|(r, _)| r.start < range.end)
            .map(|(r, n)| {
                let (a, b) = (r.start.max(range.start), r.end.min(range.end));
                (a - range.start..b - range.start, *n)
            })
            .filter(|(r, _)| !r.is_empty())
            .collect()
    }
}
