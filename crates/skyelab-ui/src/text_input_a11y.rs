//! The text input's text as AccessKit text runs: a screen reader reads the characters, the caret and the selection
//! only from a field's `Role::TextRun` children. A character is a grapheme cluster, as the caret moves.

use super::text_input::TextInput;
use gpui::{A11ySubtreeBuilder, Bounds, Pixels, accesskit};
use unicode_segmentation::UnicodeSegmentation as _;

/// AccessKit holds a run's character lengths and word starts in `u8`s.
const RUN: usize = u8::MAX as usize;

struct Character {
    text: String,
    word_start: bool,
    bounds: Option<Bounds<Pixels>>,
}

pub(super) struct Runs {
    characters: Vec<Character>,
    /// (anchor, focus) in characters; None for read-only text, which has no caret.
    selection: Option<(usize, usize)>,
    scale: f32,
    /// The character each run starts at, and whether it only continues the line before it (a long line split).
    starts: Vec<(usize, bool)>,
}

fn character_index(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .take_while(|(start, _)| *start < offset)
        .count()
}

fn capture(
    text: &str,
    selection: Option<(usize, usize)>,
    scale: f32,
    bounds: Option<Vec<Bounds<Pixels>>>,
) -> Runs {
    let mut after_space = true;
    let characters = text
        .grapheme_indices(true)
        .enumerate()
        .map(|(n, (at, g))| {
            let space = g.trim().is_empty();
            let word_start = std::mem::replace(&mut after_space, space) && !space && at != 0;
            Character {
                // A cluster too long for AccessKit's length byte reads as its first character.
                text: match g.len() > RUN {
                    true => g.chars().take(1).collect(),
                    false => g.to_owned(),
                },
                word_start,
                bounds: bounds.as_ref().and_then(|b| b.get(n).copied()),
            }
        })
        .collect::<Vec<Character>>();
    // A run per line (after each line break, so a trailing one opens an empty last line) and per RUN characters.
    let mut starts = vec![(0, false)];
    let mut line_start = 0;
    for n in 1..=characters.len() {
        if matches!(characters[n - 1].text.as_str(), "\n" | "\r\n" | "\r") {
            starts.push((n, false));
            line_start = n;
        } else if n < characters.len() && (n - line_start) % RUN == 0 {
            starts.push((n, true));
        }
    }
    Runs {
        starts,
        characters,
        selection: selection
            .map(|(anchor, focus)| (character_index(text, anchor), character_index(text, focus))),
        scale,
    }
}

pub(super) fn runs_of(input: &TextInput, scale: f32) -> Runs {
    let selection = (input.buffer.anchor(), input.buffer.head());
    let text = input.buffer.text();
    // The last frame's places, while it drew this text.
    let layout = input.layout.as_ref().filter(|l| l.text == text);
    let ends = text.grapheme_indices(true).map(|(at, g)| at + g.len());
    let bounds = match &input.area {
        // A code editor builds only the rows around the view: its runs carry no places, as the old kit's editor's.
        Some(area) => (area.lines.as_ref())
            .filter(|l| l.version == input.buffer.version() && l.total == l.rows.len())
            .map(|lines| {
                let mut from = 0;
                ends.map(|end| {
                    let (a, b) = (lines.place(from, false), lines.place(end, true));
                    from = end;
                    let right = if b.y == a.y { b.x } else { a.x };
                    Bounds::from_corners(a, gpui::point(right, a.y + lines.line_height))
                })
                .collect()
            }),
        None => layout.map(|l| l.bounds_of_each(ends)),
    };
    capture(text, Some(selection), scale, bounds)
}

/// Read-only text (a reply's rendered text) as runs, with no caret and no places, as the old kit's text view gives it.
pub(super) fn read_only(text: &str, scale: f32) -> Runs {
    capture(text, None, scale, None)
}

impl Runs {
    /// (run, index in it) of character `at`: the end of a split run stays in that run; a line's start is its own.
    fn locate(&self, at: usize) -> (usize, usize) {
        let mut run = self
            .starts
            .partition_point(|(start, _)| *start <= at)
            .max(1)
            - 1;
        if run > 0 && self.starts[run] == (at, true) {
            run -= 1;
        }
        (run, at - self.starts[run].0)
    }

    fn position(&self, ids: &[accesskit::NodeId], at: usize) -> accesskit::TextPosition {
        let (run, character_index) = self.locate(at);
        accesskit::TextPosition {
            node: ids[run],
            character_index,
        }
    }

    fn run(&self, i: usize) -> &[Character] {
        let start = self.starts[i].0;
        let end = self
            .starts
            .get(i + 1)
            .map_or(self.characters.len(), |s| s.0);
        &self.characters[start..end]
    }

    pub(super) fn push(&self, builder: &mut A11ySubtreeBuilder) {
        // An empty field still has one run, to hold the caret.
        let ids: Vec<_> = (0..self.starts.len())
            .map(|i| builder.synthetic_node_id(("text-run", i)))
            .collect();
        for (i, &id) in ids.iter().enumerate() {
            let chunk = self.run(i);
            let mut node = accesskit::Node::new(accesskit::Role::TextRun);
            if self.starts.get(i + 1).is_some_and(|s| s.1) {
                node.set_next_on_line(ids[i + 1]);
            }
            if self.starts[i].1 {
                node.set_previous_on_line(ids[i - 1]);
            }
            node.set_value(chunk.iter().map(|c| c.text.as_str()).collect::<String>());
            node.set_character_lengths(
                chunk.iter().map(|c| c.text.len() as u8).collect::<Vec<_>>(),
            );
            let starts = chunk.iter().enumerate().filter(|(_, c)| c.word_start);
            node.set_word_starts(starts.map(|(i, _)| i as u8).collect::<Vec<_>>());
            let bounds: Option<Vec<_>> = chunk.iter().map(|c| c.bounds).collect();
            if let Some(bounds) = bounds
                && let Some(all) = bounds.iter().copied().reduce(|a, b| a.union(&b))
            {
                let px = |p: Pixels| f32::from(p) * self.scale;
                let left = px(all.left());
                node.set_character_positions(
                    bounds
                        .iter()
                        .map(|b| px(b.left()) - left)
                        .collect::<Vec<_>>(),
                );
                node.set_character_widths(
                    bounds.iter().map(|b| px(b.size.width)).collect::<Vec<_>>(),
                );
                node.set_bounds(accesskit::Rect {
                    x0: left.into(),
                    y0: px(all.top()).into(),
                    x1: px(all.right()).into(),
                    y1: px(all.bottom()).into(),
                });
            }
            builder.push_child(id, node);
        }
        let Some((anchor, focus)) = self.selection else {
            return;
        };
        builder
            .parent_node()
            .set_text_selection(accesskit::TextSelection {
                anchor: self.position(&ids, anchor),
                focus: self.position(&ids, focus),
            });
    }
}

#[cfg(test)]
pub(super) fn runs(text: &str, anchor: usize, focus: usize) -> Runs {
    capture(text, Some((anchor, focus)), 1., None)
}

#[cfg(test)]
impl Runs {
    pub(super) fn characters(&self) -> usize {
        self.characters.len()
    }

    pub(super) fn places(&self) -> Vec<Option<Bounds<Pixels>>> {
        self.characters.iter().map(|c| c.bounds).collect()
    }

    /// The selection, None for read-only text.
    pub(super) fn caret(&self) -> Option<(usize, usize)> {
        self.selection
    }

    pub(super) fn selection(&self) -> (usize, usize) {
        self.selection.expect("a field's runs carry its selection")
    }

    pub(super) fn run_texts(&self) -> Vec<String> {
        (0..self.starts.len())
            .map(|i| self.run(i).iter().map(|c| c.text.as_str()).collect())
            .collect()
    }

    pub(super) fn selection_by_run(&self) -> ((usize, usize), (usize, usize)) {
        let (anchor, focus) = self.selection();
        (self.locate(anchor), self.locate(focus))
    }
}
