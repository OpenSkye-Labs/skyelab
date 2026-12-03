//! The Changes tab's commit box parts that both its full and its clean-tree forms draw: the PR row and the last
//! publish's refusal and note.

use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::workspace::changes::ChangesView;
use gpui::{AnyElement, Context, div, prelude::*};

impl ChangesView {
    /// View PR once the thread has one (as the details card's menu does), else Pull request…, which opens the form.
    pub(in crate::workspace) fn pr_row(
        &self,
        pr_url: Option<String>,
        signed_in: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match pr_url {
            Some(url) => div()
                .debug_selector(|| "view-pr".into())
                .child(
                    Button::new("view-pr")
                        .small()
                        .outline()
                        .icon(crate::ui::SkyeIcon::ExternalLink)
                        .label("View PR")
                        .tooltip(url.clone())
                        .on_click(move |_, _, cx| {
                            if crate::workspace::thread_render::opens_in_browser(&url) {
                                cx.open_url(&url);
                            }
                        }),
                )
                .into_any_element(),
            None => self
                .github_button("pr-form-open", "Pull request…".into())
                .debug_selector(|| "pr-form-open".into())
                .ghost()
                .icon(crate::ui::SkyeIcon::GitPullRequest)
                .when(signed_in, |b| {
                    b.tooltip("Write a title and description, then open a pull request")
                })
                .on_click(cx.listener(|this, _, window, cx| {
                    this.pr_form = true;
                    this.pr_title.update(cx, |i, cx| i.focus(window, cx));
                    cx.notify();
                }))
                .into_any_element(),
        }
    }

    /// The last publish's refusal and its note.
    pub(in crate::workspace) fn publish_lines(
        &self,
        cx: &mut Context<Self>,
    ) -> impl Iterator<Item = AnyElement> + use<> {
        let theme = cx.theme();
        let error = self.publish_error.clone().map(|e| {
            div()
                .id("publish-error")
                .text_xs()
                .text_color(crate::ui::ink(theme, theme.danger))
                .child(e)
                .into_any_element()
        });
        let note = self.publish_note.clone().map(|n| {
            div()
                .id("publish-note")
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(n)
                .into_any_element()
        });
        error.into_iter().chain(note)
    }
}
