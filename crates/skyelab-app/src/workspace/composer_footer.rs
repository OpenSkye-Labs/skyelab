//! Under and above the composer card: the queue of waiting messages and the footer strip.

use super::composer_footer_end::BRANCH_FLOOR;
use super::thread::ThreadView;
use super::thread::composer::machine_chip;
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

    /// The strip under the card, T3's: where it runs (machine, checkout) and the account on the left; the git state and
    /// the permissions on the right.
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
        // A side chat runs on its thread's machine (#260): no switcher there.
        let machine = self.composer.footer.machine.clone().filter(|_| !side);
        let machine_w = machine.clone().map(|m| {
            // The draft's machine picker is wider than the plain chip (its caret): measure what is drawn.
            let chip = self.render_machine_pick(m.clone()).unwrap_or_else(|| {
                machine_chip(
                    m,
                    SkyeIcon::Monitor,
                    gpui::transparent_black(),
                    self.is_draft(),
                )
                .into_any_element()
            });
            measure(chip, whole, &family, window, cx).clamp(MACHINE_FLOOR, MACHINE_MAX)
        });
        // The branch keeps the end of its name, six letters at least (#238: a fixed 60 px held "…6-dur").
        let branch_floor = self
            .composer
            .footer
            .branch
            .as_ref()
            .map_or(BRANCH_FLOOR, |b| {
                let suffix = ui::shown_text::readable_suffix(b);
                // The chip as drawn: a button with its caret where it opens the picker (#287), else the plain name.
                let floor = match self.footer_branch_switches(cx) {
                    true => Self::branch_button(div().child(suffix).into_any_element())
                        .into_any_element(),
                    false => h_flex()
                        .gap_1p5()
                        .child(Icon::new(SkyeIcon::GitBranch).size_3())
                        .child(suffix)
                        .into_any_element(),
                };
                (measure(floor, whole, &family, window, cx) + px(1.)).max(BRANCH_FLOOR)
            });
        // Full access always says so (#310): its name is in the end's widths. Another mode's name gets room last.
        let bypass = self.mode == skyelab_agent::Mode::Bypass && !side;
        let end = self.render_footer_end(true, true, true, bypass, branch_floor, cx);
        let end_min = measure(end, whole, &family, window, cx);
        let end = self.render_footer_end(true, true, false, bypass, branch_floor, cx);
        let end_short = measure(end, whole, &family, window, cx).min(end_min);
        let end = self.render_footer_end(true, false, true, bypass, branch_floor, cx);
        let end_max = measure(end, whole, &family, window, cx).max(end_min);
        let perms_label = match bypass {
            true => px(0.),
            false => {
                let named = measure(
                    self.render_mode_picker(false, cx),
                    whole,
                    &family,
                    window,
                    cx,
                );
                let icon = measure(
                    self.render_mode_picker(true, cx),
                    whole,
                    &family,
                    window,
                    cx,
                );
                named - icon
            }
        };
        // The label rule (#175, #252): a chip shows its whole label or moves into the "…", in the order room goes
        // out. A side chat runs in its thread's checkout, which that thread's footer shows (#236: the room goes to
        // the account).
        // A remote thread's checkout is on its machine (R6): no local worktree menu.
        let checkout_w =
            (!side && (self.remote.is_none() || self.remote_speaks_git(cx))).then(|| {
                let el = self.render_checkout(picks, cx);
                measure(el, whole, &family, window, cx)
            });
        let more_w = measure(Self::more_button(String::new()), whole, &family, window, cx);
        let room = self.composer.footer_room.clone();
        let labels = room.labels(super::composer_footer_fit::Widths {
            account: account_w,
            account_min,
            end_min,
            end_short,
            end_max,
            machine: machine_w,
            checkout_menu: checkout_w.filter(|_| picks),
            checkout_word: checkout_w.filter(|_| !picks),
            more: more_w,
            perms_label,
        });
        // The checkout's word after a send is always drawn (#261); a draft's menu only with its label.
        let checkout_shown = checkout_w.filter(|_| !picks || labels.checkout);
        let more = labels.more.then(|| {
            self.render_more(
                machine.clone().filter(|_| !labels.machine),
                picks && !labels.checkout,
                cx,
            )
        });
        let (end_floor, end_ceil) = match labels.meter {
            true => (end_min, end_max),
            false => (end_short, end_max - (end_min - end_short)),
        };
        let perms = bypass || labels.perms;
        let named = if perms && !bypass {
            perms_label
        } else {
            px(0.)
        };
        let (end_floor, end_ceil) = (end_floor + named, end_ceil + named);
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
        .size_full();
        // Tests find each view's footer by it (a thread and its side chat each draw one).
        let measure_row = div()
            .debug_selector(move || format!("composer-footer-{view_id}"))
            .absolute()
            .size_full()
            .child(measure_row);
        let checkout = checkout_shown.map(|w| (w, self.render_checkout(picks, cx)));
        let theme = cx.theme();
        let fg = if theme.is_dark() {
            theme.muted_foreground
        } else {
            theme.foreground.opacity(0.7)
        };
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
            // The "…" at the row's start, where the machine it holds was, never between two chips (#287).
            .children(more.map(|m| {
                let m = div()
                    .debug_selector(move || format!("footer-more-{view}"))
                    .child(m);
                tag(4, m.into_any_element()).flex_shrink_0()
            }))
            .children(
                machine
                    .zip(machine_w)
                    .filter(|_| labels.machine)
                    .map(|(m, w)| {
                        // The chip keeps a letter or two of the name (#83), and a long Computer Name never takes the
                        // row.
                        let chip = self.render_machine_pick(m.clone()).unwrap_or_else(|| {
                            machine_chip(m, SkyeIcon::Monitor, theme.accent, self.is_draft())
                                .into_any_element()
                        });
                        tag(
                            0,
                            div()
                                .debug_selector(move || format!("footer-machine-{view}"))
                                .min_w_0()
                                .child(chip)
                                .into_any_element(),
                        )
                        .flex_basis(MACHINE_FLOOR)
                        .flex_grow(MACHINE_GROW)
                        .flex_shrink_0()
                        .min_w(MACHINE_FLOOR)
                        .max_w(w)
                    }),
            )
            .children(machine_w.filter(|_| labels.machine).map(|_| divider(0)))
            // T3's order: where it runs (machine, checkout), then SkyeLab's account chip.
            .children(checkout.map(|(w, el)| {
                tag(2, el)
                    .flex_shrink_0()
                    // Whole, never cut: the fit moves a draft's menu into the "…" before it would be.
                    .min_w(w)
                    .max_w(w)
            }))
            .children(checkout_shown.map(|_| divider(1)))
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
            // After the account, before the machine: a cut branch never leaves the account at its floor (#69).
            .child(
                self.render_footer_end(false, false, labels.meter, perms, branch_floor, cx)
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
    pub(in crate::workspace) fn footer_picks(&self) -> bool {
        // A draft: nothing sent, here or on another machine (a remote view has no store row).
        self.is_draft()
    }

    /// The checkout item: before the first send its menu, else what it runs in, in one word.
    fn render_checkout(&self, picks: bool, cx: &mut Context<Self>) -> AnyElement {
        let worktree = self
            .thread
            .as_ref()
            .is_some_and(|t| t.worktree_branch.is_some())
            || self.remote_worktree(cx);
        if picks && !worktree {
            return self.render_checkout_menu(cx);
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
