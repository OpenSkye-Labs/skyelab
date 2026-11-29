//! Stage 8i: the palette's fallback brights, read from our kit's theme.

use gpui::Hsla;
use skyelab_ui::{Theme, theme_load, themes::FAMILIES};

use super::Palette;

fn theme(dark: bool) -> Theme {
    theme_load::resolve(FAMILIES[0].json, dark, &Default::default())
        .expect("the default theme loads")
}

/// Without the family's ANSI list, the bright colors are each base color at 80% over the background, as
/// gpui-component's `red_light` and the rest are (`skyelab-ui`'s `terminal_brights_parity_test` checks that rule against theirs per family).
#[test]
fn the_fallback_brights_are_the_base_colors_over_the_background() {
    for dark in [false, true] {
        let t = theme(dark);
        let p = Palette::new(&t, None);
        let light = |c: Hsla| t.background.blend(c.opacity(0.8));
        let base = [t.red, t.green, t.yellow, t.blue, t.magenta, t.cyan];
        for (i, c) in base.into_iter().enumerate() {
            assert_eq!(p.ansi[1 + i], c, "normal {i}");
            assert_eq!(p.ansi[9 + i], light(c), "bright {i}");
        }
        assert_eq!(p.ansi[8], t.muted_foreground);
        assert_eq!((p.foreground, p.background), (t.foreground, t.background));
    }
}
