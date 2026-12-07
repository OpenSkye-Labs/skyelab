//! A new thread's empty page, T3's draft hero: "What should we build in <project>?" and "or start without a project".

use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::TestSupportExt as _;
use crate::ui::{h_flex, v_flex};
use crate::workspace::scratch;
use crate::workspace::thread::ThreadView;
use gpui::{AnyElement, FontWeight, div, prelude::*};

impl ThreadView {
    /// The hero over an unsent thread's empty timeline. "or start without a project" opens the scratch thread's
    /// account picker; a scratch thread or another machine's draft has nothing to start instead.
    pub(super) fn render_new_thread_hero(&self, cx: &gpui::App) -> AnyElement {
        let theme = cx.theme();
        let project = self.project_name.clone();
        let scratch = scratch::is_scratch_name(&project);
        let title = match scratch {
            true => "What should we build?".to_owned(),
            false => format!("What should we build in {project}?"),
        };
        let heading = h_flex()
            .id("new-thread-hero")
            .test_support()
            .role(gpui::accesskit::Role::Heading)
            .aria_label(title.clone())
            .flex_wrap()
            .justify_center()
            .text_size(ui::HERO)
            .text_color(theme.foreground)
            .map(|h| match scratch {
                true => h.child(title),
                false => h
                    .child("What should we build in\u{a0}")
                    .child(div().font_weight(FontWeight::MEDIUM).child(project))
                    .child("?"),
            });
        v_flex()
            .items_center()
            .gap_3()
            .max_w(ui::CHAT_MAX_W)
            .child(heading)
            .when(!scratch && self.remote.is_none(), |el| {
                el.child(
                    Button::new("start-without-project")
                        .ghost()
                        .small()
                        .label("or start without a project")
                        .tooltip("A scratch thread: pick the account, no project folder")
                        .on_click(|_, window, cx| {
                            crate::workspace::dispatch(
                                Box::new(scratch::NewScratchThread),
                                window,
                                cx,
                            )
                        }),
                )
            })
            .into_any_element()
    }
}
