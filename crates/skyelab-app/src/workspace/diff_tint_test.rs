//! #254: light mode's added lines had "an almost invisible green wash" (Nord's 1.10:1 on its canvas). Added and removed
//! rows keep at least 1.15:1 against the canvas in every theme and mode.

use super::diff_view::colors;
use crate::ui::{theme_load, themes};
use gpui::{Hsla, Rgba};
use super::changes_model::LineKind;

fn over(fg: Hsla, bg: Hsla) -> Hsla {
    let (f, b) = (Rgba::from(fg), Rgba::from(bg));
    Rgba {
        r: f.r * f.a + b.r * (1. - f.a),
        g: f.g * f.a + b.g * (1. - f.a),
        b: f.b * f.a + b.b * (1. - f.a),
        a: 1.,
    }
    .into()
}

#[test]
fn diff_rows_are_tinted_in_every_theme() {
    let mut low = Vec::new();
    for f in &themes::FAMILIES {
        for dark in [false, true] {
            let t = theme_load::resolve(f.json, dark, &Default::default()).expect("theme loads");
            for kind in [LineKind::Added, LineKind::Removed] {
                let (row, gutter, _) = colors(kind, &t).expect("a changed line is tinted");
                let (r, g) = (
                    themes::ratio(over(row, t.background), t.background),
                    themes::ratio(over(gutter, t.background), t.background),
                );
                if r < 1.15 || g <= r {
                    low.push(format!("{} dark {dark} {kind:?}: row {r:.3}, gutter {g:.3}", f.key));
                }
            }
        }
    }
    assert!(low.is_empty(), "#254:\n{}", low.join("\n"));
}
