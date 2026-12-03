//! Slim left navigation rail on the far left of the main window.

use super::center::Page;
use super::details_panel::{AccountUsage, limit_text};
use super::gh_pages::{Kind as GhKind, OpenIssues, OpenPullRequests};
use super::{CONTEXT, OpenBots, OpenHome, OpenScheduledTasks, OpenSettings, OpenUsage, Workspace};
use crate::ui::dock::DockPlacement;
use crate::ui::v_flex;
use crate::ui::{self, Button, SkyeIcon};
use crate::ui::{ActiveTheme as _, Theme};
use gpui::{Action, App, Context, IntoElement, SharedString, div, prelude::*, px};

/// Which primary destination in the left rail is currently active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RailItem {
    Home,
    Bots,
    PullRequests,
    Issues,
    Scheduled,
    Usage,
    Settings,
}

/// Severity of the live usage status dot shown on the Usage rail button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UsageAlert {
    /// Any account has a non-reset window at >= 75%.
    Low,
    /// Any account is actively rate-limited or has a non-reset window at >= 90%.
    Critical,
}

/// Evaluates loaded account usage readings at `now_ms` to decide if the Usage rail button shows a live status dot.
pub(super) fn usage_alert(usage: &[AccountUsage], now_ms: i64) -> Option<UsageAlert> {
    let now_s = now_ms / 1000;
    let mut alert = None;
    for account in usage {
        if limit_text(account.limited, account.limited_ms, now_ms).is_some() {
            return Some(UsageAlert::Critical);
        }
        for window in &account.windows {
            if window.is_reset(now_s) {
                continue;
            }
            if window.used >= 0.9 {
                return Some(UsageAlert::Critical);
            }
            if window.used >= 0.75 {
                alert = Some(UsageAlert::Low);
            }
        }
    }
    alert
}

/// The rail's icon for `item`: Settings' own for the two places that open there.
pub(super) fn rail_icon(item: RailItem) -> SkyeIcon {
    match item {
        RailItem::Home => SkyeIcon::Home,
        RailItem::Bots => SkyeIcon::Bot,
        RailItem::PullRequests => SkyeIcon::GitPullRequest,
        RailItem::Issues => SkyeIcon::CircleDot,
        RailItem::Scheduled => SkyeIcon::Clock,
        RailItem::Usage => SkyeIcon::ChartPie,
        RailItem::Settings => SkyeIcon::Settings,
    }
}

fn rail_button(
    id: &'static str,
    icon: SkyeIcon,
    tip: SharedString,
    action: Box<dyn Action>,
    selected: bool,
    theme: &Theme,
) -> Button {
    Button::new(id)
        .debug_selector(move || id.into())
        .ghost()
        .medium()
        .square()
        .icon(icon)
        .role(gpui::Role::Tab)
        .selected(selected)
        .accessibility_selected(selected)
        .tooltip(tip)
        .when(selected, |b| {
            b.bg(theme.sidebar_accent)
                .border_color(theme.sidebar_border.opacity(0.7))
        })
        .on_click(move |_, window, cx| crate::workspace::dispatch(action.boxed_clone(), window, cx))
}

impl Workspace {
    pub(super) fn rail_active(&self, _cx: &App) -> RailItem {
        if self.settings_open {
            return RailItem::Settings;
        }
        match self.utility() {
            Some(super::settings_tab::Utility::Usage) => return RailItem::Usage,
            Some(super::settings_tab::Utility::Scheduled) => return RailItem::Scheduled,
            None => {}
        }
        match &self.page {
            Page::Bots => RailItem::Bots,
            Page::Github(GhKind::Prs) => RailItem::PullRequests,
            Page::Github(GhKind::Issues) => RailItem::Issues,
            Page::Welcome | Page::Thread(_) | Page::RemoteThread(_) | Page::Compare(_) => {
                RailItem::Home
            }
        }
    }

    pub(super) fn render_rail(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let active = self.rail_active(cx);
        let remote = self.is_remote();
        let sidebar_open = self.dock.read(cx).is_dock_open(DockPlacement::Left);
        let alert = usage_alert(&self.details.read(cx).usage, ui::now_ms());
        let dot_color = alert.map(|level| match level {
            UsageAlert::Low => theme.warning,
            UsageAlert::Critical => theme.danger,
        });
        // The dot says why in the tooltip.
        let usage_tip: SharedString = match alert {
            Some(UsageAlert::Critical) => "Usage · an account is at or near its limit".into(),
            Some(UsageAlert::Low) => "Usage · an account is past 75% of a limit".into(),
            None => "Usage".into(),
        };
        let usage_btn = div()
            .relative()
            .child(
                rail_button(
                    "rail-usage",
                    rail_icon(RailItem::Usage),
                    usage_tip,
                    Box::new(OpenUsage),
                    active == RailItem::Usage,
                    theme,
                )
                .disabled(remote),
            )
            .children(dot_color.map(|color| {
                div()
                    .debug_selector(|| "rail-usage-dot".into())
                    .absolute()
                    .top(px(4.))
                    .right(px(4.))
                    .size(px(6.))
                    .rounded_full()
                    .bg(color)
            }));

        let items = v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .items_center()
            .py_2()
            .gap_1()
            .border_r_1()
            .border_color(theme.sidebar_border)
            .child(rail_button(
                "rail-home",
                rail_icon(RailItem::Home),
                "Home".into(),
                Box::new(OpenHome),
                active == RailItem::Home,
                theme,
            ))
            .child(rail_button(
                "rail-bots",
                rail_icon(RailItem::Bots),
                "Bots".into(),
                Box::new(OpenBots),
                active == RailItem::Bots,
                theme,
            ))
            .child(
                rail_button(
                    "rail-prs",
                    rail_icon(RailItem::PullRequests),
                    "Pull requests".into(),
                    Box::new(OpenPullRequests),
                    active == RailItem::PullRequests,
                    theme,
                )
                .disabled(remote),
            )
            .child(
                rail_button(
                    "rail-issues",
                    rail_icon(RailItem::Issues),
                    "Issues".into(),
                    Box::new(OpenIssues),
                    active == RailItem::Issues,
                    theme,
                )
                .disabled(remote),
            )
            .child(
                rail_button(
                    "rail-scheduled",
                    rail_icon(RailItem::Scheduled),
                    "Scheduled tasks".into(),
                    Box::new(OpenScheduledTasks),
                    active == RailItem::Scheduled,
                    theme,
                )
                .disabled(remote),
            )
            .child(div().flex_1())
            .child(usage_btn)
            .child(
                rail_button(
                    "rail-settings",
                    rail_icon(RailItem::Settings),
                    "Settings".into(),
                    Box::new(OpenSettings),
                    active == RailItem::Settings,
                    theme,
                )
                .tooltip_with_action("Settings", &OpenSettings, Some(CONTEXT)),
            );

        v_flex()
            .id("rail")
            .role(gpui::accesskit::Role::Navigation)
            .aria_label("Primary navigation")
            .accessibility_id("rail")
            .debug_selector(|| "rail".into())
            .flex_shrink_0()
            .w(ui::RAIL_W)
            .h_full()
            .bg(theme.sidebar)
            .text_color(theme.sidebar_foreground)
            // macOS traffic lights span x=16..68 in TOP_ROW_H: keep this band free of icons and right border so
            // traffic lights rest on one uninterrupted surface matching either the open sidebar or collapsed header.
            .when(cfg!(target_os = "macos"), |d| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .w_full()
                        .h(ui::TOP_ROW_H)
                        .when(sidebar_open, |s| s.bg(theme.sidebar))
                        .when(!sidebar_open, |s| {
                            s.bg(theme.background)
                                .border_b_1()
                                .border_color(theme.border)
                        }),
                )
            })
            .child(items)
    }
}
