//! The workspace's bottom status bar.

use super::{OpenDevices, Workspace};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::TestSupportExt as _;
use crate::ui::h_flex;
use gpui::{Context, IntoElement, SharedString, Window, div, prelude::*};

impl Workspace {
    pub(super) fn render_status(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // The visible thread or draft decides: the selected project can differ (one just added, the scope narrowed).
        let shown = match &self.page {
            super::center::Page::Thread(view) => view.upgrade(),
            _ => None,
        };
        let folder = match shown {
            Some(view) => view.read(cx).cwd.clone(),
            None => self.folder.clone(),
        };
        let folder_dir = folder.clone();
        let folder = ui::short_path(&folder, dirs::home_dir().as_deref());
        let theme = cx.theme();
        let devices_shown = self.devices_shown(cx);
        let terminal_shown = self
            .dock
            .read(cx)
            .is_dock_open(crate::ui::dock::DockPlacement::Bottom);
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
        let toggle = |id: &'static str,
                      icon: ui::SkyeIcon,
                      label: &'static str,
                      on: bool,
                      tip: &'static str,
                      action: Box<dyn gpui::Action>| {
            Button::new(id)
                .ghost()
                .xsmall()
                .icon(icon)
                .label(label)
                .toggled(on)
                .selected(on)
                .accessibility_label(label)
                .tooltip_with_action(tip, action.as_ref(), Some(super::CONTEXT))
                .on_click(move |_, window, cx| {
                    crate::workspace::dispatch(action.boxed_clone(), window, cx)
                })
        };
        let terminal = toggle(
            "status-terminal",
            ui::SkyeIcon::SquareTerminal,
            "Terminal",
            terminal_shown,
            "Toggle terminal",
            Box::new(super::ToggleBottomPanel),
        );
        let devices = toggle(
            "status-devices",
            ui::SkyeIcon::Smartphone,
            "Devices",
            devices_shown,
            "iOS Simulators and Android emulators",
            Box::new(OpenDevices),
        );
        let folder_name = std::path::Path::new(folder.as_str())
            .file_name()
            .map_or_else(|| folder.to_string(), |n| n.to_string_lossy().into_owned());
        let readable = super::panels::sidebar_meta::meta_width(
            &ui::shown_text::readable_prefix(&folder_name),
            window,
        );
        // Another machine's thread: its folder there and the machine, a label (no folder here to open in an editor).
        let remote = (self.remote_page_thread()).and_then(|v| v.read(cx).remote_folder(cx));
        let path_item = match remote {
            // Its folder unknown (it left that machine's list): the machine only, never a folder here.
            Some((path, machine)) => {
                let (shown, tip) = match &path {
                    Some(path) => {
                        let name = std::path::Path::new(path)
                            .file_name()
                            .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
                        (
                            format!("{name} · {machine}"),
                            format!("{path} on {machine}"),
                        )
                    }
                    None => (machine.to_string(), format!("On {machine}")),
                };
                h_flex()
                    .id("status-path")
                    .test_support()
                    .role(gpui::accesskit::Role::Label)
                    .aria_label(match &path {
                        Some(path) => format!("Folder: {path} on {machine}"),
                        None => format!("On {machine}"),
                    })
                    .tooltip({
                        move |window, cx| crate::ui::Tooltip::new(tip.clone()).build(window, cx)
                    })
                    .flex_shrink(1.)
                    .min_w_0()
                    .gap_1()
                    .px_1()
                    .text_size(ui::META)
                    .child(crate::ui::Icon::new(ui::SkyeIcon::Folder).size_3())
                    .child(
                        super::shown_text::label("status-path-text", shown)
                            .min_w(readable)
                            .text_ellipsis(),
                    )
                    .into_any_element()
            }
            None => Button::new("status-path")
                .ghost()
                .xsmall()
                .flex_shrink(1.)
                .icon(ui::SkyeIcon::Folder)
                .accessibility_label(format!("Folder: {folder}"))
                .accessibility_description("Opens the folder in your editor")
                .tooltip(format!("{folder}. Open in editor"))
                .child(
                    super::shown_text::label("status-path-text", folder_name)
                        .min_w(readable)
                        .text_ellipsis(),
                )
                // The folder it draws, which can differ from the one `OpenInEditor` picks (no project, a Compare page).
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_dir_in_editor(folder_dir.clone(), None, window, cx)
                }))
                .into_any_element(),
        };
        let divider = || {
            div()
                .flex_shrink_0()
                .w(gpui::px(1.))
                .h(gpui::px(12.))
                .bg(theme.border)
        };
        let ringed = self.status_ringed(window, cx);
        let ring = theme.ring;
        div()
            .id("status-bar")
            .debug_selector(|| "status-bar".into())
            .role(gpui::accesskit::Role::Toolbar)
            .aria_label("Status bar")
            .accessibility_id("status-bar")
            .test_support()
            .track_focus(&self.status_focus)
            // Tab reaches the bar last, after the rail, the docks and the page (#238).
            .tab_group()
            .tab_index(1)
            .relative()
            .w_full()
            .flex_shrink_0()
            .child(
                ui::StatusBar::new()
                    .left_floor(gpui::px(120.))
                    .left(
                        h_flex()
                            .min_w_0()
                            .gap_1()
                            .text_size(ui::META)
                            .child(path_item)
                            .children(self.store_error.clone().map(|e| {
                                let msg = format!("Store error: {e}");
                                div()
                                    .id("store-error")
                                    .role(gpui::accesskit::Role::Alert)
                                    .aria_label(msg.clone())
                                    .min_w_0()
                                    .text_color(crate::ui::ink(theme, theme.danger))
                                    .tooltip({
                                        let msg = SharedString::from(msg.clone());
                                        move |window, cx| {
                                            ui::Tooltip::new(msg.clone()).build(window, cx)
                                        }
                                    })
                                    .child(
                                        super::shown_text::label(
                                            "store-error-text",
                                            one_line(&msg),
                                        )
                                        .text_ellipsis(),
                                    )
                                    .test_support()
                            })),
                    )
                    .right(
                        h_flex()
                            .min_w_0()
                            .gap_1()
                            .children(debug)
                            .child(terminal)
                            .child(devices)
                            .child(divider())
                            .children(self.render_env_badge(cx))
                            .children(self.render_remote_status(cx)),
                    ),
            )
            // Last, so the bar's own fill doesn't paint over it.
            .when(ringed, |d| {
                d.child(
                    div()
                        .debug_selector(|| "status-ring".into())
                        .absolute()
                        .inset_0()
                        .border_2()
                        .border_color(ring),
                )
            })
    }
}

/// A status bar button with a dot and `text` of any length: it shrinks and cuts the text with "…" inside the bar
/// (#163). `name` and `tooltip` carry the whole text; the caller adds the click.
pub(super) fn status_item(
    id: &'static str,
    text: &str,
    name: String,
    tooltip: String,
    dot: gpui::Hsla,
) -> Button {
    Button::new(id)
        .ghost()
        .xsmall()
        .flex_shrink(1.)
        .min_w_0()
        .accessibility_label(name)
        .tooltip(tooltip)
        .child(
            h_flex()
                .min_w_0()
                .gap_1p5()
                .child(
                    div()
                        .flex_shrink_0()
                        .size(gpui::px(6.))
                        .rounded_full()
                        .bg(dot),
                )
                .child(
                    super::shown_text::label(format!("{id}-text"), one_line(text)).text_ellipsis(),
                ),
        )
}

/// `text` on one line: a line break (a TOML error's caret lines) would stack clipped lines in the bar with no "…".
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
impl Workspace {
    pub(crate) fn clear_shown_text() {
        super::shown_text::clear();
    }

    /// The newest text status bar item `id` was drawn with (its "…" included) and its width.
    pub(crate) fn shown_status_text(id: &str) -> Option<(String, gpui::Pixels)> {
        super::shown_text::shown(&format!("{id}-text"))
            .into_iter()
            .next()
    }
}
