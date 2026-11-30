//! The loading spinner. It turns as a scene animation: the window moves the painted glyph on each present, so no view
//! renders again while it spins. Under reduce motion GPUI draws it still and asks for no frames.

use super::{Icon, SkyeIcon};
use gpui::{
    AbsoluteLength, App, Easing, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Styled as _, TimedTransformation, Transformation, Window, div,
    prelude::FluentBuilder as _, px,
};
use std::time::Duration;

pub(super) const GLYPH: SkyeIcon = SkyeIcon::Loader;
const TURN: Duration = Duration::from_millis(800);

#[derive(IntoElement)]
pub struct Spinner {
    icon: SkyeIcon,
    size: AbsoluteLength,
    color: Option<Hsla>,
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

impl Spinner {
    pub fn new() -> Self {
        Self {
            icon: GLYPH,
            size: px(16.).into(),
            color: None,
        }
    }

    /// The glyph that turns, in place of the loader (the sidebar's Working badge turns its loader circle).
    pub fn icon(mut self, icon: SkyeIcon) -> Self {
        self.icon = icon;
        self
    }

    pub fn size(mut self, size: impl Into<AbsoluteLength>) -> Self {
        self.size = size.into();
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    fn glyph(&self) -> Icon {
        Icon::new(self.icon).size(self.size).timed(
            TimedTransformation::rotation(TURN, Transformation::default())
                .with_rotation_easing(Easing::EaseInOut),
        )
    }
}

impl RenderOnce for Spinner {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let color = self.color;
        div()
            .debug_selector(|| "spinner".into())
            .child(self.glyph().when_some(color, |icon, c| icon.text_color(c)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_glyph_turns() {
        let timed = Spinner::new()
            .icon(SkyeIcon::LoaderCircle)
            .glyph()
            .timed_transformation()
            .expect("a spinner's glyph is timed");
        assert_ne!(
            timed,
            <TimedTransformation as From<Transformation>>::from(Transformation::default()),
            "a still glyph is not a spinner"
        );
    }
}
