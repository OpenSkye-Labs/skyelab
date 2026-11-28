//! Own UI kit, stage 7b (.agent/plans/2026-11-29-own-ui-kit-markdown-skin.md), criteria 10 and 11: our skin installs
//! the whole of the markdown defaults (style, code highlighter, inherited text color) by itself, it is what the
//! app has installed after every theme change, and it owns the stream fade timing.

use crate::ui::markdown;
use crate::ui::themes;
use gpui::TestAppContext;
use gpui_base::Easing;
use skyelab_core::{AppearanceSettings, ColorMode};
use std::time::Duration;

type Defaults = gpui_base::TextViewDefaults;

#[gpui::test]
fn install_alone_sets_the_highlighter_and_inherited_text_color(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Defaults::new().install(cx);
        markdown::install(cx);
        let d = Defaults::global(cx);
        assert!(d.has_code_block_highlighter(), "code blocks get our colors");
        assert!(
            d.inherit_text_color(),
            "text follows its container's color, as today"
        );
    });
}

#[gpui::test]
fn every_theme_change_ends_with_our_skin(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::ui::install_theme(cx).expect("the bundled themes parse");
        assert!(markdown::skin_installed_last(cx), "at start");
        for (theme, mode) in [
            ("skyelab", ColorMode::Dark),
            ("nord", ColorMode::Light),
            ("nord", ColorMode::Dark),
        ] {
            let s = AppearanceSettings {
                mode,
                theme: theme.into(),
                ..Default::default()
            };
            themes::set(s, cx).detach();
            assert!(
                markdown::skin_installed_last(cx),
                "after switching to {theme} {mode:?}, gpui-component's bridge wrote before us"
            );
        }
    });
}

#[test]
fn live_replies_fade_in_with_our_timing_and_finished_ones_do_not() {
    let live = markdown::stream_fade(true);
    assert_eq!(live.stream_fade(), Duration::from_millis(280));
    assert_eq!(live.stream_fade_stagger(), Duration::from_millis(10));
    assert!(matches!(live.stream_fade_easing(), Easing::EaseOut));
    let done = markdown::stream_fade(false);
    assert_eq!(done.stream_fade(), Duration::ZERO);
    assert_eq!(done.stream_fade_stagger(), Duration::ZERO);
}
