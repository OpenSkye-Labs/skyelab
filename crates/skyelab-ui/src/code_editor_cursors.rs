//! Own UI kit, stage 6d-2b: reads every selection of a code editor after a run of steps, as the reference editor
//! frozen in stage 8j-1 was read (it made public only its primary selection): the primary, the caret of every
//! selection (from the painted frame), what Copy puts on the clipboard, and the text after a marker is typed at every
//! cursor (in a fresh run of the same steps, so nothing typed leaks into the next step). Ours gives the same reading
//! from its own selections, by the reference's rules (Copy in text order, typing merges first). The selections are
//! also probed the reference's way ([`probed`]): where that pins one set down, the set is frozen too.

use super::code_editor_cursor_steps::{Act, run_act};
use super::code_editor_harness::{
    Engine, Field, Host, Spec, bounds_of, cmd, open, selection, value,
};
use gpui::{ClipboardItem, Entity, TestAppContext, VisualTestContext};

/// A character no test text holds.
const MARK: &str = "\u{E000}";
/// What the clipboard holds before Copy, so a Copy that passes the key on is told from one that copies.
const UNTOUCHED: &str = "\u{E001}";

/// Every selection as (anchor, head) in bytes: the primary first, then the others by where they start.
pub(super) type Cursors = Vec<(usize, usize)>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Reading {
    pub value: String,
    pub primary: (usize, usize),
    /// Where a caret is painted, sorted (a caret on another's place counts twice).
    pub heads: Vec<usize>,
    /// The clipboard after Copy; `None` when Copy left it alone.
    pub copied: Option<String>,
    /// The text after the marker was typed; `None` when typing changed nothing (read-only).
    pub marked: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    pub reading: Reading,
    /// The selections, when the reading pins them down (theirs) or always (ours).
    pub cursors: Option<Cursors>,
}

/// What `engine`'s editor shows after `steps`.
pub(super) fn seen(cx: &mut TestAppContext, spec: &Spec, engine: Engine, steps: &[Act]) -> Seen {
    let mut spec = spec.clone();
    spec.engine = engine;
    let editable = !spec.read_only;
    let (view, vcx) = open(cx, spec);
    for step in steps {
        run_act(&view, vcx, step);
    }
    let Engine::Ours = engine;
    ours(&view, vcx, editable)
}

/// The selections after `steps`, probed the way the reference's were (Copy, then a typed marker), `None` where that
/// doesn't pin one set down.
fn probed_cursors(cx: &mut TestAppContext, spec: &Spec, steps: &[Act]) -> Option<Cursors> {
    let (view, vcx) = open(cx, spec.clone());
    for step in steps {
        run_act(&view, vcx, step);
    }
    probed(&view, vcx).cursors
}

/// Runs `steps` in our editor and fails at the first step after which the reading, or the probed selections, differ
/// from the frozen reference's.
pub(super) fn same(cx: &mut TestAppContext, spec: &Spec, steps: &[Act]) {
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for i in 0..steps.len() {
        let ours = seen(cx, spec, Engine::Ours, &steps[..=i]);
        record.check(
            format!("{i} {:?} reading", steps[i]),
            format!("{:?}", ours.reading),
        );
        let probed = probed_cursors(cx, spec, &steps[..=i]);
        record.check(format!("{i} {:?} cursors", steps[i]), format!("{probed:?}"));
        // Where the probe pins one set down, it is the set our editor really holds.
        if probed.is_some() {
            assert_eq!(ours.cursors, probed, "after step {i} ({:?})", steps[i]);
        }
    }
    record.finish();
}

/// The primary, then the rest by start (ties keep their order).
fn sorted(all: &[(usize, usize)]) -> Cursors {
    let mut rest = all[1..].to_vec();
    rest.sort_by_key(|&(a, h)| a.min(h));
    let mut out = vec![all[0]];
    out.extend(rest);
    out
}

fn ours(view: &Entity<Host>, vcx: &mut VisualTestContext, editable: bool) -> Seen {
    let text = value(view, vcx);
    let primary = selection(view, vcx);
    let all = view.read_with(vcx, |h, cx| match &h.field {
        Field::Ours(i) => i.read(cx).selections(),
    });
    assert_eq!(all[0], primary, "the primary comes first");
    let mut reading = reading_of(&text, &all, editable);
    // The carets are read from the frame, as theirs are: a caret not drawn is a difference too.
    reading.heads = painted_heads(view, vcx, &text);
    Seen {
        reading,
        cursors: Some(sorted(&all)),
    }
}

/// The reading theirs would give for `all` (primary first) over `text`: Copy joins the selected texts in text order
/// (the old kit's `input/base/state.rs:3337`), typing first merges overlapping and touching selections (`cursor.rs:205`)
/// and replaces each.
pub(super) fn reading_of(text: &str, all: &[(usize, usize)], editable: bool) -> Reading {
    let mut ranges: Vec<(usize, usize)> = all.iter().map(|&(a, h)| (a.min(h), a.max(h))).collect();
    let mut heads: Vec<usize> = all.iter().map(|s| s.1).collect();
    heads.sort_unstable();
    let mut chosen: Vec<(usize, usize)> = ranges.iter().copied().filter(|(s, e)| s < e).collect();
    chosen.sort_by_key(|r| r.0);
    let texts: Vec<&str> = chosen.iter().map(|&(s, e)| &text[s..e]).collect();
    ranges.sort_by_key(|r| r.0);
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for r in ranges {
        match merged.last_mut() {
            Some(last) if r.0 <= last.1 => last.1 = last.1.max(r.1),
            _ => merged.push(r),
        }
    }
    let mut marked = text.to_owned();
    for &(s, e) in merged.iter().rev() {
        marked.replace_range(s..e, MARK);
    }
    Reading {
        value: text.to_owned(),
        primary: all[0],
        heads,
        copied: (!texts.is_empty()).then(|| texts.join("\n")),
        marked: editable.then_some(marked),
    }
}

/// The byte offsets whose caret sits where a 1 px caret quad was painted in the last frame. A caret can stand at a
/// character's left edge or, at a wrapped row's end, at the right edge of the row's last character.
fn painted_heads(view: &Entity<Host>, vcx: &mut VisualTestContext, text: &str) -> Vec<usize> {
    let (quads, scale) = vcx.update(|window, _| (window.painted_quads(), window.scale_factor()));
    let px = |p: gpui::ScaledPixels| p.0 / scale;
    // A caret is 1 px wide and shorter than a row (theirs 0.85 of it); an indent guide spans whole rows.
    let row = bounds_of(view, vcx, 0..0).map_or(20., |b| f32::from(b.size.height));
    let carets: Vec<(f32, f32)> = quads
        .iter()
        .map(|q| q.bounds)
        .filter(|b| {
            px(b.size.width) <= 1.5 && px(b.size.height) >= 8. && px(b.size.height) < row - 0.5
        })
        .map(|b| (px(b.origin.x), px(b.origin.y) + px(b.size.height) / 2.))
        .collect();
    // (offset, x, top, bottom)
    let mut stops: Vec<(usize, f32, f32, f32)> = Vec::new();
    let (mut width, mut last) = (0., None::<(f32, f32)>);
    let mut units = 0;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        let len = if i == text.len() { 0 } else { c.len_utf16() };
        if let Some(b) = bounds_of(view, vcx, units..units) {
            stops.push((
                i,
                f32::from(b.left()),
                f32::from(b.top()),
                f32::from(b.bottom()),
            ));
        }
        if len > 0
            && c != '\n'
            && let Some(b) = bounds_of(view, vcx, units..units + len)
        {
            let (left, top) = (f32::from(b.left()), f32::from(b.top()));
            // A character's advance is the step from the one before it on its row (theirs' boxes are narrower);
            // a row's last character's box runs on to the next row, so only its top is its own.
            if let Some((t, l)) = last
                && t == top
            {
                width = left - l;
            }
            last = Some((top, left));
            stops.push((i, left, top, top + row));
            stops.push((i + c.len_utf8(), left + width, top, top + row));
        }
        units += len;
    }
    let mut heads: Vec<usize> = carets
        .iter()
        .map(|&(x, y)| {
            let near = stops
                .iter()
                .filter(|s| s.2 <= y && y <= s.3)
                .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
                .filter(|s| (s.1 - x).abs() <= 1.5);
            near.unwrap_or_else(|| {
                let row: Vec<_> = stops.iter().filter(|s| s.2 <= y && y <= s.3).collect();
                panic!(
                    "no offset under the caret at {x},{y} in {text:?}; stops on its row: {row:?}"
                )
            })
            .0
        })
        .collect();
    heads.sort_unstable();
    heads
}

/// Reads an editor the way the reference was read: no access to its selections but the primary.
pub(super) fn probed(view: &Entity<Host>, vcx: &mut VisualTestContext) -> Seen {
    let text = value(view, vcx);
    let primary = selection(view, vcx);
    let heads = painted_heads(view, vcx, &text);
    vcx.write_to_clipboard(ClipboardItem::new_string(UNTOUCHED.to_owned()));
    vcx.simulate_keystrokes(&cmd("c"));
    let copied = vcx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .filter(|t| t != UNTOUCHED);
    vcx.simulate_input(MARK);
    vcx.run_until_parked();
    let marked = Some(value(view, vcx)).filter(|m| *m != text);
    let cursors = marked
        .as_deref()
        .and_then(|m| solve(&text, m, &heads, copied.as_deref()))
        .filter(|all| all.contains(&primary))
        .map(|mut all| {
            let p = all.iter().position(|s| *s == primary).expect("contains it");
            let first = all.remove(p);
            all.insert(0, first);
            sorted(&all)
        });
    Seen {
        reading: Reading {
            value: text,
            primary,
            heads,
            copied,
            marked,
        },
        cursors,
    }
}

/// The one set of disjoint selections (by start) consistent with the marker, the heads and the copy; `None` when
/// there are none (theirs held overlapping or touching ones, which typing merged) or several.
pub(super) fn solve(
    text: &str,
    marked: &str,
    heads: &[usize],
    copied: Option<&str>,
) -> Option<Vec<(usize, usize)>> {
    let segs: Vec<&str> = marked.split(MARK).collect();
    if segs.len() - 1 != heads.len() {
        return None;
    }
    let mut found: Vec<Vec<(usize, usize)>> = Vec::new();
    let mut ranges = Vec::new();
    spans(text, &segs, segs[0].len(), 1, &mut ranges, &mut found);
    let mut fits: Vec<Vec<(usize, usize)>> = found
        .into_iter()
        .filter_map(|ranges| {
            let picked: Vec<(usize, usize)> = ranges
                .iter()
                .zip(heads)
                .map(|(&(s, e), &h)| match h {
                    h if h == e => Some((s, e)),
                    h if h == s => Some((e, s)),
                    _ => None,
                })
                .collect::<Option<_>>()?;
            let texts: Vec<&str> = ranges
                .iter()
                .filter(|(s, e)| s < e)
                .map(|&(s, e)| &text[s..e])
                .collect();
            let joined = (!texts.is_empty()).then(|| texts.join("\n"));
            (joined.as_deref() == copied).then_some(picked)
        })
        .collect();
    fits.dedup();
    (fits.len() == 1).then(|| fits.remove(0))
}

/// Every way `text` splits into `segs` with a selection between each two: `at` is where selection `i - 1` starts.
fn spans(
    text: &str,
    segs: &[&str],
    at: usize,
    i: usize,
    ranges: &mut Vec<(usize, usize)>,
    found: &mut Vec<Vec<(usize, usize)>>,
) {
    if i == segs.len() {
        found.push(ranges.clone());
        return;
    }
    let last = i == segs.len() - 1;
    for end in at..=text.len() {
        if !text.is_char_boundary(end) || !text[end..].starts_with(segs[i]) {
            continue;
        }
        if last && end + segs[i].len() != text.len() {
            continue;
        }
        ranges.push((at, end));
        spans(text, segs, end + segs[i].len(), i + 1, ranges, found);
        ranges.pop();
    }
}

#[test]
fn solve_reads_reversed_and_empty_selections() {
    // A caret at 2 and "ef" selected backwards (7 to 5) in "abcd\nef".
    let text = "abcd\nef";
    let marked = format!("ab{MARK}cd\n{MARK}");
    assert_eq!(
        solve(text, &marked, &[2, 5], Some("ef")),
        Some(vec![(2, 2), (7, 5)])
    );
    // The reading of that set is the one theirs gives.
    let r = reading_of(text, &[(2, 2), (7, 5)], true);
    assert_eq!(r.marked.as_deref(), Some(marked.as_str()));
    assert_eq!(r.copied.as_deref(), Some("ef"));
}

#[test]
fn touching_selections_read_merged_and_unsolved() {
    // "bc" selected and a caret at its end: typing merges them into one marker.
    let text = "abcd";
    let r = reading_of(text, &[(1, 3), (3, 3)], true);
    assert_eq!(r.marked.as_deref(), Some(format!("a{MARK}d").as_str()));
    assert_eq!(r.heads, [3, 3]);
    assert_eq!(
        solve(text, r.marked.as_deref().expect("editable"), &r.heads, None),
        None
    );
}
