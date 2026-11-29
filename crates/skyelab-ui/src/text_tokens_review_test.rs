//! Review findings on 6c-1's inline tokens, each a red test before its fix.

use super::text_area_tokens_harness::{Engine, Spec, chips, events, open, ours, select, value};
use super::text_edit::{Buffer, Intent};
use super::{TextContent, Token};
use gpui::{EntityInputHandler as _, TestAppContext};

#[test]
fn undoing_an_edit_that_starts_inside_a_later_token_drops_it() {
    let mut b = Buffer::default();
    b.set_text("@");
    b.replace(1..1, "a", Intent::Typing);
    let content = TextContent::new("@a")
        .with_token(0..2, Token::new("@a"))
        .expect("valid");
    b.set_spans(content.tokens().to_vec());
    assert!(b.undo());
    assert_eq!(b.text(), "@");
    assert!(b.spans().is_empty(), "the undone edit cut the token");
}

#[gpui::test]
fn a_caret_set_inside_a_chip_goes_to_its_end(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "see @a.rs now", &[(4, 9)]));
    let input = ours(&view, vcx);
    select(&view, vcx, 6..6);
    assert_eq!(input.read_with(vcx, |i, _| i.selected_range()), 9..9);
    input.update_in(vcx, |i, window, cx| i.replace("x", window, cx));
    assert_eq!(value(&view, vcx), "see @a.rsx now");
    assert_eq!(chips(&view, vcx), [(4, 9)]);
}

#[gpui::test]
fn the_platform_inserting_inside_a_chip_keeps_it(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "see @a.rs now", &[(4, 9)]));
    let input = ours(&view, vcx);
    input.update_in(vcx, |i, window, cx| {
        i.replace_text_in_range(Some(6..6), "x", window, cx)
    });
    assert_eq!(value(&view, vcx), "see @a.rsx now");
    assert_eq!(chips(&view, vcx), [(4, 9)]);
}

#[gpui::test]
fn a_composition_over_a_chip_cancelled_back_keeps_it(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "see @a.rs now", &[(4, 9)]));
    let input = ours(&view, vcx);
    select(&view, vcx, 4..9);
    input.update_in(vcx, |i, window, cx| {
        i.replace_and_mark_text_in_range(None, "か", None, window, cx)
    });
    input.update_in(vcx, |i, window, cx| {
        i.replace_and_mark_text_in_range(None, "@a.rs", None, window, cx)
    });
    input.update_in(vcx, |i, window, cx| i.unmark_text(window, cx));
    assert_eq!(value(&view, vcx), "see @a.rs now");
    vcx.simulate_keystrokes(&super::text_area_harness::cmd("z"));
    assert_eq!(chips(&view, vcx), [(4, 9)], "the chip comes back with an undo");
}

#[gpui::test]
fn a_read_only_field_keeps_no_swallowed_newline(cx: &mut TestAppContext) {
    let mut spec = Spec::new(Engine::Ours, "hi", &[]);
    spec.read_only = true;
    let (view, vcx) = open(cx, spec);
    let input = ours(&view, vcx);
    input.update(vcx, |i, cx| i.set_submit_on_enter(true, cx));
    vcx.simulate_keystrokes("enter");
    input.update_in(vcx, |i, window, cx| i.replace_text_in_range(None, "x", window, cx));
    view.update(vcx, |a, cx| {
        a.spec.read_only = false;
        cx.notify();
    });
    vcx.run_until_parked();
    input.update(vcx, |i, cx| i.set_submit_on_enter(false, cx));
    events(&view, vcx);
    input.update_in(vcx, |i, window, cx| i.replace_text_in_range(None, "\n", window, cx));
    assert_eq!(value(&view, vcx), "hi\n", "the platform's newline goes in");
}
