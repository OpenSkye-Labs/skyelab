//! Under and above the composer card: the queue of waiting messages and the footer strip.

use super::thread::ThreadView;
use super::thread_worktree::OpenChanges;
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
    // Without room for the whole name, only the icon: the name stays in the tooltip and the accessible name.
    name_shown: bool,
) -> crate::ui::ObservedElement<gpui::Stateful<gpui::Div>> {
    let tip: SharedString = format!("Runs on {name}. Click to switch machine").into();
    h_flex()
        .id("composer-machine")
        .test_support()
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
        .when(name_shown, |d| {
            d.child(crate::workspace::shown_text::label("footer-machine-text", name).truncate())
        })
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
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Before the first send only: once sent the thread is starting, and its row lands later (async), so the
        // footer must not keep these until then (it would change size under the timeline mid-click).
        let side = self.is_side_chat();
        let picks = self.thread.is_none() && !self.starting && !side;
        let worktree = self.thread.as_ref().and_then(|t| t.worktree_branch.clone());
        let checkout_label = match (&worktree, picks) {
            (Some(_), _) => "Worktree",
            (None, true) => self.checkout_label(),
            (None, false) => "Local checkout",
        };
        let room = self.composer.footer_room.clone();
        let labels = room.labels(
            self.composer.footer.machine.as_ref(),
            checkout_label,
            picks && worktree.is_none(),
            window,
        );
        let checkout_menu = picks.then(|| self.render_checkout_menu(labels.checkout, cx));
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
        let item = |what: &'static str, icon: SkyeIcon, label: SharedString, shown: bool| {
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
                .when(!shown, |d| {
                    d.tooltip(ui::Tooltip::text(format!("{what}: {label}")))
                })
                .when(shown, |d| {
                    d.child(
                        crate::workspace::shown_text::label("footer-checkout-text", label)
                            .truncate(),
                    )
                })
        };
        let checkout: AnyElement = match (worktree, checkout_menu) {
            (Some(_), _) => item(
                "Checkout",
                SkyeIcon::FolderGit2,
                "Worktree".into(),
                labels.checkout,
            )
            .into_any_element(),
            // Before the first send: a menu of this checkout and a new worktree, each saying what it does (#126).
            (None, Some(menu)) => menu,
            (None, None) => item(
                "Checkout",
                SkyeIcon::Folder,
                "Local checkout".into(),
                labels.checkout,
            )
            .into_any_element(),
        };
        let owned = self.owned_by(window);
        let measure = |part: super::composer_footer_fit::Part| {
            let room = room.clone();
            gpui::canvas(
                move |bounds, _, cx| {
                    // Only the owner window: two windows of different widths would redraw each other forever.
                    if owned {
                        room.measured(part, bounds.size.width, view, cx);
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
        };
        use super::composer_footer_fit::Part;
        h_flex()
            .id("composer-footer")
            .debug_selector(|| "composer-footer".into())
            .relative()
            .child(measure(Part::Row))
            .w_full()
            .min_w_0()
            .min_h(px(28.))
            .px_2()
            .pt_1()
            .gap_x_2()
            .text_size(ui::META)
            .text_color(fg)
            // A side chat leaves out the changes and the branch: they are its thread's, shown in that footer.
            .children(footer.machine.clone().map(|m| {
                tag(
                    0,
                    machine_chip(m, SkyeIcon::Monitor, theme.accent, labels.machine)
                        .debug_selector(move || format!("footer-machine-{view}"))
                        .into_any_element(),
                )
                // Its name shows only with room for all of it, up to the cap (`composer_footer_fit.rs`).
                .min_w(px(42.))
                .max_w(px(160.))
                .flex_shrink(100.)
            }))
            .children(footer.machine.as_ref().map(|_| divider(0)))
            // The account gives way last, its name capped here, as an inline badge doesn't cap it (fitting.md).
            .child(
                tag(1, {
                    let badge = self.account_badge();
                    div()
                        .id("provider-badge")
                        .debug_selector(move || format!("footer-account-{view}"))
                        .test_support()
                        .role(gpui::accesskit::Role::Label)
                        .aria_label(format!("Account: {}", badge.name()))
                        .max_w(px(200.))
                        .child(badge)
                        .into_any_element()
                })
                .relative()
                .child(measure(Part::Account))
                .flex_shrink_0(),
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
                    .relative()
                    .child(measure(Part::Right))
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

impl ThreadView {
    fn checkout_label(&self) -> &'static str {
        if self.wt.use_worktree {
            "New worktree"
        } else {
            "Local checkout"
        }
    }

    /// A new thread's checkout: where its agent will run, picked from a menu with one line on each choice.
    fn render_checkout_menu(&self, label_shown: bool, cx: &mut Context<Self>) -> AnyElement {
        const CHOICES: [(bool, SkyeIcon, &str, &str); 2] = [
            (
                false,
                SkyeIcon::Folder,
                "Local checkout",
                "Runs in this folder, on the branch checked out now",
            ),
            (
                true,
                SkyeIcon::FolderGit2,
                "New worktree",
                "Runs in its own git worktree on a new skyelab/… branch; this folder stays as it is",
            ),
        ];
        let current = self.wt.use_worktree;
        let (_, icon, label, _) = CHOICES[usize::from(current)];
        let view = cx.entity().downgrade();
        Button::new("checkout-mode")
            .ghost()
            .xsmall()
            .icon(Icon::new(icon))
            .when(label_shown, |b| b.label(label))
            .dropdown_caret(true)
            .accessibility_label(format!("Checkout: {label}"))
            .tooltip(if label_shown {
                "Where this thread runs: here, or in a new git worktree".to_owned()
            } else {
                format!("Checkout: {label}. Where this thread runs: here, or in a new git worktree")
            })
            .disabled(self.read_only)
            .min_w_0()
            .dropdown_menu_with_anchor(gpui::Anchor::BottomLeft, move |mut menu, _, _| {
                menu = menu.checks_right().label("Run in");
                for (worktree, icon, label, tip) in CHOICES {
                    let view = view.clone();
                    let item = ui::PopupMenuItem::element(label, move |_, cx: &mut gpui::App| {
                        let theme = cx.theme();
                        v_flex()
                            .w(px(300.))
                            .py_0p5()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(Icon::new(icon).size_3p5())
                                    .child(label),
                            )
                            .child(
                                div()
                                    .pl(px(22.))
                                    .text_size(ui::META)
                                    .text_color(theme.muted_foreground)
                                    .child(tip),
                            )
                    })
                    .checked(worktree == current)
                    .on_click(move |_, _, cx| {
                        let _ = view.update(cx, |this, cx| {
                            if this.thread.is_none() && !this.starting {
                                this.wt.use_worktree = worktree;
                                cx.notify();
                            }
                        });
                    });
                    menu = menu.item(item);
                }
                menu
            })
            .into_any_element()
    }
}
