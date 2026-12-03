//! #254: Appearance cut four theme descriptions mid-word ("…midnight slate by ni") and put Mode below fourteen
//! theme cards, off-screen, while the section's subtitle names it. Mode comes first, and every description is drawn
//! as tall as its wrapped text.

use super::*;
use crate::ui::themes::FAMILIES;
use gpui::TestAppContext;

#[gpui::test]
fn mode_comes_first_and_every_theme_description_shows_in_full(cx: &mut TestAppContext) {
    cx.update(|cx| {
        init(cx);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Settings::new(None, AccountsConfig::default(), None, window, cx)
    });
    // The largest text size (18 pt over the 14 pt default): descriptions wrap to three lines there whatever the
    // fonts' metrics (the reporter's default size needed three on macOS's).
    cx.update(|window, _| window.set_rem_size(gpui::px(16. * 18. / 14.)));
    cx.simulate_resize(gpui::size(gpui::px(1940.), gpui::px(1290.)));
    view.update_in(cx, |v, window, _| {
        v.section = Section::Appearance;
        window.refresh();
    });
    cx.run_until_parked();

    let mode = cx
        .debug_bounds("appearance-display")
        .expect("the Display section (Mode first) is drawn");
    let first = cx
        .debug_bounds("theme-skyelab")
        .expect("the first theme card");
    assert!(
        mode.bottom() <= first.top(),
        "Mode {mode:?} sits below the theme cards {first:?}"
    );

    let mut cut = Vec::new();
    for f in &FAMILIES {
        let about = cx
            .debug_bounds(format!("theme-about-{}", f.key).leak())
            .unwrap_or_else(|| panic!("{}'s description is drawn", f.key));
        let size = cx.update(|window, _| crate::ui::META.to_pixels(window.rem_size()));
        // The wrapper, not shape_text: the shaped-line cache would answer with the drawn (maybe clamped) layout.
        let lines = cx.update(|window, cx| {
            let font = gpui::font(crate::ui::ActiveTheme::theme(&*cx).font_family.clone());
            let mut wrapper = window.text_system().line_wrapper(font, size);
            let text = [gpui::LineFragment::text(f.about)];
            wrapper
                .wrap_line(&text, about.size.width, gpui::IndentAdjustment::SameIndent)
                .count()
                + 1
        });
        // Its rows at a line height of at least 1.5.
        let need = size * 1.5 * lines as f32;
        if about.size.height + gpui::px(0.5) < need {
            cut.push(format!(
                "{}: {lines} lines in {:?}",
                f.key, about.size.height
            ));
        }
    }
    assert!(
        cut.is_empty(),
        "descriptions cut short:\n{}",
        cut.join("\n")
    );
}
