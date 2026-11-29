//! The one writer of gpui-component's theme, which that crate's widgets still in use read (inputs, menus, the dock,
//! the text view, the terminal and browser crates). It gets the same adjusted theme files as our loader, so both
//! resolve the same colors (`theme_match_test`), and our motion and caret blink. It goes with gpui-component.

use super::motion::{EASE_OUT_QUAD_POINTS, FADE, FADE_FAST, SPRING, Spring};
use gpui::App;
use gpui_component::theme::MotionTokens;
use gpui_component::{Theme, ThemeConfig, ThemeMode};
use serde_json::Value;
use std::rc::Rc;
use std::time::Duration;

/// Installs the adjusted `[light, dark]` theme objects and shows `dark` or light.
pub(super) fn write(themes: [Value; 2], dark: bool, cx: &mut App) {
    let [light, dark_theme] = themes.map(|t| {
        serde_json::from_value::<ThemeConfig>(t)
            .map_err(|e| tracing::error!("gpui-component can't read a theme: {e}"))
            .ok()
    });
    let (Some(light), Some(dark_theme)) = (light, dark_theme) else {
        return;
    };
    let theme = Theme::global_mut(cx);
    theme.light_theme = Rc::new(light);
    theme.dark_theme = Rc::new(dark_theme);
    theme.cursor_blink = cursor_blink(super::CURSOR_BLINK);
    theme.motion = motion_tokens();
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, None, cx);
    #[cfg(test)]
    cx.set_global(super::markdown::LastWriter::Bridge);
}

/// Our caret blink as gpui-component's policy, for its inputs still in use (the file preview's editor, the browser).
pub(super) fn cursor_blink(b: super::CursorBlink) -> gpui_component::input::CursorBlink {
    gpui_component::input::CursorBlink::blinking(b.phase).with_idle_timeout(b.idle)
}

/// gpui-component's motion tokens set to Rex's values, so its own pieces (dock tab bars, resize handles) move like
/// ours.
pub(super) fn motion_tokens() -> MotionTokens {
    let mut m = MotionTokens::default();
    m.duration_fast = FADE_FAST;
    m.duration_normal = FADE;
    m.duration_slow = Duration::from_millis(250);
    let [x1, y1, x2, y2] = EASE_OUT_QUAD_POINTS;
    let ease =
        gpui_base::Easing::cubic_bezier(x1, y1, x2, y2).expect("static ease-out quad is valid");
    m.easing_enter = ease.clone();
    m.easing_move = ease;
    m.spring_control = gpui_base_spring(SPRING);
    m.spring_move = gpui_base_spring(SPRING.with_epsilon(0.1));
    m
}

fn gpui_base_spring(s: Spring) -> gpui_base::Spring {
    gpui_base::Spring::new(s.response())
        .with_epsilon(s.epsilon())
        .with_travel(s.travel())
}
