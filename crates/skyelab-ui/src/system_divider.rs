//! A timeline's lifecycle line (T3's TimelineSystemDivider): a hairline either side of a small centered pill that
//! names what happened ("New session", "Context compacted 27k → 1.2k tokens"), with an optional icon and action.

use crate::{ActiveTheme as _, Icon, SkyeIcon, TestSupportExt as _, h_flex};
use gpui::{
    AnyElement, App, ElementId, IntoElement, RenderOnce, SharedString, Window, div, prelude::*,
};

#[derive(IntoElement)]
pub struct SystemDivider {
    id: ElementId,
    label: SharedString,
    icon: Option<SkyeIcon>,
    action: Option<AnyElement>,
}

impl SystemDivider {
    /// `id` names the words' accessibility node: unique per row, as two rows may say the same thing.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            action: None,
        }
    }

    pub fn icon(mut self, icon: SkyeIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A control after the pill's words (Retry), behind a "·".
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl RenderOnce for SystemDivider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let rule = || div().flex_1().h_px().bg(theme.border.opacity(0.7));
        h_flex()
            .w_full()
            .gap_2()
            .py_2()
            .text_size(crate::MICRO)
            .text_color(theme.muted_foreground)
            .child(rule())
            .child(
                h_flex()
                    .min_w_0()
                    .gap_1p5()
                    .px_2()
                    .py_1()
                    .rounded_full()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .children(self.icon.map(|i| Icon::new(i).size_3()))
                    // Read as a label; the action beside it stays its own control.
                    .child(
                        div()
                            .id(self.id)
                            .test_support()
                            .role(gpui::accesskit::Role::Label)
                            .aria_label(self.label.clone())
                            .min_w_0()
                            .truncate()
                            .child(self.label),
                    )
                    .children(self.action.map(|a| {
                        h_flex()
                            .gap_1p5()
                            .child(div().opacity(0.7).child("·"))
                            .child(a)
                    })),
            )
            .child(rule())
    }
}
