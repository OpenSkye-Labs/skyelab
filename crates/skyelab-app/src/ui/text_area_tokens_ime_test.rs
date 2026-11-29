//! Own UI kit, stage 6c-1 (.agent/plans/2026-11-29-own-ui-kit-composer-6c1.md), criterion 6: an input method
//! composing next to a chip. Tokens can't change while text is marked, the platform's boxes account for the chip's
//! drawn width, a point on a chip lands on its edge, never inside it, and the commit keeps the chip.

use super::TextInputEvent::Change;
use super::text_area_tokens_harness::{Engine, Spec, chips, events, open, ours, select, value};
use super::text_tokens::TokenError;
use crate::ui::{TextContent, Token};
use gpui::{EntityInputHandler as _, TestAppContext, point};

#[gpui::test]
fn composing_after_a_chip(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "ab @c.rs ", &[(3, 8)]));
    let input = ours(&view, vcx);
    select(&view, vcx, 9..9);
    input.update_in(vcx, |i, window, cx| {
        i.replace_and_mark_text_in_range(None, "か", None, window, cx)
    });
    assert_eq!(value(&view, vcx), "ab @c.rs か");
    let refused = input.update(vcx, |i, cx| {
        i.set_tokens(TextContent::new("ab @c.rs か"), cx)
    });
    assert_eq!(refused, Err(TokenError::CompositionActive));
    assert_eq!(chips(&view, vcx), [(3, 8)], "the chip stays while text is marked");
    assert!(events(&view, vcx).is_empty(), "no Change mid-composition");

    vcx.run_until_parked();
    let chip = vcx.debug_bounds("chip-3").expect("the chip is drawn");
    let space = input
        .update_in(vcx, |i, window, cx| {
            i.bounds_for_range(8..9, gpui::Bounds::default(), window, cx)
        })
        .expect("the space is drawn");
    let marked = input
        .update_in(vcx, |i, window, cx| {
            i.bounds_for_range(9..10, gpui::Bounds::default(), window, cx)
        })
        .expect("the marked text is drawn");
    // The chip's drawn box snaps to device pixels (half a pixel at 2x); the text doesn't.
    let near = |a: gpui::Pixels, b: gpui::Pixels| (f32::from(a) - f32::from(b)).abs() <= 0.5;
    assert!(near(space.left(), chip.right()), "the space starts where the chip ends");
    assert!(
        (f32::from(marked.left()) - f32::from(space.right())).abs() < 0.01,
        "marked {marked:?} right after the space {space:?}"
    );

    let at = |x: f32| point(chip.left() + chip.size.width * x, chip.center().y);
    let left = input.update_in(vcx, |i, window, cx| i.character_index_for_point(at(0.3), window, cx));
    let right = input.update_in(vcx, |i, window, cx| i.character_index_for_point(at(0.7), window, cx));
    assert_eq!((left, right), (Some(3), Some(8)), "a point on the chip lands on an edge");

    input.update_in(vcx, |i, window, cx| i.unmark_text(window, cx));
    assert_eq!(events(&view, vcx), [Change]);
    assert_eq!(chips(&view, vcx), [(3, 8)]);
    let ok = input.update(vcx, |i, cx| {
        i.set_tokens(
            TextContent::new("ab @c.rs か")
                .with_token(3..8, Token::new("@c.rs"))
                .expect("valid"),
            cx,
        )
    });
    assert_eq!(ok, Ok(()), "tokens can change again once committed");
}
