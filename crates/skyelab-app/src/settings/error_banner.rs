//! The error banner every Settings section shows.

use super::widgets::DESC;
use super::*;
use crate::ui;
use crate::ui::SkyeIcon;
use crate::ui::{h_flex, v_flex};

impl Settings {
    /// The section's error: a short human sentence first; the full text (paths, causes) behind Details, with copy.
    pub(super) fn render_error(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let full = self.error.clone().or_else(|| self.threads_error.clone())?;
        let theme = cx.theme();
        let (danger, ink) = (theme.danger, ui::ink(theme, theme.danger));
        let short = super::widgets::short_error(&full);
        let open = self.error_open;
        let banner_label = format!("Error: {short}");
        Some(
            v_flex()
                .id("settings-error")
                .role(gpui::accesskit::Role::Alert)
                .aria_label(banner_label)
                .gap_2()
                .px_4()
                .py_3()
                .rounded(ui::RADIUS_LG)
                .bg(danger.opacity(0.08))
                .border_1()
                .border_color(danger.opacity(0.3))
                .child(
                    h_flex()
                        .gap_3()
                        .child(
                            crate::ui::Icon::new(SkyeIcon::CircleAlert)
                                .size_4()
                                .text_color(ink),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(ui::BODY)
                                .text_color(ink)
                                .child(short),
                        )
                        .child(
                            Button::new("settings-error-details")
                                .ghost()
                                .xsmall()
                                .accessibility_expanded(open)
                                .label(if open { "Hide details" } else { "Details" })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.error_open = !this.error_open;
                                    cx.notify();
                                })),
                        ),
                )
                .when(open, |d| {
                    let copy = full.clone();
                    d.child(
                        h_flex()
                            .items_start()
                            .gap_2()
                            .pl_7()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_size(DESC)
                                    .text_color(theme.muted_foreground)
                                    .child(full),
                            )
                            .child(
                                Button::new("settings-error-copy")
                                    .ghost()
                                    .xsmall()
                                    .icon(SkyeIcon::Copy)
                                    .tooltip("Copy")
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                            copy.clone(),
                                        ))
                                    }),
                            ),
                    )
                })
                .into_any_element(),
        )
    }
}
