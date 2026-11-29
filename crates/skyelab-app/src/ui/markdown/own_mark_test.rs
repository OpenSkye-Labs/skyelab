//! Own UI kit, stage 7d-1b (.agent/plans/2026-11-29-own-ui-kit-markdown-inline.md), criterion 3: a `<mark>`'s
//! colors, as the engine reads them: the `color` attribute, else `style`'s `background-color`, else the default
//! yellow; CSS hex or four names; the text turns black or white for contrast, and a clear mark keeps the text color.

use super::own::mark_colors;
use gpui::{Hsla, rgb};
use skyelab_core::markdown::Highlight;

fn mark(color: Option<&str>, style: Option<&str>) -> Highlight {
    Highlight {
        color: color.map(str::to_owned),
        style: style.map(str::to_owned),
    }
}

fn hex(n: u32) -> Hsla {
    rgb(n).into()
}

#[test]
fn the_color_attribute_wins_then_the_style_then_yellow() {
    let page = hex(0xffffff);
    assert_eq!(mark_colors(&mark(None, None), page).0, hex(0xfef08a));
    assert_eq!(
        mark_colors(&mark(Some("#93c5fd"), None), page).0,
        hex(0x93c5fd)
    );
    assert_eq!(
        mark_colors(&mark(Some(" BLUE "), None), page).0,
        hex(0x3b82f6)
    );
    assert_eq!(
        mark_colors(
            &mark(None, Some("color: red; Background-Color: yellow")),
            page
        )
        .0,
        hex(0xfacc15)
    );
    assert_eq!(
        mark_colors(&mark(Some("nope"), Some("background-color: black")), page).0,
        hex(0x000000),
        "an unknown color falls through to the style"
    );
    assert_eq!(
        mark_colors(&mark(Some("red"), None), page).0,
        hex(0xfef08a),
        "only four names"
    );
    assert_eq!(
        mark_colors(&mark(Some("white"), None), page).0,
        hex(0xffffff)
    );
}

#[test]
fn the_text_takes_the_color_that_reads_on_the_mark() {
    let (light, dark) = (hex(0xffffff), hex(0x0a0a0a));
    assert_eq!(mark_colors(&mark(None, None), dark).1, Some(gpui::black()));
    assert_eq!(
        mark_colors(&mark(Some("blue"), None), light).1,
        Some(gpui::black())
    );
    assert_eq!(
        mark_colors(&mark(Some("black"), None), light).1,
        Some(gpui::white())
    );
    assert_eq!(
        mark_colors(&mark(Some("#000000"), None), dark).1,
        Some(gpui::white())
    );
    // A mid gray just past the even-contrast point (L = 0.188, (L + 0.05)^2 = 0.0566 > 0.0525) takes black.
    assert_eq!(
        mark_colors(&mark(Some("#787878"), None), light).1,
        Some(gpui::black())
    );
    assert_eq!(
        mark_colors(&mark(Some("#6e6e6e"), None), light).1,
        Some(gpui::white()),
        "and just short of it, white"
    );
    // A translucent mark is read over the page it sits on.
    assert_eq!(
        mark_colors(&mark(Some("#00000020"), None), light).1,
        Some(gpui::black())
    );
    assert_eq!(
        mark_colors(&mark(Some("#ffffff20"), None), dark).1,
        Some(gpui::white())
    );
    let (clear, text) = mark_colors(&mark(Some("#0000"), None), light);
    assert_eq!(clear.a, 0.);
    assert_eq!(text, None, "a clear mark keeps the text's own color");
}
