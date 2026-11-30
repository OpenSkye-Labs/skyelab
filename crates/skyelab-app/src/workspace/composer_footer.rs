//! Under and above the composer card: the queue of waiting messages and the footer strip.

use super::thread::ThreadView;
use super::thread_worktree::{OpenChanges, ToggleWorktree};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

/// The machine the thread runs on, as a chip that opens the machine menu (T3's environment selector).
pub(in crate::workspace) fn machine_chip(
    name: SharedString,
    icon: SkyeIcon,
    hover: gpui::Hsla,
) -> gpui::Stateful<gpui::Div> {
    let tip: SharedString = format!("Runs on {name}. Click to switch machine").into();
    h_flex()
        .id("composer-machine")
        .role(gpui::accesskit::Role::Button)
        .aria_label(format!("Switch machine ({name})"))
        // A narrow footer (a side chat) cuts the name rather than draw over its neighbours (#83).
        .min_w_0()
        .gap_1p5()
        .px_1p5()
        .py_0p5()
        .rounded(ui::RADIUS)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .tooltip(move |window, cx| crate::ui::Tooltip::new(tip.clone()).build(window, cx))
        .on_click(|e, window, cx| {
            crate::workspace::dispatch(
                Box::new(crate::workspace::env_picker::ShowEnvironments::at(
                    e.position(),
                )),
                window,
                cx,
            )
        })
        .child(Icon::new(icon).size_3().flex_shrink_0())
        .child(div().min_w(px(28.)).truncate().child(name))
        .child(Icon::new(SkyeIcon::ChevronsUpDown).size_3().flex_shrink_0())
}

impl ThreadView {
    /// Messages waiting for the running turn: dashed, unfilled bubbles (a turn not sent yet), each with Steer and Remove.
    pub(in crate::workspace) fn render_queue(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.composer.queue.is_empty() {
            return None;
        }
        let can_steer =
            self.composer_account().map(|a| a.provider) != Some(skyelab_core::Provider::Cursor);
        let theme = cx.theme();
        Some(
            v_flex()
                .w_full()
                .items_end()
                .gap_2()
                .pb_2()
                .children(self.composer.queue.iter().map(|q| {
                    let id = q.id;
                    let shown = super::composer_state::shown_prompt(&q.text, &q.attachments);
                    v_flex()
                        .items_end()
                        .gap_1()
                        .max_w(gpui::relative(0.8))
                        .child(
                            div()
                                .px_3()
                                .py_2()
                                .rounded(ui::RADIUS_XL)
                                .border_1()
                                .border_dashed()
                                .border_color(theme.muted_foreground.opacity(0.4))
                                .text_size(ui::BODY)
                                .text_color(theme.muted_foreground)
                                .line_clamp(3)
                                .child(shown),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .text_size(ui::META)
                                .text_color(theme.muted_foreground)
                                .child(Icon::new(SkyeIcon::Clock).size_3())
                                .child("Sends when the agent finishes")
                                .when(can_steer, |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!("steer-{id}")))
                                            .ghost()
                                            .xsmall()
                                            .label("Steer")
                                            .tooltip(format!(
                                                "Send into the current turn now ({})",
                                                ui::keys("⌘⇧↩")
                                            ))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.steer_queued(id, window, cx)
                                            })),
                                    )
                                })
                                .child(
                                    Button::new(SharedString::from(format!("unqueue-{id}")))
                                        .ghost()
                                        .xsmall()
                                        .icon(Icon::new(SkyeIcon::X))
                                        .tooltip("Remove from the queue")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.remove_queued(id, cx)
                                        })),
                                ),
                        )
                }))
                .into_any_element(),
        )
    }

    /// The strip under the card: where it runs (machine, account, checkout) on the left, the git state on the right.
    pub(in crate::workspace) fn render_footer(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let fg = if theme.is_dark() {
            theme.muted_foreground
        } else {
            theme.foreground.opacity(0.7)
        };
        let footer = &self.composer.footer;
        let view = cx.entity_id();
        let divider = |i: usize| {
            div()
                .debug_selector(move || format!("footer-divider-{i}-{view}"))
                .flex_shrink_0()
                .w(px(1.))
                .h(px(14.))
                .bg(theme.border)
        };
        // Tests find each item by its place and this view (a thread and its side chat each draw a footer).
        let tag = |i: usize, el: AnyElement| {
            // The machine and the checkout truncate inside their slots; the account's slot never shrinks.
            div()
                .debug_selector(move || format!("footer-item-{i}-{view}"))
                .min_w_0()
                .flex()
                .child(el)
        };
        let item = |what: &'static str, icon: SkyeIcon, label: SharedString| {
            h_flex()
                .id(SharedString::from(format!(
                    "footer-{}",
                    what.to_lowercase()
                )))
                .test_support()
                .role(gpui::accesskit::Role::Label)
                .aria_label(format!("{what}: {label}"))
                .min_w_0()
                .gap_1p5()
                .child(Icon::new(icon).size_3())
                .child(div().min_w_0().truncate().child(label))
        };
        let worktree = self.thread.as_ref().and_then(|t| t.worktree_branch.clone());
        let checkout: AnyElement = match (&self.thread, worktree) {
            (_, Some(_)) => {
                item("Checkout", SkyeIcon::FolderGit2, "Worktree".into()).into_any_element()
            }
            (Some(_), None) => {
                item("Checkout", SkyeIcon::Folder, "Local checkout".into()).into_any_element()
            }
            // Before the first send: a toggle between this checkout and a new worktree.
            (None, None) => {
                let (icon, label) = if self.wt.use_worktree {
                    (SkyeIcon::FolderGit2, "New worktree")
                } else {
                    (SkyeIcon::Folder, "Local checkout")
                };
                Button::new("checkout-mode")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(icon))
                    .label(label)
                    .tooltip("Run here, or in a git worktree on a new skyelab/… branch")
                    .disabled(self.read_only)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_worktree(&ToggleWorktree, window, cx)
                    }))
                    .into_any_element()
            }
        };
        h_flex()
            .id("composer-footer")
            .debug_selector(|| "composer-footer".into())
            .w_full()
            .min_w_0()
            // Too narrow for every chip (a side chat in the tools panel): the last ones move to a second line
            // instead of running past the window (#69).
            .flex_wrap()
            .min_h(px(28.))
            .px_2()
            .pt_1()
            .gap_x_2()
            .text_size(ui::META)
            .text_color(fg)
            // Where it runs, one group that never wraps inside (its items truncate), so a divider can't end a line
            // (#83); the git state is the other group and moves to a second line as a whole.
            .child(
                h_flex()
                    .min_w_0()
                    .gap_x_2()
                    .children(footer.machine.clone().map(|m| {
                        tag(
                            0,
                            machine_chip(m, SkyeIcon::Monitor, theme.accent)
                                .debug_selector(move || format!("footer-machine-{view}"))
                                .into_any_element(),
                        )
                    }))
                    .children(footer.machine.as_ref().map(|_| divider(0)))
                    // The account gives way last: its chip caps its name (docs/gpui/fitting.md).
                    .child(
                        tag(1, {
                            let badge = self.account_badge();
                            div()
                                .id("provider-badge")
                                .debug_selector(move || format!("footer-account-{view}"))
                                .test_support()
                                .role(gpui::accesskit::Role::Label)
                                .aria_label(format!("Account: {}", badge.name()))
                                .child(badge)
                                .into_any_element()
                        })
                        .flex_shrink_0(),
                    )
                    .child(divider(1))
                    .child(tag(2, checkout).flex_shrink(100.)),
            )
            .child(
                h_flex()
                    .debug_selector(move || format!("footer-item-3-{view}"))
                    .ml_auto()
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
                    .children(footer.changes.map(|n| {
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
                    .children(footer.branch.clone().map(|b| {
                        let tip = b.clone();
                        h_flex()
                            .id("footer-branch")
                            .tooltip(move |window, cx| {
                                crate::ui::Tooltip::new(tip.clone()).build(window, cx)
                            })
                            .test_support()
                            .role(gpui::accesskit::Role::Label)
                            .aria_label(format!("Branch: {b}"))
                            .min_w_0()
                            .gap_1p5()
                            .child(Icon::new(SkyeIcon::GitBranch).size_3())
                            .child(
                                crate::workspace::shown_text::label(
                                    format!("footer-branch-{view}"),
                                    b,
                                )
                                .min_w_0()
                                // The end of a branch name is what tells `prefix/one` from `prefix/two` (#78).
                                .text_ellipsis_start(),
                            )
                    })),
            )
            .into_any_element()
    }
}
