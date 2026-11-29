//! Own UI kit, stage 7d-1b (.agent/plans/2026-11-29-own-ui-kit-markdown-inline.md), criterion 5: with our markdown
//! drawing switched on, paragraphs laid out as an inline flow (inline code chips, images among text) keep what the
//! timeline does with them: links open through the allowlist, on a chip too, a linked image opens, a click on a chip
//! that is no link opens nothing, and find paints the marks the engine paints, across chips.

use super::claude_folded_turns_test::{One, one_view};
use super::thread_model::Item;
use gpui::{Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px};
use skyelab_core::Provider;
use std::path::Path;

#[cfg(target_os = "macos")]
const M: &str = "cmd";
#[cfg(not(target_os = "macos"))]
const M: &str = "ctrl";

/// An 10 x 40 px PNG.
const TALL: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAoAAAAoCAIAAABINPzXAAAAGUlEQVR42mPQqDiBBzGMSo9Kj0qPSg81aQColzKfFCZ4CQAAAABJRU5ErkJggg==";

fn view(cx: &mut TestAppContext, on: bool) -> (One, &mut VisualTestContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    cx.update(|_, cx| crate::ui::markdown::engine::draw_timeline(cx, !on));
    (one, cx)
}

fn show(one: &One, cx: &mut VisualTestContext, text: &str) {
    one.view.update(cx, |v, cx| {
        v.items = vec![Item::Text(text.into())].into();
        v.lists.reset(v.items.len());
        cx.notify();
    });
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

/// Ours drew the reply as an inline flow (`own-markdown` and `own-flow` inside the reply).
fn ours_flowed(cx: &mut VisualTestContext) -> bool {
    let reply = cx.debug_bounds("reply-text");
    ["own-markdown", "own-flow"].iter().all(
        |s| matches!((cx.debug_bounds(s), reply), (Some(b), Some(r)) if r.contains(&b.center())),
    )
}

/// Clicks `dx` px into the reply's first line and returns the URL that opened.
fn open_at(text: &str, dx: f32, cx: &mut TestAppContext) -> Option<String> {
    let (one, cx) = view(cx, true);
    show(&one, cx, text);
    assert!(ours_flowed(cx), "ours drew {text:?} as a flow");
    let b = cx.debug_bounds("reply-text").expect("a reply drawn");
    click(cx, b.origin + point(px(dx), px(8.)));
    cx.opened_url()
}

#[gpui::test]
fn a_link_before_a_chip_opens(cx: &mut TestAppContext) {
    let url = open_at(
        "[open the docs](https://example.com/docs) then `code`",
        10.,
        cx,
    );
    assert_eq!(url.as_deref(), Some("https://example.com/docs"));
}

#[gpui::test]
fn a_link_on_a_chip_opens(cx: &mut TestAppContext) {
    let url = open_at("[`code link`](https://example.com/c) and words", 10., cx);
    assert_eq!(url.as_deref(), Some("https://example.com/c"));
}

#[gpui::test]
fn a_script_link_on_a_chip_opens_nothing(cx: &mut TestAppContext) {
    assert_eq!(
        open_at("[`run it`](javascript:alert(1)) and `x`", 10., cx),
        None
    );
}

#[gpui::test]
fn a_chip_that_is_no_link_opens_nothing(cx: &mut TestAppContext) {
    let url = open_at(
        "`plain code` first, then [the docs](https://example.com/docs)",
        10.,
        cx,
    );
    assert_eq!(url, None);
}

#[gpui::test]
fn a_linked_image_opens(cx: &mut TestAppContext) {
    let url = open_at(
        &format!("[![tall]({TALL})](https://example.com/img) and words"),
        4.,
        cx,
    );
    assert_eq!(url.as_deref(), Some("https://example.com/img"));
}

/// A `data:` image among text loads and draws at its own size, after the chip before it.
#[gpui::test]
fn an_image_among_text_draws_at_its_size(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, true);
    show(
        &one,
        cx,
        &format!("a `chip` then ![tall]({TALL}) and words"),
    );
    assert!(ours_flowed(cx));
    let reply = cx.debug_bounds("reply-text").expect("a reply drawn");
    let image = cx.debug_bounds("own-image").expect("ours drew the image");
    assert_eq!(
        (image.size.width, image.size.height),
        (px(10.), px(40.)),
        "its own size"
    );
    assert!(
        image.origin.x > reply.origin.x + px(40.),
        "after the chip and words"
    );
}

fn find_quads(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, cx| {
        let warning = crate::ui::ActiveTheme::theme(cx).warning;
        let tints =
            [0.25, 0.6].map(|a| format!("{:?}", gpui::Background::from(warning.opacity(a))));
        window
            .painted_quads()
            .iter()
            .filter(|q| tints.contains(&format!("{:?}", q.background)))
            .map(|q| format!("{:?}", q.bounds))
            .collect::<Vec<_>>()
    })
}

/// Find "needle" paints the engine's marks: on a chip, in text after one, and in two pieces on a word that is half
/// chip, half text.
#[gpui::test]
fn find_marks_across_chips_paint_as_the_engine_does(cx: &mut TestAppContext) {
    let text = "a `needle` chip, a **needle** after `x`, and `nee`dle split\n\n- `needle`";
    let mut found = Vec::new();
    for on in [false, true] {
        let (one, cx) = view(cx, on);
        show(&one, cx, text);
        assert_eq!(ours_flowed(cx), on);
        one.view
            .update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
        cx.simulate_keystrokes(&format!("{M}-f"));
        cx.simulate_keystrokes("n e e d l e");
        cx.run_until_parked();
        let mut quads = find_quads(cx);
        quads.sort();
        found.push(quads);
    }
    assert!(
        found[0].len() >= 5,
        "the engine marks each match, the split one in two: {:?}",
        found[0]
    );
    super::markdown_draw_test::freeze("find marks", &found[0]);
    assert_eq!(found[1], found[0], "ours paints the same marks");
}
