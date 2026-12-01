//! The workspace's bottom status bar.

use super::{OpenDevices, Workspace};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::TestSupportExt as _;
use crate::ui::h_flex;
use gpui::{AnimationExt as _, Context, IntoElement, div, prelude::*};

impl Workspace {
    pub(super) fn render_status(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // The visible thread or draft decides: the selected project can differ (one just added, the scope narrowed).
        let shown = match &self.page {
            super::center::Page::Thread(view) => view.upgrade(),
            _ => None,
        };
        let (badge, folder) = match shown {
            Some(view) => {
                let v = view.read(cx);
                (v.account_badge(), v.cwd.clone())
            }
            None => (
                match (&self.account_id, &self.account) {
                    (Some(id), Some(label)) => ui::AccountBadge::new(id.clone(), label.clone()),
                    _ => ui::AccountBadge::unbound(),
                },
                self.folder.clone(),
            ),
        };
        let account_a11y = format!(
            "Account: {}",
            badge.label().map_or("No account", |l| l.as_ref())
        );
        let folder = ui::short_path(&folder, dirs::home_dir().as_deref());
        let theme = cx.theme();
        let account = Button::new("status-account")
            .ghost()
            .xsmall()
            .accessibility_label(account_a11y)
            .accessibility_description("Opens accounts and folder bindings")
            .accessibility_id("status-account")
            .tooltip("Accounts and folder bindings")
            .child(badge.chip())
            .on_click(|_, window, cx| {
                let accounts = super::OpenSettingsSection {
                    section: crate::settings::Section::Accounts,
                };
                crate::workspace::dispatch(Box::new(accounts), window, cx)
            });
        let remote = self.is_remote();
        let devices_shown = self.devices_shown(cx);
        // Debug mode on: a chip that shows or hides the overlay (docs/debugging.md).
        let debug = skyelab_core::debug::enabled().then(|| {
            Button::new("status-debug")
                .ghost()
                .xsmall()
                .label("Debug")
                .tooltip("Debug mode is on: show or hide the overlay")
                .on_click(|_, window, cx| {
                    crate::workspace::dispatch(Box::new(super::ToggleDebugOverlay), window, cx)
                })
        });
        div()
            .id("status-bar")
            .debug_selector(|| "status-bar".into())
            .role(gpui::accesskit::Role::Toolbar)
            .aria_label("Status bar")
            .accessibility_id("status-bar")
            .relative()
            .w_full()
            .flex_shrink_0()
            .child(
                ui::StatusBar::new()
                    .left(
                        h_flex()
                            .min_w_0()
                            .gap_3()
                            .text_size(ui::META)
                            .children(self.render_env_badge(cx))
                            .when(!remote, |el| {
                                el.child(
                                    div()
                                        .id("status-path")
                                        .role(gpui::accesskit::Role::Label)
                                        .aria_label(folder.clone())
                                        .min_w_0()
                                        .truncate()
                                        .text_color(theme.muted_foreground)
                                        .child(folder)
                                        .test_support(),
                                )
                            })
                            .children(self.store_error.clone().map(|e| {
                                let msg = format!("Store error: {e}");
                                div()
                                    .id("store-error")
                                    .role(gpui::accesskit::Role::Alert)
                                    .aria_label(msg.clone())
                                    .text_color(crate::ui::ink(theme, theme.danger))
                                    .child(msg)
                            })),
                    )
                    .right(h_flex().children(debug))
                    .right(
                        Button::new("status-devices")
                            .ghost()
                            .xsmall()
                            .label("Devices")
                            .toggled(devices_shown)
                            .selected(devices_shown)
                            .tooltip_with_action(
                                "iOS Simulators and Android emulators",
                                &OpenDevices,
                                Some(super::CONTEXT),
                            )
                            .on_click(|_, window, cx| {
                                crate::workspace::dispatch(Box::new(OpenDevices), window, cx)
                            }),
                    )
                    .right(
                        h_flex()
                            .flex_shrink_0()
                            .gap_2()
                            .children(self.render_remote_status(cx))
                            // The account never gives way (#69): the path on the left truncates first.
                            .when(!remote, |el| el.child(div().flex_shrink_0().child(account))),
                    ),
            )
            .children(self.settings_open.then(|| self.rail_scrim(cx)))
    }

    /// Settings' backdrop over the status bar's part under the rail: the modal's own starts right of the rail, which
    /// stays clickable, but the bar runs under it.
    fn rail_scrim(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .id("settings-backdrop-rail")
            .debug_selector(|| "settings-backdrop-rail".into())
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w(ui::RAIL_W)
            .bg(cx.theme().overlay)
            .occlude()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, window, cx| this.close_settings(window, cx)),
            )
            .with_animation(
                "settings-backdrop-rail-in",
                gpui::Animation::new(ui::motion::FADE_FAST).with_easing(ui::motion::ease_out_quad),
                |el, t| el.opacity(t),
            )
    }
}
