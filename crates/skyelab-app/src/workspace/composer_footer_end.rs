//! The right end of the composer footer: the context meter, the changes button and the branch.

use super::thread::ThreadView;
use super::thread_worktree::OpenChanges;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::{Icon, h_flex};
use gpui::{Context, Pixels, div, prelude::*, px};

/// The narrowest the branch gets: the end of its name, which tells `prefix/one` from `prefix/two` (#78, #83).
const BRANCH_FLOOR: Pixels = px(60.);

impl ThreadView {
    /// The footer's git state; `measuring` for a copy laid out alone to size its slot, and `floor` for the narrowest
    /// it gets: the branch at its 60 px floor, the rest whole.
    pub(super) fn render_footer_end(
        &self,
        picks: bool,
        side: bool,
        measuring: bool,
        floor: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = cx.theme();
        let footer = &self.composer.footer;
        let view = cx.entity_id();
        h_flex()
            .min_w_0()
            .gap_x_2()
            .children(self.context_meter().map(|m| {
                let color = super::thread::context_meter::meter_color(&m, theme);
                let tip = m.tooltip();
                h_flex()
                    .id("footer-context")
                    .debug_selector(|| "footer-context".into())
                    .flex_shrink_0()
                    .gap_1()
                    .text_color(color)
                    .child(m.text())
                    .when(m.near_full(), |el| el.child("· /compact"))
                    .tooltip(move |window, cx| {
                        crate::ui::Tooltip::new(tip.clone()).build(window, cx)
                    })
            }))
            .children(footer.changes.filter(|_| !side).map(|n| {
                let shown = if n == 0 {
                    "No changes".to_owned()
                } else {
                    format!("{n} changed")
                };
                Button::new("footer-changes")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(SkyeIcon::FileDiff))
                    .accessibility_label(format!("Open Changes ({shown})"))
                    .label(shown)
                    .tooltip("Open Changes")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_changes(&OpenChanges, window, cx)
                    }))
            }))
            .when(floor && !side && footer.branch.is_some(), |el| {
                el.child(div().w(BRANCH_FLOOR).flex_shrink_0())
            })
            .children(footer.branch.clone().filter(|_| picks && !floor).map(|b| {
                // Before the first send the branch is picked here (#126), in a popover on the chip (#142).
                let (open, shown) = (self.branch_picker.clone(), self.branch_picker.clone());
                Button::new("footer-branch-pick")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(SkyeIcon::GitBranch))
                    .label(b.clone())
                    .dropdown_caret(true)
                    .accessibility_label(format!("Branch: {b}"))
                    .tooltip("Switch or create a branch")
                    .disabled(self.read_only)
                    .min_w_0()
                    .dropdown_popover(gpui::Anchor::BottomRight, move |_, _| shown.clone())
                    .on_open_change(move |is_open, window, cx| {
                        open.update(cx, |p, cx| match is_open {
                            true => p.open_anchored(window, cx),
                            false => p.popover_closed(cx),
                        })
                    })
                    .into_any_element()
            }))
            .children(
                footer
                    .branch
                    .clone()
                    .filter(|_| !picks && !side && !floor)
                    .map(|b| {
                        let tip = b.clone();
                        h_flex()
                            .id("footer-branch")
                            .tooltip(move |window, cx| {
                                crate::ui::Tooltip::new(tip.clone()).build(window, cx)
                            })
                            .test_support()
                            .role(gpui::accesskit::Role::Label)
                            .aria_label(format!("Branch: {b}"))
                            // Keeps the end of its name in a full footer, like the machine chip (#83).
                            .min_w(BRANCH_FLOOR)
                            .gap_1p5()
                            .child(Icon::new(SkyeIcon::GitBranch).size_3())
                            .child(
                                crate::workspace::shown_text::label(
                                    // The measured copy keeps out of the drawn label's record.
                                    format!(
                                        "footer-branch-{}{view}",
                                        if measuring { "measure-" } else { "" }
                                    ),
                                    b,
                                )
                                .min_w_0()
                                // The end of a branch name is what tells `prefix/one` from `prefix/two` (#78).
                                .text_ellipsis_start(),
                            )
                    }),
            )
    }
}
