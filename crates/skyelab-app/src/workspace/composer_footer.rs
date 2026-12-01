//! Under and above the composer card: the queue of waiting messages and the footer strip.

use super::thread::ThreadView;
use super::thread_worktree::OpenChanges;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{
    AnyElement, AvailableSpace, Context, Pixels, SharedString, Window, div, prelude::*, px, size,
};

/// The narrowest the machine chip gets: a letter or two of its name (#83).
const MACHINE_FLOOR: Pixels = px(60.);
/// The widest it gets: a long Computer Name never takes the row.
const MACHINE_MAX: Pixels = px(160.);
/// The account's floor (its dot and a few letters) and its cap, as the chip caps its name (docs/gpui/fitting.md).
const ACCOUNT_FLOOR: Pixels = px(32.);
const ACCOUNT_MAX: Pixels = px(200.);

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
    pub(in crate::workspace) fn render_footer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Before the first send only: once sent the thread is starting, and its row lands later (async), so the
        // footer must not keep these until then (it would change size under the timeline mid-click).
        let side = self.is_side_chat();
        let picks = self.thread.is_none() && !self.starting && !side;
        let checkout_menu = picks.then(|| self.render_checkout_menu(cx));
        // Each chip's whole width, from a copy laid out alone in the footer's text style (as dock tabs measure their
        // titles): the slots below hand out room by it, so the account gives way only last (#178).
        let family = cx.theme().font_family.clone();
        let mut whole = |el: AnyElement| -> Pixels {
            div()
                .id("footer-measure")
                .font_family(family.clone())
                .text_size(ui::META)
                .child(el)
                .into_any_element()
                .layout_as_root(
                    size(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
                    window,
                    cx,
                )
                .width
        };
        let account_w = whole(self.account_badge().into_any_element()).min(ACCOUNT_MAX);
        let machine_w = self.composer.footer.machine.clone().map(|m| {
            whole(machine_chip(m, SkyeIcon::Monitor, gpui::transparent_black()).into_any_element())
                .clamp(MACHINE_FLOOR, MACHINE_MAX)
        });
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
            // Each item truncates inside its slot; the slots' sizes say who gives way first.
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
        let checkout: AnyElement = match (worktree, checkout_menu) {
            (Some(_), _) => {
                item("Checkout", SkyeIcon::FolderGit2, "Worktree".into()).into_any_element()
            }
            // Before the first send: a menu of this checkout and a new worktree, each saying what it does (#126).
            (None, Some(menu)) => menu,
            (None, None) => {
                item("Checkout", SkyeIcon::Folder, "Local checkout".into()).into_any_element()
            }
        };
        h_flex()
            .id("composer-footer")
            .debug_selector(|| "composer-footer".into())
            .w_full()
            .min_w_0()
            .min_h(px(28.))
            .px_2()
            .pt_1()
            .gap_x_2()
            .text_size(ui::META)
            .text_color(fg)
            // A side chat leaves out the changes and the branch: they are its thread's, shown in that footer.
            // Room goes out in order (#178): the account up to its whole width, then the machine, then the checkout.
            // Each slot starts at its floor and grows to its measured width, so none shrinks by weight: shrink weights
            // cut the protected item a fraction of a pixel too (docs/gpui/fitting.md). Grow weights split room in
            // proportion, so while the account is still cut the machine takes about 1/1,000 of it; once the account
            // can be whole, taffy freezes it at its max and the rest moves on.
            .children(footer.machine.clone().zip(machine_w).map(|(m, w)| {
                // The chip keeps a letter or two of the name (#83), and a long Computer Name never takes the row.
                tag(
                    0,
                    machine_chip(m, SkyeIcon::Monitor, theme.accent)
                        .debug_selector(move || format!("footer-machine-{view}"))
                        .into_any_element(),
                )
                .flex_basis(MACHINE_FLOOR)
                .flex_grow(1_000.)
                .flex_shrink_0()
                .min_w(MACHINE_FLOOR)
                .max_w(w)
            }))
            .children(footer.machine.as_ref().map(|_| divider(0)))
            // The account gives way last, its name capped here, as an inline badge doesn't cap it (fitting.md).
            .child(
                tag(1, {
                    let badge = self.account_badge();
                    let tip = badge.name();
                    div()
                        .id("provider-badge")
                        .debug_selector(move || format!("footer-account-{view}"))
                        .test_support()
                        .role(gpui::accesskit::Role::Label)
                        .aria_label(format!("Account: {}", badge.name()))
                        .min_w_0()
                        .max_w(ACCOUNT_MAX)
                        // A cut name shows whole on hover (#178).
                        .tooltip(move |window, cx| {
                            crate::ui::Tooltip::new(tip.clone()).build(window, cx)
                        })
                        .child(badge)
                        .into_any_element()
                })
                .flex_basis(ACCOUNT_FLOOR.min(account_w))
                .flex_grow(1_000_000.)
                .flex_shrink_0()
                .min_w(ACCOUNT_FLOOR.min(account_w))
                .max_w(account_w),
            )
            .child(divider(1))
            // Only the room left over: it never makes the branch give way.
            .child(
                tag(2, checkout)
                    .flex_basis(px(0.))
                    .flex_grow(1.)
                    .min_w(px(48.)),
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
                    .children(footer.branch.clone().filter(|_| picks).map(|b| {
                        // Before the first send the branch is picked here (#126), in a popover on the chip (#142).
                        let (open, shown) =
                            (self.branch_picker.clone(), self.branch_picker.clone());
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
                    .children(footer.branch.clone().filter(|_| !picks && !side).map(|b| {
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
                            .min_w(px(60.))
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
