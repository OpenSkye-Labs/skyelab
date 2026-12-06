//! The sidebar footer's update control (T3's idle "Check for updates" button): the update pill when there is an
//! update, else an icon button that runs Check for Updates and says how the last check went.

use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::{Icon, h_flex};
use crate::updates::{UpdateStatus, Updates};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, EntityId, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, Window, div,
};

/// What the footer's check button says when no update is shown (T3's idle "Check for updates"); `None` while the
/// pill has an offer or an install to show.
#[derive(Debug, PartialEq)]
pub(super) struct CheckLook {
    /// The accessible name: the state, then what a click does.
    pub name: String,
    pub tip: String,
    pub icon: SkyeIcon,
    pub failed: bool,
    /// Checking: a spinner, and clicks do nothing.
    pub busy: bool,
}

pub(super) fn check_look(status: &UpdateStatus) -> Option<CheckLook> {
    let plain = |name: &str, icon| CheckLook {
        name: name.into(),
        tip: name.into(),
        icon,
        failed: false,
        busy: false,
    };
    Some(match status {
        UpdateStatus::Idle | UpdateStatus::NoRelease => {
            plain("Check for updates", SkyeIcon::RefreshCw)
        }
        UpdateStatus::Checking => CheckLook {
            busy: true,
            ..plain("Checking for updates…", SkyeIcon::Loader)
        },
        UpdateStatus::UpToDate => {
            plain("SkyeLab is up to date. Check again", SkyeIcon::CircleCheck)
        }
        UpdateStatus::Failed(e) => CheckLook {
            tip: format!("Couldn't check for updates: {e}. Click to try again."),
            failed: true,
            ..plain(
                "Couldn't check for updates. Try again",
                SkyeIcon::CircleAlert,
            )
        },
        UpdateStatus::Available { .. } | UpdateStatus::Updating { .. } => return None,
    })
}

/// The footer's update control at the row's end: the pill when there is an update, else the check button (which
/// runs Check for Updates).
pub(super) fn control(view: EntityId, window: &mut Window, cx: &mut App) -> AnyElement {
    if let Some(pill) = super::update_notice::pill(view, window, cx) {
        return pill;
    }
    let idle = UpdateStatus::Idle;
    let status = cx.try_global::<Updates>().map_or(&idle, |u| &u.status);
    let Some(look) = check_look(status) else {
        return div().flex_1().into_any_element();
    };
    let theme = cx.theme();
    let icon =
        Icon::new(look.icon).when(look.failed, |i| i.text_color(ui::ink(theme, theme.danger)));
    h_flex()
        .flex_1()
        .justify_end()
        .child(
            Button::new("sidebar-update-check")
                .debug_selector(|| "sidebar-update-check".into())
                .ghost()
                .icon(icon)
                .loading(look.busy)
                .accessibility_label(look.name)
                .tooltip(look.tip)
                .on_click(|_, _, cx| crate::updates::check(true, cx)),
        )
        .into_any_element()
}
