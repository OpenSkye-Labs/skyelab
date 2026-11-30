//! Settings → Privacy: the opt-in analytics switch, with what is sent and what never is.

use super::Settings;
use super::widgets::{section, setting};
use crate::ui::Switch;
use gpui::{AnyElement, Context, prelude::*};

impl Settings {
    pub(super) fn render_privacy(&self, cx: &mut Context<Self>) -> AnyElement {
        section(
            "Usage data",
            "Off unless you turn it on. Agents you run get DO_NOT_TRACK=1 either way.",
            [setting(
                true,
                "Share usage data",
                crate::analytics::WHAT_IS_SENT,
                Switch::new("privacy-analytics")
                    .checked(crate::analytics::consent_on(cx))
                    .accessibility_label("Share usage data")
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        let save = crate::analytics::set_consent(*on, cx);
                        this.report(save, "the usage data setting", cx);
                        cx.notify();
                    })),
                cx,
            )],
            cx,
        )
        .into_any_element()
    }
}
