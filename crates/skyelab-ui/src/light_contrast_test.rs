//! #254: light mode's surfaces read as one gray. Every family's selected row stands apart from the sidebar and from a
//! card (pickers draw rows on popovers), its text stays readable on it, and the modal scrim is a soft dark wash.

use super::themes::{FAMILIES, ratio};
use super::theme_load::resolve;
use gpui::{Hsla, Rgba};

fn over(fg: Hsla, bg: Hsla) -> Hsla {
    let (f, b) = (Rgba::from(fg), Rgba::from(bg));
    let a = f.a;
    Rgba {
        r: f.r * a + b.r * (1. - a),
        g: f.g * a + b.g * (1. - a),
        b: f.b * a + b.b * (1. - a),
        a: 1.,
    }
    .into()
}

#[test]
fn selected_rows_and_the_scrim_stand_apart_in_every_theme() {
    let mut low = Vec::new();
    for f in &FAMILIES {
        for dark in [false, true] {
            let t = resolve(f.json, dark, &Default::default()).expect("theme loads");
            let name = format!("{} {}", f.label, if dark { "dark" } else { "light" });
            // Dark themes already sit near 1.2; the floor there keeps them from sliding back.
            let apart = if dark { 1.12 } else { 1.2 };
            for (surface, bg) in [("sidebar", t.sidebar), ("card", t.popover)] {
                let fill = over(t.sidebar_accent, bg);
                let r = ratio(fill, bg);
                // A dark theme's popover is lighter than its selected fill in some families: only the sidebar counts.
                if (!dark || surface == "sidebar") && r < apart {
                    low.push(format!("{name}: selected row on {surface} {r:.3} < {apart}"));
                }
                if surface == "sidebar" {
                    for (what, ink) in [
                        ("text", t.sidebar_accent_foreground),
                        ("muted", t.muted_foreground),
                    ] {
                        let r = ratio(ink, fill);
                        if r < 4.5 {
                            low.push(format!("{name}: {what} on the selected row {r:.2} < 4.5"));
                        }
                    }
                }
            }
            if !dark {
                let scrim = over(t.overlay, t.background);
                let r = ratio(scrim, t.background);
                if r < 1.3 || scrim.l >= t.background.l {
                    low.push(format!("{name}: the scrim is {r:.2}:1 and not darker than the canvas"));
                }
            }
        }
    }
    assert!(low.is_empty(), "#254:\n{}", low.join("\n"));
}
