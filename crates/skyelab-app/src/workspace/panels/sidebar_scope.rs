//! The sidebar's project scope button (T3's project combobox).

use super::sidebar::ScopeMenu;
use super::*;
use crate::ui::SkyeIcon;

/// The project scope filter (T3's project combobox): All, each project as a check row, each project's menu, and
/// Add project.
pub(super) fn scope_button(scope: ScopeMenu, focus: &FocusHandle) -> impl IntoElement {
    let (filtered, focus) = (scope.filtered(), focus.clone());
    Button::new("sidebar-scope")
        .ghost()
        .small()
        .icon(SkyeIcon::Filter)
        .selected(filtered)
        .tooltip("Projects")
        .dropdown_menu(move |mut menu, window, cx| {
            menu = menu
                .action_context(focus.clone())
                .min_w(gpui::px(220.))
                .menu_with_check(
                    "All projects",
                    !scope.filtered(),
                    Box::new(super::super::ShowAllProjects),
                )
                .separator();
            for p in &scope.projects {
                let toggle = super::super::ToggleProjectScope { id: p.id };
                menu = menu.menu_with_check(p.name.clone(), p.checked, Box::new(toggle));
            }
            if !scope.projects.is_empty() {
                let projects = scope.projects.clone();
                menu = menu.separator().submenu(
                    "Manage projects",
                    window,
                    cx,
                    move |mut menu, window, cx| {
                        for p in &projects {
                            let entries = super::super::manage::project_menu(p.id);
                            menu =
                                menu.submenu(p.name.clone(), window, cx, move |mut menu, _, _| {
                                    for (label, action) in &entries {
                                        menu = menu.menu(label.clone(), action.boxed_clone());
                                    }
                                    menu
                                });
                        }
                        menu
                    },
                );
            }
            // No icon: the check rows above have none, so one would push this label out of line.
            menu.separator()
                .menu("Add project", Box::new(super::super::AddProject))
        })
}
