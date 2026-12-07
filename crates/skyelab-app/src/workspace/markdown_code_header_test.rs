//! #333: a code block draws T3's header: the fence's file name (else its language, else "text"), a Wrap lines toggle
//! and the app's Copy button. Off, a long line keeps one row and the block scrolls sideways, with T3's edge fade.

use super::markdown_draw_test::{frame, show, window};
use gpui::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext, px};

const LONG: &str = "```rust src/main.rs\nfn main() { println!(\"a line far wider than the narrow reply it sits in, so it wraps\"); }\n```\n";

/// The Wrap lines toggle: its bounds and whether it reads as on.
fn wrap_toggle(cx: &mut VisualTestContext) -> (Bounds<Pixels>, Option<bool>) {
    frame(cx);
    cx.update(|window, _| {
        let s = crate::ui::test_support::snapshots(window)
            .into_iter()
            .find(|s| s.label() == Some("Wrap lines") && s.visible())
            .expect("NO_WRAP_TOGGLE: the code block has no Wrap lines button");
        assert_eq!(s.role(), Some(gpui::accesskit::Role::Button));
        (s.bounds(), s.checked())
    })
}

#[gpui::test]
fn the_header_names_the_file_else_the_language_else_text(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, LONG, false, 640.);
    for (src, label) in [
        (LONG, "src/main.rs"),
        ("```py\nprint(1)\n```\n", "py"),
        ("```ts title=\"app/page.tsx\"\nx\n```\n", "app/page.tsx"),
        ("words\n\n    indented code\n", "text"),
    ] {
        show(&view, src, cx);
        assert!(
            cx.debug_bounds(format!("code-label {label}").leak()).is_some(),
            "NO_LABEL: {src:?} draws no {label:?} header label"
        );
        assert!(cx.debug_bounds("code-copy").is_some(), "Copy stays on the block: {src:?}");
        wrap_toggle(cx);
    }
}

#[gpui::test]
fn wrap_lines_off_keeps_a_long_line_on_one_row_and_scrolls(cx: &mut TestAppContext) {
    let (_view, cx) = window(cx, LONG, false, 320.);
    let body = |cx: &mut VisualTestContext| cx.debug_bounds("code-body").expect("the code body");
    let (toggle, on) = wrap_toggle(cx);
    assert_eq!(on, Some(true), "wrapped by default, as T3");
    let wrapped = body(cx);
    assert!(cx.debug_bounds("code-fade-right").is_none(), "a wrapped block hides nothing");

    cx.simulate_click(toggle.center(), Modifiers::none());
    let (toggle, on) = wrap_toggle(cx);
    assert_eq!(on, Some(false), "the toggle reads off");
    frame(cx);
    let one_row = body(cx);
    assert!(
        one_row.size.height < wrapped.size.height,
        "NOT_UNWRAPPED: off, the line still wraps ({one_row:?} vs {wrapped:?})"
    );
    // The fades read the last layout's scroll: one more frame settles them.
    frame(cx);
    let fade = cx
        .debug_bounds("code-fade-right")
        .expect("NO_CUE: the cut-off line's edge draws no fade");
    assert!(one_row.size.width > px(320.), "the line runs past the reply: {one_row:?}");
    assert!(fade.right() <= px(320.), "the block stays in the reply, its edge faded: {fade:?}");

    cx.simulate_click(toggle.center(), Modifiers::none());
    let (_, on) = wrap_toggle(cx);
    assert_eq!(on, Some(true));
    frame(cx);
    assert_eq!(body(cx).size.height, wrapped.size.height, "on again, it wraps as before");
}

#[gpui::test]
fn a_fence_and_an_html_pre_keep_their_own_wrap_toggle(cx: &mut TestAppContext) {
    // The fence is keyed by its span start (0); the span-less `<pre>` by its place among siblings (also 0 once nested).
    let src = format!("{LONG}\n<pre>a second block, wide enough to wrap in the narrow reply it sits in as well</pre>\n");
    let (_view, cx) = window(cx, &src, false, 320.);
    let toggles = |cx: &mut VisualTestContext| {
        frame(cx);
        cx.update(|window, _| {
            crate::ui::test_support::snapshots(window)
                .into_iter()
                .filter(|s| s.label() == Some("Wrap lines") && s.visible())
                .map(|s| (s.bounds(), s.checked()))
                .collect::<Vec<_>>()
        })
    };
    let before = toggles(cx);
    assert_eq!(before.len(), 2, "both blocks draw a toggle: {before:?}");
    cx.simulate_click(before[0].0.center(), Modifiers::none());
    let after = toggles(cx);
    assert_eq!(after[0].1, Some(false), "the clicked block turns off");
    assert_eq!(after[1].1, Some(true), "SHARED_TOGGLE: the other block turned off too");
}
