//! The sidebar's rows: a flat list's thread row (title, reply preview, meta line) and the plain row (remote projects
//! and their threads).

use super::sidebar::{Ask, RowAccount, RowMarks, SidebarItem, SidebarSection, SnoozeMenu};
use super::sidebar_a11y::{plain_label, shelf_name, thread_label};
use super::sidebar_badges::{group_badge, scheduled_badge};
use super::sidebar_meta::{
    MetaWidth, account_named, account_readable, branch_icon_width, meta_floors, meta_width,
    shares_line,
};
use super::sidebar_snooze::hover_actions;
use super::*;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::color::mix_oklab;
use crate::workspace::dispatch;
use gpui::AnyElement;
use skyelab_core::snooze;

#[cfg(test)]
#[path = "sidebar_spinner_test.rs"]
mod spinner_tests;

fn working(status: ui::Status) -> bool {
    matches!(status, ui::Status::Starting | ui::Status::Running)
}

/// A status badge's glyph: Working's turns (`ui::Spinner`, which repaints only itself), the others stand still.
fn status_icon(icon: SkyeIcon, color: gpui::Hsla, working: bool) -> AnyElement {
    if working {
        ui::Spinner::new()
            .icon(icon)
            .size(gpui::rems(0.75))
            .color(color)
            .into_any_element()
    } else {
        Icon::new(icon)
            .size_3()
            .text_color(color)
            .into_any_element()
    }
}

pub(super) fn section_button(s: &SidebarSection) -> Option<Button> {
    s.button.as_ref().map(|(label, action)| {
        let action = action.boxed_clone();
        Button::new(SharedString::from(format!("section-{}", s.title)))
            .ghost()
            .xsmall()
            .icon(SkyeIcon::Plus)
            .label(label.clone())
            .on_click(move |_, window, cx| dispatch(action.boxed_clone(), window, cx))
    })
}

/// How the list draws its rows now: whether rows show their hover card, and whether a search is on (rows then show
/// their matched line).
#[derive(Clone)]
pub(super) struct RowLook {
    pub cards: bool,
    pub searching: bool,
    /// The sidebar clock's now (ms): times and timers are drawn against it.
    pub now: i64,
    /// The meta line's width last frame, which decides whether the account keeps its name (#184).
    pub meta: MetaWidth,
}

/// Where a thread's title starts, so it lines up under its project's name (T3's `ps-9`): row padding + monogram + gap.
pub(super) const THREAD_INDENT: f32 = 36.;

pub(super) fn sidebar_row(
    item: &SidebarItem,
    marks: Option<&RowMarks>,
    indent: bool,
    look: RowLook,
    snooze: &SnoozeMenu,
    window: &gpui::Window,
    theme: &crate::ui::Theme,
) -> AnyElement {
    let RowLook {
        cards,
        searching,
        now,
        meta,
    } = look;
    let row = if item.project.is_some() {
        thread_row(item, marks, searching, snooze, (now, &meta), window, theme)
    } else {
        plain_row(item, marks, indent, now, theme)
    };
    let card = marks.and_then(|m| m.card.clone()).filter(|_| cards);
    let Some(menu) = marks.filter(|m| has_menu(m)) else {
        return super::sidebar_card::with_card(&item.id, row.test_support(), card);
    };
    let entries: Vec<(SharedString, Box<dyn Action>)> = menu
        .menu
        .iter()
        .map(|(l, a)| (l.clone(), a.boxed_clone()))
        .collect();
    // The sidebar draws the menu above its list: a context menu inside a list row opens but never paints.
    let (sidebar, shelf) = (snooze.sidebar.clone(), menu.shelf.clone());
    let row = row.on_mouse_down(gpui::MouseButton::Right, move |e, window, cx| {
        cx.stop_propagation();
        let entries = entries
            .iter()
            .map(|(l, a)| (l.clone(), a.boxed_clone()))
            .collect();
        let shelf = shelf.clone();
        let _ = sidebar.update(cx, |s, cx| {
            s.open_row_menu(entries, shelf, e.position, window, cx)
        });
    });
    super::sidebar_card::with_card(&item.id, row.test_support(), card)
}

/// Whether a right press on the row opens a menu.
fn has_menu(marks: &RowMarks) -> bool {
    !marks.menu.is_empty() || marks.shelf.is_some()
}

/// A flat list's thread row, after T3's: the title with its status or time, then a meta line with the project, the
/// account its folder is bound to (SkyeLab's point), the pull request and the branch. While searching, the matched
/// line (or the last reply) sits between them in two muted lines, saying why the row matched; otherwise rows stay two
/// lines tall, as T3's have no reply preview.
fn thread_row(
    item: &SidebarItem,
    marks: Option<&RowMarks>,
    searching: bool,
    snooze: &SnoozeMenu,
    (now, meta): (i64, &MetaWidth),
    window: &gpui::Window,
    theme: &crate::ui::Theme,
) -> gpui::Stateful<gpui::Div> {
    let action = item.action.boxed_clone();
    let empty = RowMarks::default();
    let marks = marks.unwrap_or(&empty);
    let (pinned, unread) = (marks.pinned, marks.unread);
    let project = item.project.clone().unwrap_or_default();
    let snoozed = marks.shelf.as_ref().and_then(|s| s.snoozed_until);
    let running = item.status.is_some_and(working);
    let status = if let Some(ask) = marks.ask {
        // T3's colors: amber for a permission, indigo for a question, violet for a plan.
        let (icon, color) = match ask {
            Ask::Approval => (SkyeIcon::TriangleAlert, theme.warning),
            Ask::Input => (
                SkyeIcon::MessageCircle,
                mix_oklab(theme.blue, theme.magenta, 0.7),
            ),
            Ask::Plan => (
                SkyeIcon::ClipboardList,
                mix_oklab(theme.magenta, theme.blue, 0.6),
            ),
        };
        Some((icon, ask.label().into(), color, false))
    } else if let Some(until) = snoozed.filter(|_| !running) {
        // T3's alarm clock: asleep shows when it wakes; woke (passed, not opened yet) says so.
        if snooze::is_woke(Some(until), now) {
            Some((SkyeIcon::AlarmClock, "Woke".into(), theme.warning, false))
        } else {
            let when = snooze::wake_label(until, now).into();
            Some((SkyeIcon::AlarmClock, when, theme.info, false))
        }
    } else if let Some((icon, word)) = item.status.and_then(ui::Status::badge) {
        let color = item
            .status
            .map_or(theme.muted_foreground, |s| s.color(theme));
        // T3's working timer: how long the turn has run.
        let word: SharedString = match marks.started_ms {
            Some(at) => format!("{word} {}", ui::elapsed(now - at)).into(),
            None => word.into(),
        };
        Some((icon, word, color, running))
    } else {
        // T3's "Done": a finished turn nobody has looked at yet.
        unread.then_some((SkyeIcon::CircleCheck, "Done".into(), theme.success, false))
    };
    let right = match status {
        Some((icon, word, color, spin)) => h_flex()
            .flex_shrink_0()
            .gap_1()
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(ui::ink(theme, color))
            .child(status_icon(icon, color, spin))
            .child(word)
            .into_any_element(),
        // Moved on without a reload by the sidebar's clock (`sidebar_clock.rs`).
        None => div()
            .flex_shrink_0()
            .text_color(theme.muted_foreground)
            .children(item.updated_ms.map(|t| ui::ago(now, t)))
            .into_any_element(),
    };
    let account = match &item.account {
        // Without the provider: the meta line is narrow, and the label names the login.
        Some(RowAccount::Bound(acc)) => {
            Some(ui::AccountBadge::new(acc.id.clone(), acc.label.clone()))
        }
        Some(RowAccount::Unbound) => Some(ui::AccountBadge::unbound()),
        Some(RowAccount::Hidden) | None => None,
    };
    // The account keeps a readable name where the line holds it beside the other items at their floors, else its
    // dot alone (#184); the row's hover card and accessible name keep the whole name.
    let readable = account
        .as_ref()
        .map(|b| account_readable(&b.name(), window));
    let named = readable
        .is_none_or(|r| account_named(meta.get(marks.nested), meta_floors(item, marks, window), r));
    let account = account.map(|b| b.dot_only(!named));
    let muted = theme.muted_foreground;
    let selector = format!("row-{}", item.id);
    let group = SharedString::from(format!("hover-{}", item.id));
    let menu_open = marks
        .shelf
        .as_ref()
        .is_some_and(|s| snooze.open.as_ref().is_some_and(|o| o.0 == s.id));
    let actions = marks
        .shelf
        .clone()
        .map(|s| hover_actions(s, &shelf_name(item, marks, &project), snooze, now, theme));
    // On hover (or with its menu open) the buttons take the status's place in the layout, so the title gives them
    // room and ends in "…" (#104); drawn over it, they cut its letters with no ellipsis.
    let shelf_id = marks.shelf.as_ref().map(|s| s.id);
    let hovered = shelf_id.is_some() && snooze.hovered == shelf_id;
    let right = h_flex().text_size(ui::META).map(|el| match actions {
        Some(a) if hovered || menu_open => {
            let fill = if item.selected {
                theme.sidebar_accent
            } else {
                theme.sidebar_accent.opacity(0.7)
            };
            el.child(a.pl_1().rounded(ui::RADIUS_MD).bg(fill))
        }
        // Not hovered: still in the accessibility tree (pressable by name), drawn nowhere and taking no room.
        Some(a) => el
            .relative()
            .child(right)
            .child(div().absolute().right_0().top_0().invisible().child(a)),
        None => el.child(right),
    });
    let track_hover = shelf_id.map(|id| {
        let sidebar = snooze.sidebar.clone();
        move |on: &bool, _: &mut gpui::Window, cx: &mut gpui::App| {
            let on = *on;
            let _ = sidebar.update(cx, |s, cx| {
                let next = if on {
                    Some(id)
                } else {
                    s.snooze.hovered.filter(|h| *h != id)
                };
                if s.snooze.hovered != next {
                    s.snooze.hovered = next;
                    cx.notify();
                }
            });
        }
    });
    let a11y_label = thread_label(item, &project, marks, unread);
    ui::row_surface(v_flex(), item.id.clone(), item.selected, theme)
        .aria_label(a11y_label)
        // macOS: AXShowMenu opens the row menu (skyelab_ax_sys::patch_nodes), as on Files rows (#157); offered only
        // when the row has the menu `sidebar_row` opens on a right press.
        .accessibility_id(format!(
            "{}thread-row-{}",
            if has_menu(marks) {
                ui::MENU_ID_PREFIX
            } else {
                ""
            },
            item.id
        ))
        .group(group.clone())
        .debug_selector(move || selector.clone())
        .py_1p5()
        .gap_0p5()
        .when(marks.nested, |this| this.pl(gpui::px(26.))) // under its group's row, inside the list
        .font_weight(gpui::FontWeight::NORMAL)
        .on_click(move |_, window, cx| dispatch(action.boxed_clone(), window, cx))
        .when_some(track_hover, |row, f| row.on_hover(f))
        .child(
            h_flex()
                .h(gpui::px(20.))
                .gap_1p5()
                .child(
                    div()
                        .debug_selector({
                            let id = item.id.clone();
                            move || format!("row-title:{id}")
                        })
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .when(item.selected || unread, |d| {
                            d.font_weight(gpui::FontWeight::MEDIUM)
                        })
                        .child(item.label.clone()),
                )
                .children(
                    marks
                        .group
                        .map(|(count, open, group)| group_badge(count, open, group, theme)),
                )
                .when(pinned, |this| {
                    this.child(Icon::new(SkyeIcon::Pin).size_3().text_color(muted))
                })
                .when(marks.scheduled, |this| this.child(scheduled_badge()))
                .child(right),
        )
        .children(
            marks
                .preview
                .clone()
                .filter(|_| searching)
                .map(|(p, words)| super::sidebar_preview::preview(p, words, muted, theme)),
        )
        .child(
            h_flex()
                .h(gpui::px(18.))
                .min_w_0()
                .gap_1()
                .relative()
                .children(meta.recorder(marks.nested, snooze.sidebar.clone()))
                .text_size(ui::META)
                .text_color(muted)
                // Empty under a one-project filter, and left out under a comparison group's row, which names it:
                // every row would repeat it.
                .when(!project.is_empty() && !marks.nested, |el| {
                    let w = meta_width(&project, window);
                    el.child(ui::Monogram::new(&project)).child(
                        crate::workspace::shown_text::label(
                            format!("row-project:{}", item.id),
                            project,
                        )
                        .map(|l| shares_line(l, gpui::px(0.), w, 1., gpui::px(120.)))
                        .text_ellipsis(),
                    )
                })
                .children(marks.machine.clone().map(|m| {
                    h_flex()
                        .flex_shrink_0()
                        .max_w(gpui::px(96.))
                        .gap_0p5()
                        .child(Icon::new(SkyeIcon::Monitor).size_3().flex_shrink_0())
                        .child(div().min_w_0().truncate().child(m))
                }))
                .children(account.map(|badge| {
                    let floor = readable.filter(|_| named).unwrap_or(gpui::px(6.));
                    div()
                        .map(|d| super::sidebar_meta::gives_way(d, floor))
                        .max_w(gpui::px(112.))
                        .truncate()
                        .child(badge)
                }))
                .child(div().flex_1())
                .children(marks.pr.as_ref().map(|pr| {
                    use crate::workspace::pr_watch::{checks_look, state_look};
                    let (icon, color, _) = state_look(pr.state, theme);
                    // Checks only matter while the PR can still merge.
                    let checks = checks_look(pr.checks, theme)
                        .filter(|_| !pr.state.is_some_and(skyelab_git::PrState::is_done));
                    h_flex()
                        .flex_shrink_0()
                        .gap_0p5()
                        .text_color(color)
                        .child(Icon::new(icon).size_3())
                        .child(pr.label.clone())
                        .children(checks.map(|(icon, color, _)| {
                            Icon::new(icon).size_3().ml_0p5().text_color(color)
                        }))
                }))
                .children(marks.branch.clone().map(|b| {
                    // Branches that share a prefix (`feature/…`) differ after their last `/`: the row shows
                    // that part, cut at its start when even it doesn't fit (#104). The row's hover card and
                    // its accessible name have the whole branch.
                    let end = b
                        .rsplit_once('/')
                        .map_or(b.as_ref(), |(_, end)| end)
                        .to_owned();
                    let w = meta_width(&end, window);
                    h_flex()
                        .map(|el| shares_line(el, branch_icon_width(window), w, 4., gpui::px(56.)))
                        .gap_0p5()
                        .child(Icon::new(SkyeIcon::GitBranch).size_3().flex_shrink_0())
                        .child(
                            crate::workspace::shown_text::label(
                                format!("row-branch:{}", item.id),
                                end,
                            )
                            .min_w_0()
                            .text_ellipsis_start(),
                        )
                })),
        )
}

fn plain_row(
    item: &SidebarItem,
    marks: Option<&RowMarks>,
    indent: bool,
    now: i64,
    theme: &crate::ui::Theme,
) -> gpui::Stateful<gpui::Div> {
    let action = item.action.boxed_clone();
    let is_project = item.account.is_some();
    let (pinned, unread) = marks.map_or((false, false), |m| (m.pinned, m.unread));
    let scheduled = marks.is_some_and(|m| m.scheduled);
    // A project row is never lifted (T3 keeps project headers flat): a selected one is only set in medium weight.
    let a11y_label = plain_label(item);
    ui::row(item.id.clone(), item.selected && !is_project, theme)
        .aria_label(a11y_label)
        .when(item.selected && is_project, |this| {
            this.aria_selected(true)
                .font_weight(gpui::FontWeight::MEDIUM)
        })
        .on_click(move |_, window, cx| dispatch(action.boxed_clone(), window, cx))
        .when(indent, |this| this.pl(gpui::px(THREAD_INDENT)))
        .when(is_project, |this| {
            this.child(ui::Monogram::new(&item.label))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .when(unread, |d| d.font_weight(gpui::FontWeight::MEDIUM))
                .child(item.label.clone()),
        )
        .when(pinned, |this| {
            this.child(
                Icon::new(SkyeIcon::Pin)
                    .size_3()
                    .text_color(theme.muted_foreground),
            )
        })
        .when(scheduled, |this| this.child(scheduled_badge()))
        // T3's unread dot: a finished turn nobody has looked at yet.
        .when(unread, |this| this.child(ui::StatusDot::new(theme.info)))
        .children(item.account.as_ref().and_then(|a| {
            let badge = match a {
                RowAccount::Bound(acc) => ui::AccountBadge::new(acc.id.clone(), acc.label.clone()),
                RowAccount::Unbound => ui::AccountBadge::unbound(),
                RowAccount::Hidden => return None,
            };
            Some(div().flex_shrink_0().max_w(gpui::px(104.)).child(badge))
        }))
        .children(match item.status.and_then(ui::Status::badge) {
            Some((icon, word)) => {
                let color = item
                    .status
                    .map_or(theme.muted_foreground, |s| s.color(theme));
                Some(
                    h_flex()
                        .flex_shrink_0()
                        .gap_1()
                        .text_size(ui::META)
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(ui::ink(theme, color))
                        .child(status_icon(icon, color, item.status.is_some_and(working)))
                        .child(word)
                        .into_any_element(),
                )
            }
            // shortcut: the time is computed when the sidebar draws, so an idle sidebar shows it as of its last redraw;
            // add a minute timer if stale times get noticed.
            None => item.updated_ms.map(|t| {
                div()
                    .flex_shrink_0()
                    .text_size(ui::META)
                    .font_weight(gpui::FontWeight::NORMAL)
                    .text_color(theme.muted_foreground)
                    .child(ui::ago(now, t))
                    .into_any_element()
            }),
        })
}
