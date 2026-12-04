//! The right end of the composer footer: the context meter, the changes button and the branch.

use super::thread::ThreadView;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::{Icon, h_flex};
use gpui::{Context, Pixels, div, prelude::*, px};

/// The narrowest the branch gets: the end of its name, which tells `prefix/one` from `prefix/two` (#78, #83). Its
/// floor is measured from its last six letters (#238); never under this.
pub(super) const BRANCH_FLOOR: Pixels = px(60.);

impl ThreadView {
    /// The footer's git state; `measuring` for a copy laid out alone to size its slot, `floor` for the narrowest
    /// it gets (the branch at its floor, the rest whole), and `word` for the meter's "context" and the Changes
    /// button's "changed" (#236: they go before the account is cut).
    pub(super) fn render_footer_end(
        &self,
        measuring: bool,
        floor: bool,
        word: bool,
        branch_floor: Pixels,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let side = self.is_side_chat();
        let picks = self.footer_picks();
        // Another machine's sent thread (1.14): its branch chip switches there, as T3's branch toolbar does.
        let target = self.remote_picker_target(cx);
        let remote_picks = target.is_some();
        let theme = cx.theme();
        let footer = &self.composer.footer;
        let view = cx.entity_id();
        h_flex()
            .min_w_0()
            .gap_x_2()
            .children(self.context_meter().map(|m| {
                let color = super::thread::context_meter::meter_color(&m, theme);
                let tip = m.tooltip();
                let key = format!(
                    "footer-context-text-{}{view}",
                    if measuring { "measure-" } else { "" }
                );
                h_flex()
                    .id("footer-context")
                    .debug_selector(|| "footer-context".into())
                    .test_support()
                    .role(gpui::accesskit::Role::Label)
                    .aria_label(m.text())
                    .flex_shrink_0()
                    .gap_1()
                    .text_color(color)
                    .child(crate::workspace::shown_text::label(
                        key,
                        if word { m.text() } else { m.short() },
                    ))
                    .when(word && m.near_full(), |el| el.child("· /compact"))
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
                let label = match (word, n) {
                    (true, _) => Some(shown.clone()),
                    (false, 0) => None,
                    (false, n) => Some(n.to_string()),
                };
                Button::new("footer-changes")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(SkyeIcon::FileDiff))
                    .accessibility_label(format!("Open Changes ({shown})"))
                    .when_some(label, |b, l| b.label(l))
                    .tooltip("Open Changes")
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.emit(super::thread::ThreadViewEvent::OpenChangesFocused)
                    }))
            }))
            .when(floor && !side && footer.branch.is_some(), |el| {
                el.child(div().w(branch_floor).flex_shrink_0())
            })
            .children(
                footer
                    .branch
                    .clone()
                    .filter(|_| ((picks && self.remote.is_none()) || remote_picks) && !floor)
                    .map(|b| {
                        // Before the first send the branch is picked here (#126), in a popover on the chip (#142).
                        let (open, shown) =
                            (self.branch_picker.clone(), self.branch_picker.clone());
                        // A new worktree's start, as the details card says it: "From <base>" (T3's base picker).
                        let base = self.is_draft() && self.wt.use_worktree;
                        let (b, tip) = match base {
                            true => {
                                let from = self.branch_picker.read(cx).base.clone();
                                (
                                    format!("From {}", from.as_deref().unwrap_or(&b)).into(),
                                    "Pick the branch the new worktree starts from",
                                )
                            }
                            false => (b, "Switch or create a branch"),
                        };
                        Button::new("footer-branch-pick")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(SkyeIcon::GitBranch))
                            .label(b.clone())
                            .dropdown_caret(true)
                            .accessibility_label(format!("Branch: {b}"))
                            .tooltip(tip)
                            .disabled(self.read_only)
                            .min_w_0()
                            .dropdown_popover(gpui::Anchor::BottomRight, move |_, _| shown.clone())
                            .on_open_change(move |is_open, window, cx| {
                                open.update(cx, |p, cx| match is_open {
                                    true => {
                                        // Another machine's: where it reads now (a draft's checkout pick moves it).
                                        if target.is_some() {
                                            p.remote = target.clone();
                                        }
                                        p.open_anchored(window, cx)
                                    }
                                    false => p.popover_closed(cx),
                                })
                            })
                            .into_any_element()
                    }),
            )
            .children(
                footer
                    .branch
                    .clone()
                    // Another machine's draft, worktree thread or older machine: its branch is only shown.
                    .filter(|_| {
                        (!picks || self.remote.is_some()) && !remote_picks && !side && !floor
                    })
                    .map(|b| {
                        // The thread's own branch (its sidebar row's: the worktree's, else the recorded one), when the
                        // folder has another checked out now (#261). Both are already read: no git call here.
                        let ran_on = self
                            .thread
                            .as_ref()
                            .and_then(|t| t.worktree_branch.as_deref().or(t.branch.as_deref()))
                            .filter(|own| *own != b.as_ref())
                            .map(str::to_owned);
                        let (tip, name) = match &ran_on {
                            Some(own) => (
                                format!("Checked out: {b}. This thread ran on {own}").into(),
                                format!("Branch: {b}, thread ran on {own}"),
                            ),
                            None => (b.clone(), format!("Branch: {b}")),
                        };
                        let warn = crate::ui::ink(theme, theme.warning);
                        h_flex()
                            .id("footer-branch")
                            .tooltip(move |window, cx| {
                                crate::ui::Tooltip::new(tip.clone()).build(window, cx)
                            })
                            .test_support()
                            .role(gpui::accesskit::Role::Label)
                            .aria_label(name)
                            .when(ran_on.is_some(), |d| d.text_color(warn))
                            // Keeps the end of its name in a full footer, like the machine chip (#83).
                            .min_w(branch_floor)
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
