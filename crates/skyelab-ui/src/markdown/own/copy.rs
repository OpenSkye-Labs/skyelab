//! What a selection in a reply copies: the engine's plain text (the old kit 0.11 `text/document.rs` `selected_text`,
//! `text/node.rs` `text_by_kind`). Each block's text then a newline, list items one after another, a table's cells
//! joined by a space a row a line and a blank line after it, blocks between the selection's ends whole.

use super::TextViewState;
use super::blocks::{Key, block_key};
use super::select::leaf_key;
use crate::selection::{self, CopyFn, Picked};
use gpui::{Bounds, Pixels, Point, WeakEntity};
use skyelab_core::markdown::{Block, Custom, Paragraph};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// The selected range of each leaf, by its key; `None` copies whole leaves.
type Selected = Option<HashMap<Key, Range<usize>>>;

/// The copy of a reply whose runs are `metas` (leaf and start in it) and whose diagrams (by address in the parse) are `customs`.
pub(super) fn copy_fn(
    state: WeakEntity<TextViewState>,
    metas: &[(Key, usize)],
    customs: &[(usize, Bounds<Pixels>)],
) -> CopyFn {
    let (metas, customs) = (metas.to_vec(), customs.to_vec());
    Rc::new(move |picked: &Picked, cx| {
        let Some(state) = state.upgrade() else {
            return String::new();
        };
        let blocks = state.read(cx).doc().blocks();
        plain(blocks, &metas, &customs, picked)
    })
}

/// A reply is not a scrolling text view, so the old kit finds no block under the selection's ends and copies from the
/// first block that holds a selection to the last: each its selected text, one that holds none but was crossed and
/// draws no text (a diagram the band only reaches) nothing, any other block between whole.
fn plain(
    blocks: &[Block],
    metas: &[(Key, usize)],
    customs: &[(usize, Bounds<Pixels>)],
    picked: &Picked,
) -> String {
    let mut selected: HashMap<Key, Range<usize>> = HashMap::new();
    for ((leaf, offset), range) in metas.iter().zip(picked.ranges) {
        let Some(r) = range else { continue };
        let r = offset + r.start..offset + r.end;
        selected
            .entry(*leaf)
            .and_modify(|u| *u = u.start.min(r.start)..u.end.max(r.end))
            .or_insert(r);
    }
    let selected = Some(selected);
    let parts: Vec<(bool, String)> = blocks
        .iter()
        .map(|block| {
            let part = text(block, &selected, customs, picked.band);
            (
                !part.is_empty() || reached(block, customs, picked.band),
                part,
            )
        })
        .collect();
    let (Some(first), Some(last)) = (
        parts.iter().position(|(painted, _)| *painted),
        parts.iter().rposition(|(painted, _)| *painted),
    ) else {
        return String::new();
    };
    let mut out = String::new();
    for (ix, (painted, part)) in parts.iter().enumerate().take(last + 1).skip(first) {
        if !part.is_empty() {
            out.push_str(part);
        } else if !painted {
            out.push_str(&text(&blocks[ix], &None, customs, picked.band));
        }
    }
    out
}

fn leaf(key: Key, all: &str, selected: &Selected) -> String {
    match selected {
        None => all.to_owned(),
        Some(map) => map
            .get(&key)
            .and_then(|r| all.get(r.clone()))
            .unwrap_or_default()
            .to_owned(),
    }
}

fn line(mut text: String) -> String {
    if !text.is_empty() {
        text.push('\n');
    }
    text
}

type Customs<'a> = &'a [(usize, Bounds<Pixels>)];
type Band = Option<(Point<Pixels>, Point<Pixels>)>;

fn bounds_of(c: &Custom, customs: Customs) -> Option<Bounds<Pixels>> {
    let at = std::ptr::from_ref(c).addr();
    customs.iter().find(|(a, _)| *a == at).map(|(_, b)| *b)
}

/// Whether the band reaches a diagram in `block`, which then counts as holding a selection.
fn reached(block: &Block, customs: Customs, band: Band) -> bool {
    match block {
        Block::Custom(c) => bounds_of(c, customs)
            .zip(band)
            .is_some_and(|(b, band)| selection::reaches(b, band)),
        Block::Quote { children: c, .. }
        | Block::Html { children: c, .. }
        | Block::List { items: c, .. }
        | Block::Item { children: c, .. } => c.iter().any(|b| reached(b, customs, band)),
        _ => false,
    }
}

fn paragraph(p: &Paragraph, key: Option<Key>, selected: &Selected) -> String {
    line(leaf(leaf_key(key, p), &p.text(), selected))
}

/// `block`'s text as the engine copies it: whole (`selected` is `None`) or its selected part.
fn text(block: &Block, selected: &Selected, customs: Customs, band: Band) -> String {
    let children = |c: &[Block]| {
        c.iter()
            .map(|b| text(b, selected, customs, band))
            .collect::<String>()
    };
    match block {
        Block::Paragraph(p) => paragraph(p, block_key(&p.span), selected),
        Block::Heading { text, span, .. } => paragraph(text, block_key(span), selected),
        Block::Code(c) => line(leaf(leaf_key(block_key(&c.span), c), &c.code, selected)),
        Block::List { items, .. } => children(items),
        Block::Item { children: c, .. } => children(c),
        Block::Quote { children: c, .. } | Block::Html { children: c, .. } => line(children(c)),
        Block::Table(t) => {
            let mut ordinal = 0;
            let mut out = String::new();
            for row in t.rows.iter().filter(|r| !r.is_empty()) {
                let cells: Vec<String> = row
                    .iter()
                    .map(|cell| {
                        ordinal += 1;
                        let key = t.span.as_ref().map(|s| (s.start, ordinal));
                        leaf(leaf_key(key, cell), &cell.text(), selected)
                    })
                    .filter(|c| selected.is_none() || !c.is_empty())
                    .collect();
                if !cells.is_empty() {
                    out.push_str(&cells.join(" "));
                    out.push('\n');
                }
            }
            line(out)
        }
        Block::Custom(c) if selected.is_none() => line(c.text.clone()),
        Block::Custom(c) => match bounds_of(c, customs).zip(band) {
            Some((b, band)) if selection::covers_block(b, band) => line(c.text.clone()),
            _ => String::new(),
        },
        _ => String::new(),
    }
}
