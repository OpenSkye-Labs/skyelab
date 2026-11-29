//! Own UI kit, stage 6c-2 (.agent/plans/2026-11-29-own-ui-kit-composer-swap.md): `TextInput::merge_tokens`, the one
//! chip step the composer's mentions and the UI Gallery's sample share. The chips held stay; each found range becomes
//! a chip unless the selection sits inside it, its text differs, or a held chip already covers it; and nothing
//! changes while an input method composes.

use super::text_area_tokens_harness::{Engine, Spec, chips, open, ours, select, value};
use crate::ui::Token;
use gpui::{EntityInputHandler as _, TestAppContext};

fn found(text: &str, ranges: &[(usize, usize)]) -> Vec<(std::ops::Range<usize>, Token)> {
    ranges
        .iter()
        .map(|&(a, b)| (a..b, Token::new(text[a..b].to_owned())))
        .collect()
}

#[gpui::test]
fn held_chips_stay_and_found_ones_join_them(cx: &mut TestAppContext) {
    let text = "@a.rs then @bb.rs and @c.rs x";
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, text, &[(0, 5)]));
    let input = ours(&view, vcx);
    select(&view, vcx, 24..24); // inside `@c.rs`
    // `@a.rs` again (held), `@bb.rs` (new), `@c.rs` (the caret is in it), a range whose text isn't a word's (0..3
    // overlaps the held chip).
    let mut f = found(text, &[(0, 5), (11, 17), (22, 27)]);
    f.push((0..3, Token::new("@a.")));
    input.update(vcx, |i, cx| i.merge_tokens(f, cx));
    assert_eq!(chips(&view, vcx), [(0, 5), (11, 17)]);
    assert_eq!(value(&view, vcx), text, "the text never changes");

    // With the caret out of it, `@c.rs` joins; a found range whose text differs from its token's is left out.
    select(&view, vcx, 29..29);
    let mut f = found(text, &[(22, 27)]);
    f.push((28..29, Token::new("y")));
    input.update(vcx, |i, cx| i.merge_tokens(f, cx));
    assert_eq!(chips(&view, vcx), [(0, 5), (11, 17), (22, 27)]);
}

#[gpui::test]
fn nothing_changes_while_text_is_marked(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "@a.rs ", &[]));
    let input = ours(&view, vcx);
    select(&view, vcx, 6..6);
    input.update_in(vcx, |i, window, cx| {
        i.replace_and_mark_text_in_range(None, "か", None, window, cx)
    });
    input.update(vcx, |i, cx| i.merge_tokens(found("@a.rs ", &[(0, 5)]), cx));
    assert!(chips(&view, vcx).is_empty(), "refused quietly mid-composition");
    input.update_in(vcx, |i, window, cx| i.unmark_text(window, cx));
    input.update(vcx, |i, cx| i.merge_tokens(found("@a.rs か", &[(0, 5)]), cx));
    assert_eq!(chips(&view, vcx), [(0, 5)], "the next change catches up");
}
