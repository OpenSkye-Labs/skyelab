//! Under and above the composer card: the queue of waiting messages and the footer strip.

use super::composer_footer_end::BRANCH_FLOOR;
use super::thread::ThreadView;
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
/// The account's cap, as the chip caps its name (docs/gpui/fitting.md). Its floor is measured: the name's readable form,
/// or its dot alone (#184).
const ACCOUNT_MAX: Pixels = px(200.);

/// Grow weights in the order the footer's slots get room: account, the git state on the right, machine, checkout.
/// Grow splits room in proportion, so a slot still short takes about 1/1,000 of it from the next; taffy freezes a slot
/// at its `max_w` and passes the rest on, so each is whole as soon as it can be.
const ACCOUNT_GROW: f32 = 1e9;
const END_GROW: f32 = 1e6;
const MACHINE_GROW: f32 = 1e3;

/// `el`'s width laid out alone in `space`, in the footer's text style (as dock tabs measure their titles).
fn measure(
    el: impl IntoElement,
    space: AvailableSpace,
    family: &SharedString,
    window: &mut Window,
    cx: &mut gpui::App,
) -> Pixels {
    div()
        .id("footer-measure")
        .font_family(family.clone())
        .text_size(ui::META)
        .child(el)
        .into_any_element()
        .layout_as_root(size(space, AvailableSpace::MaxContent), window, cx)
        .width
}

/// The machine the thread runs on, as a chip that opens the machine menu (T3's environment selector).
pub(in crate::workspace) fn machine_chip(
    name: SharedString,
    icon: SkyeIcon,
    hover: gpui::Hsla,
    // Without room for the whole name (up to the chip's cap), only the icon: a stub of it says nothing (#175).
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
            d.child(
                crate::workspace::shown_text::label("footer-machine-text", name)
                    .min_w(px(28.))
                    .truncate(),
            )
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Before the first send only: once sent the thread is starting, and its row lands later (async), so the
        // footer must not keep these until then (it would change size under the timeline mid-click).
        let side = self.is_side_chat();
        let picks = self.footer_picks();
        // Each chip's whole width, from a copy laid out alone in the footer's text style (as dock tabs measure their
        // titles): the slots below hand out room by it, so the account gives way only last (#178).
        let family = cx.theme().font_family.clone();
        let whole = AvailableSpace::MaxContent;
        let badge = self.account_badge();
        let account_w = measure(badge.clone(), whole, &family, window, cx).min(ACCOUNT_MAX);
        let account_min = measure(badge.readable(), whole, &family, window, cx).min(account_w);
        let machine_w = self.composer.footer.machine.clone().map(|m| {
            let chip = machine_chip(
                m.clone(),
                SkyeIcon::Monitor,
                gpui::transparent_black(),
                true,
            );
            let icon = machine_chip(m, SkyeIcon::Monitor, gpui::transparent_black(), false);
            (
                measure(chip, whole, &family, window, cx).clamp(MACHINE_FLOOR, MACHINE_MAX),
                measure(icon, whole, &family, window, cx),
            )
        });
        // The branch keeps the end of its name, six letters at least (#238: a fixed 60 px held "…6-dur").
        let branch_floor = self
            .composer
            .footer
            .branch
            .as_ref()
            .map_or(BRANCH_FLOOR, |b| {
                let floor = h_flex()
                    .gap_1p5()
                    .child(Icon::new(SkyeIcon::GitBranch).size_3())
                    .child(ui::shown_text::readable_suffix(b));
                (measure(floor, whole, &family, window, cx) + px(1.)).max(BRANCH_FLOOR)
            });
        let end = self.render_footer_end(true, true, true, branch_floor, cx);
        let end_min = measure(end, whole, &family, window, cx);
        let end = self.render_footer_end(true, true, false, branch_floor, cx);
        let end_short = measure(end, whole, &family, window, cx).min(end_min);
        let end = self.render_footer_end(true, false, true, branch_floor, cx);
        let end_max = measure(end, whole, &family, window, cx).max(end_min);
        // The label rule (#175): a chip shows its whole label or only its icon, in the order room goes out.
        let with_label = self.render_checkout(picks, true, cx);
        let icon_only = self.render_checkout(picks, false, cx);
        // A side chat runs in its thread's checkout, which that thread's footer shows (#236: the room goes to the
        // account).
        let checkout_w = (!side).then(|| {
            (
                measure(with_label, whole, &family, window, cx),
                measure(icon_only, whole, &family, window, cx),
            )
        });
        let room = self.composer.footer_room.clone();
        let labels = room.labels(super::composer_footer_fit::Widths {
            account: account_w,
            account_min,
            end_min,
            end_short,
            end_max,
            machine: machine_w,
            checkout: checkout_w,
        });
        let checkout = self.render_checkout(picks, labels.checkout, cx);
        let (end_floor, end_ceil) = match labels.meter {
            true => (end_min, end_max),
            false => (end_short, end_max - (end_min - end_short)),
        };
        let owned = self.owned_by(window);
        let view_id = cx.entity_id();
        // The row's width, read by the next frame's choice. Only the owner window measures, or two windows of
        // different widths would redraw each other forever.
        let measure_row = gpui::canvas(
            move |bounds, _, cx| {
                if owned {
                    room.measured(bounds.size.width, view_id, cx);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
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
        h_flex()
            .id("composer-footer")
            .debug_selector(|| "composer-footer".into())
            .relative()
            .child(measure_row)
            .w_full()
            .min_w_0()
            .min_h(px(28.))
            .px_2()
            .pt_1()
            .gap_x_2()
            .text_size(ui::META)
            .text_color(fg)
            // A side chat leaves out the changes and the branch: they are its thread's, shown in that footer.
            // Room goes out in order (#178): each slot starts at its floor and grows to its measured width, the
            // account first (see the `*_GROW` weights). None shrinks by weight: shrink weights cut the protected item
            // a fraction of a pixel too (docs/gpui/fitting.md).
            .children(footer.machine.clone().zip(machine_w).map(|(m, (w, icon))| {
                let (floor, w) = match labels.machine {
                    true => (MACHINE_FLOOR, w),
                    false => (icon, icon),
                };
                // The chip keeps a letter or two of the name (#83), and a long Computer Name never takes the row.
                tag(
                    0,
                    machine_chip(m, SkyeIcon::Monitor, theme.accent, labels.machine)
                        .debug_selector(move || format!("footer-machine-{view}"))
                        .into_any_element(),
                )
                .flex_basis(floor)
                .flex_grow(MACHINE_GROW)
                .flex_shrink_0()
                .min_w(floor)
                .max_w(w)
            }))
            .children(machine_w.map(|_| divider(0)))
            // The account gives way last, its name capped here, as an inline badge doesn't cap it (fitting.md).
            // It is the window's only account chip (#69): never a dot alone or a stub ("● …"), whatever the width.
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
                .map(|slot| {
                    slot.flex_basis(account_min)
                        .flex_grow(ACCOUNT_GROW)
                        .flex_shrink_0()
                        .min_w(account_min)
                        .max_w(account_w)
                }),
            )
            .children(checkout_w.map(|_| divider(1)))
            // Only the room left over: it never makes the branch give way.
            .children(checkout_w.map(|(_, icon)| {
                tag(2, checkout)
                    .flex_basis(px(0.))
                    .flex_grow(1.)
                    // Icon only, it needs no more than its icon (#184: a 48 px floor left the account a stub).
                    // After the first send the narrow form is the word itself, never cut.
                    .min_w(match labels.checkout {
                        true => super::composer_footer_fit::CHECKOUT_FLOOR.max(icon),
                        false => icon,
                    })
            }))
            // After the account, before the machine: a cut branch never leaves the account at its floor (#69).
            .child(
                self.render_footer_end(false, false, labels.meter, branch_floor, cx)
                    .debug_selector(move || format!("footer-item-3-{view}"))
                    .ml_auto()
                    .flex_basis(end_floor)
                    .flex_grow(END_GROW)
                    .flex_shrink_0()
                    .min_w(end_floor)
                    .max_w(end_ceil),
            )
            .into_any_element()
    }
}

impl ThreadView {
    /// Before the first send, a thread's footer picks the branch and checkout.
    pub(super) fn footer_picks(&self) -> bool {
        self.thread.is_none() && !self.starting && !self.is_side_chat()
    }

    /// The checkout item: before the first send its menu (`label` false: its icon only, the label on hover and in
    /// its name), else what it runs in, in one word.
    fn render_checkout(&self, picks: bool, label: bool, cx: &mut Context<Self>) -> AnyElement {
        let worktree = self
            .thread
            .as_ref()
            .is_some_and(|t| t.worktree_branch.is_some());
        if picks && !worktree {
            return self.render_checkout_menu(label, cx);
        }
        // One word, so it fits where "Local checkout" left a bare folder icon (#261).
        let (icon, text, tip) = match worktree {
            true => (
                SkyeIcon::FolderGit2,
                "Worktree",
                "Checkout: Worktree. This thread runs in its own git worktree",
            ),
            false => (
                SkyeIcon::Folder,
                "Local",
                "Checkout: Local. This thread runs in the project folder",
            ),
        };
        h_flex()
            .id("footer-checkout")
            .test_support()
            .role(gpui::accesskit::Role::Label)
            .aria_label(format!("Checkout: {text}"))
            .min_w_0()
            .gap_1p5()
            .child(Icon::new(icon).size_3())
            .tooltip(ui::Tooltip::text(tip))
            // Always the word: a bare folder icon said nothing (#261), and the branch gives way before it.
            .child(crate::workspace::shown_text::label(
                "footer-checkout-text",
                text,
            ))
            .into_any_element()
    }
}
