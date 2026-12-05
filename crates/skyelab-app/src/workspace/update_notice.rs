//! The sidebar's update pill (T3's `SidebarUpdateCapsule`): a 32 px rounded pill in the footer's control row with a
//! muted label ("Update available", "Downloading… 42%", "Ready to restart", "Update failed"). Under [`COLLAPSE_BELOW`]
//! of room it is an icon-only circle. A click (or the a11y Click, Enter or Space) opens a popover above it with the
//! details and every action (Download and install, Skip this version, Restart to update, Show in folder, Try again,
//! Release page); Settings → About shows the same actions. Shown only while `updates` has one.

use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::Popover;
use crate::ui::SkyeIcon;
use crate::ui::{Icon, h_flex, v_flex};
use crate::updates::{Step, UpdateStatus, Updates};
use gpui::Anchor;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, EntityId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    RenderOnce, StatefulInteractiveElement as _, Styled as _, Window, div, px, relative,
};
use std::cell::Cell;
use std::rc::Rc;

/// The pill's height, and its width when collapsed.
const SIZE: Pixels = px(32.);
/// Less room than this in the footer row and the pill is an icon-only circle (T3's 5rem).
pub(super) const COLLAPSE_BELOW: Pixels = px(80.);
/// The popover's width: fits Download and install beside Skip this version.
const POPOVER_W: Pixels = px(280.);

/// What the pill says for an update `status`; `None` when there's nothing to show. `folder`: the staged file is a
/// package the user installs (Show in folder, not Restart).
#[derive(Debug, PartialEq)]
pub(super) struct Look {
    pub label: String,
    /// What shows when `label` doesn't fit.
    pub short: String,
    pub icon: SkyeIcon,
    pub failed: bool,
    /// The pill's tooltip: the popover's headline, with the version.
    pub tip: String,
}

pub(super) fn look(status: &UpdateStatus, folder: bool) -> Option<Look> {
    let (tag, step) = match status {
        UpdateStatus::Available { tag, .. } => (tag, None),
        UpdateStatus::Updating { tag, step, .. } => (tag, Some(step)),
        _ => return None,
    };
    let tip = headline(tag, step);
    let plain = |label: String, short: String, icon| Look {
        label,
        short,
        icon,
        failed: false,
        tip: tip.clone(),
    };
    Some(match step {
        None if skyelab_core::update::is_nightly(tag) => plain(
            "Nightly available".into(),
            "Nightly".into(),
            SkyeIcon::ArrowDown,
        ),
        None => plain(
            "Update available".into(),
            "Update".into(),
            SkyeIcon::ArrowDown,
        ),
        Some(Step::Downloading { done, total }) => match total {
            Some(t) if done >= t => plain("Checking…".into(), "Checking".into(), SkyeIcon::Loader),
            Some(t) => {
                let p = percent(*done, *t);
                plain(
                    format!("Downloading… {p}%"),
                    format!("{p}%"),
                    SkyeIcon::ArrowDown,
                )
            }
            None => plain("Downloading…".into(), String::new(), SkyeIcon::ArrowDown),
        },
        Some(Step::Ready) if folder => plain(
            "Ready to install".into(),
            "Install".into(),
            SkyeIcon::CircleCheck,
        ),
        Some(Step::Ready) => plain(
            "Ready to restart".into(),
            "Restart".into(),
            SkyeIcon::CircleCheck,
        ),
        Some(Step::Deferred) => plain(
            "Updating when idle".into(),
            "When idle".into(),
            SkyeIcon::CircleCheck,
        ),
        Some(Step::Failed(_)) => Look {
            label: "Update failed".into(),
            short: "Failed".into(),
            icon: SkyeIcon::CircleAlert,
            failed: true,
            tip,
        },
    })
}

fn percent(done: u64, total: u64) -> u32 {
    (done.min(total) * 100 / total.max(1)) as u32
}

/// Whether the pill shows its label in `room` px of the footer row.
pub(super) fn expanded(room: Pixels) -> bool {
    room >= COLLAPSE_BELOW
}

/// What the open pill shows in `room`, given the widths of its full and short labels.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Fit {
    pub full: bool,
    pub icon: bool,
}

/// Gives up the trailing icon first, then the full label.
pub(super) fn fit(full: Pixels, short: Pixels, room: Pixels) -> Fit {
    // pl_3 and pr_3; the icon's 32 px column replaces the pr_3.
    let pad = px(24.);
    let icon = SIZE - px(12.);
    [
        (
            full + icon,
            Fit {
                full: true,
                icon: true,
            },
        ),
        (
            full,
            Fit {
                full: true,
                icon: false,
            },
        ),
        (
            short + icon,
            Fit {
                full: false,
                icon: true,
            },
        ),
    ]
    .into_iter()
    .find(|(w, _)| *w + pad <= room)
    .map_or(
        Fit {
            full: false,
            icon: false,
        },
        |(_, f)| f,
    )
}

/// The pill's slot in the footer row (it takes the row's free space), or `None` without an update. `view` is the
/// sidebar, redrawn when the slot's width crosses [`COLLAPSE_BELOW`].
pub(super) fn pill(view: EntityId, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let look = look(
        &cx.try_global::<Updates>()?.status,
        crate::updates::staged_is_folder(cx),
    )?;
    let room = window
        .use_keyed_state("update-pill-room", cx, |_, _| Rc::new(Cell::new(px(0.))))
        .read(cx)
        .clone();
    let room_w = room.get();
    let open = expanded(room_w);
    // 0 collapsed, 100 open: the slot's width moves on drag at once, only the collapse and expand spring.
    let t = ui::motion::spring(
        "update-pill-open",
        px(if open { 100. } else { 0. }),
        ui::motion::SPRING_PX,
        window,
        cx,
    ) / px(100.);
    let width = SIZE + (room_w - SIZE).max(px(0.)) * t;
    let measure = gpui::canvas(
        move |bounds, _, cx| {
            let old = room.replace(bounds.size.width);
            if expanded(old) != expanded(bounds.size.width) {
                // After this frame: a notify sent while the window draws can be dropped.
                cx.defer(move |cx| cx.notify(view));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();
    let trigger = PillTrigger {
        look,
        open,
        t,
        width,
        room: room_w,
        menu_open: false,
    };
    Some(
        h_flex()
            .relative()
            .flex_1()
            .min_w(SIZE)
            .justify_end()
            .child(measure)
            .child(
                Popover::new("update-pill-popover")
                    .anchor(Anchor::BottomLeft)
                    .offset(px(6.))
                    .trigger(move |open| PillTrigger {
                        menu_open: open,
                        ..trigger
                    })
                    .content(|_, cx| details(cx)),
            )
            .into_any_element(),
    )
}

/// The pill itself, the popover's trigger.
#[derive(IntoElement)]
struct PillTrigger {
    look: Look,
    /// The label shows (the slot is wide enough).
    open: bool,
    /// The collapse spring, 0..=1: the label fades with it.
    t: f32,
    width: Pixels,
    /// The slot's width: what the open pill grows to.
    room: Pixels,
    menu_open: bool,
}

impl RenderOnce for PillTrigger {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Look {
            label,
            short,
            icon,
            failed,
            tip,
        } = self.look;
        let size = ui::META.to_pixels(window.rem_size());
        let style = window.text_style();
        // +1 px: the shaped width can round under what layout gives the text.
        let measure = |text: &str| {
            window
                .text_system()
                .shape_line(
                    text.to_owned().into(),
                    size,
                    &[style.to_run(text.len())],
                    None,
                )
                .width
                + px(1.)
        };
        let fit = match self.open {
            true => fit(measure(&label), measure(&short), self.room),
            false => Fit {
                full: false,
                icon: true,
            },
        };
        let text = if fit.full { label.clone() } else { short };
        // The popover's Toggle goes to this handle, inside the popover's own key context (as `ui::Button`'s dropdown).
        let focus = window
            .use_keyed_state("update-pill-focus", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let theme = cx.theme();
        let ink = ui::ink(theme, if failed { theme.danger } else { theme.primary });
        let ring = theme.ring;
        ui::Pressable::new("update-pill")
            .track_focus(&focus)
            .accessibility_label(label)
            .aria_description(tip.clone())
            .aria_expanded(self.menu_open)
            // The pointer opens it through the popover's own press; this is the a11y Click (Enter and Space are bound).
            .on_a11y_action(gpui::accesskit::Action::Click, {
                let focus = focus.clone();
                move |_, window, cx| focus.dispatch_action(&ui::TogglePopover, window, cx)
            })
            .keyboard_ring(move |s| s.border_2().border_color(ring))
            .justify_start()
            .h(SIZE)
            .w(self.width)
            .flex_shrink_0()
            .overflow_hidden()
            .rounded_full()
            .cursor_pointer()
            .text_size(ui::META)
            // Full-strength ink and an accent icon: muted grey on the faint wash read as disabled.
            .text_color(theme.sidebar_foreground)
            // A wash of the sidebar's own ink: `muted` matches some light themes' sidebar exactly.
            .bg(theme.sidebar_foreground.opacity(0.06))
            .when(self.menu_open, |d| {
                d.bg(theme.sidebar_foreground.opacity(0.1))
            })
            .hover(|s| s.bg(theme.sidebar_foreground.opacity(0.1)))
            // T3's faint destructive ring, not a filled block.
            .when(failed, |d| {
                d.border_1().border_color(theme.danger.opacity(0.4))
            })
            // Not over the open popover: it says the same.
            .when(!self.menu_open, |d| d.tooltip(ui::Tooltip::text(tip)))
            .when(self.open, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pl_3()
                        .when(!fit.icon, |d| d.pr_3())
                        .truncate()
                        .opacity(self.t)
                        .when(failed, |d| d.text_color(ui::ink(theme, theme.danger)))
                        .child(text),
                )
            })
            .when(fit.icon, |d| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .size(SIZE)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(if icon == SkyeIcon::Loader {
                            // Checking: it turns, so the long verify and copy never looks stuck.
                            ui::Spinner::new()
                                .size(px(14.))
                                .color(ink)
                                .into_any_element()
                        } else {
                            Icon::new(icon)
                                .size_3p5()
                                .text_color(ink)
                                .into_any_element()
                        }),
                )
            })
    }
}

/// The update shown, if any: its tag and where Download and install is.
fn shown(cx: &App) -> Option<(&String, Option<&Step>)> {
    match &cx.try_global::<Updates>()?.status {
        UpdateStatus::Available { tag, .. } => Some((tag, None)),
        UpdateStatus::Updating { tag, step, .. } => Some((tag, Some(step))),
        _ => None,
    }
}

/// Whether `step` is the long verify and copy after the download (all of it in).
fn checking(step: Option<&Step>) -> bool {
    matches!(step, Some(Step::Downloading { done, total: Some(t) }) if done >= t)
}

/// What the popover (and Settings → About) says under the headline: why it failed, why it can't install, or what
/// is under way.
pub(crate) fn note(cx: &App) -> Option<String> {
    let (_, step) = shown(cx)?;
    match step {
        Some(Step::Failed(e)) => Some(e.clone()),
        None => crate::updates::blocked(cx).map(str::to_owned),
        Some(Step::Deferred) => {
            Some("SkyeLab will restart and install once active threads finish.".into())
        }
        s if checking(s) => Some(
            "Checking the download and copying the new app. This can take a few seconds.".into(),
        ),
        _ => None,
    }
}

/// Every action that applies to the update shown, as buttons (the popover's, and Settings → About's).
pub(crate) fn actions(cx: &App) -> Vec<AnyElement> {
    let Some((_, step)) = shown(cx) else {
        return vec![];
    };
    let button = |id: &'static str, label: &'static str, primary: bool| {
        let b = Button::new(id).xsmall().label(label);
        if primary { b.primary() } else { b.ghost() }
    };
    match step {
        None => vec![
            if crate::updates::can_install(cx) {
                button("update-install", "Download and install", true)
                    .on_click(|_, _, cx| crate::updates::install(cx))
            } else {
                button("update-download", "Download", true)
                    .on_click(|_, _, cx| crate::updates::download(cx))
            }
            .into_any_element(),
            button("update-skip", "Skip this version", false)
                .on_click(|_, _, cx| crate::updates::skip(cx))
                .into_any_element(),
        ],
        Some(Step::Downloading { .. }) => vec![],
        Some(Step::Ready) => vec![
            button(
                "update-restart",
                if crate::updates::staged_is_folder(cx) {
                    "Show in folder"
                } else {
                    "Restart to update"
                },
                true,
            )
            .on_click(|_, _, cx| crate::updates::restart(cx))
            .into_any_element(),
        ],
        Some(Step::Deferred) => vec![
            button("update-restart-now", "Restart now", true)
                .on_click(|_, _, cx| crate::updates::restart_now(cx))
                .into_any_element(),
            button("update-cancel-defer", "Cancel", false)
                .on_click(|_, _, cx| crate::updates::cancel_deferred(cx))
                .into_any_element(),
        ],
        Some(Step::Failed(_)) => vec![
            // The one retry: the pill has none of its own.
            button("update-retry", "Try again", true)
                .on_click(|_, _, cx| crate::updates::install(cx))
                .into_any_element(),
            button("update-page", "Release page", false)
                .on_click(|_, _, cx| crate::updates::download(cx))
                .into_any_element(),
        ],
    }
}

/// The popover: what's happening and every action that applies.
fn details(cx: &App) -> AnyElement {
    // The update went away while open (skipped, installed): nothing to say.
    let Some((tag, step)) = shown(cx) else {
        return div().into_any_element();
    };
    let theme = cx.theme();
    let title = nowrap_version(&headline(tag, step));
    let checking = checking(step);
    let progress = match step {
        Some(Step::Downloading {
            done,
            total: Some(t),
        }) if !checking => Some(percent(*done, *t)),
        _ => None,
    };
    let actions = actions(cx);
    v_flex()
        .w(POPOVER_W)
        .gap_2()
        .child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(ui::BODY)
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(title),
                )
                .children(progress.map(|p| {
                    div()
                        .text_size(ui::META)
                        .text_color(theme.muted_foreground)
                        .child(format!("{p}%"))
                }))
                // No percent to show while it checks: it turns instead, so it never looks stuck at 100%.
                .when(checking, |d| {
                    d.child(
                        ui::Spinner::new()
                            .size(px(14.))
                            .color(theme.muted_foreground),
                    )
                }),
        )
        // A plain bar, not the old kit's Progress: that animates every value change.
        .when_some(progress, |d, p| {
            d.child(
                div()
                    .h(px(4.))
                    .w_full()
                    .rounded_full()
                    .bg(theme.border)
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(ui::ink(theme, theme.info))
                            .w(relative(p as f32 / 100.)),
                    ),
            )
        })
        .when_some(note(cx), |d, e| {
            d.child(
                div()
                    .id("update-note")
                    .role(gpui::accesskit::Role::Label)
                    .aria_label(e.clone())
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child(e),
            )
        })
        .when(!actions.is_empty(), |d| {
            d.child(h_flex().flex_wrap().justify_end().gap_1().children(actions))
        })
        .into_any_element()
}

/// `text` with each hyphen non-breaking, so a version (`0.1.9-nightly.20261204`) never wraps at its hyphen.
pub(super) fn nowrap_version(text: &str) -> String {
    text.replace('-', "\u{2011}")
}

/// What the popover's title and the pill's tooltip say about `tag` at `step`.
pub(crate) fn headline(tag: &str, step: Option<&Step>) -> String {
    let version = skyelab_core::update::display_version(tag);
    let version = if skyelab_core::update::is_nightly(tag) {
        format!("Nightly {version}")
    } else {
        version.to_owned()
    };
    match step {
        None => format!("SkyeLab {version} is available"),
        Some(Step::Downloading { done, total }) if total.is_some_and(|t| *done >= t) => {
            format!("Checking {version}…")
        }
        Some(Step::Downloading { .. }) => format!("Downloading {version}"),
        Some(Step::Ready) => format!("SkyeLab {version} is ready"),
        Some(Step::Deferred) => format!("Updating to {version} when idle"),
        Some(Step::Failed(_)) => format!("Couldn't update to {version}"),
    }
}
