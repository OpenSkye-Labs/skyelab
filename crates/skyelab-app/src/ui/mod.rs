//! The app's side of SkyeLab's UI kit (`crates/skyelab-ui`): the kit is re-exported here, so app code keeps its
//! `crate::ui::` paths, plus the pieces that name app code (the UI Gallery, the terminal's theme colors) and their tests.

/// Turn durations: the one format, shared with the turn line (#288).
pub use skyelab_agent::timeline::cards::elapsed;
pub use skyelab_ui::*;

pub mod gallery;

/// The kit's theme families, plus the terminal's colors (the kit doesn't depend on skyelab-terminal).
pub mod themes {
    use gpui::Hsla;
    use skyelab_ui::theme_load::parse_color;
    pub use skyelab_ui::themes::*;

    /// The family's terminal colors: each theme's `terminal.ansi`, 16 hex colors.
    pub fn ansi(f: &Family) -> Option<skyelab_terminal::AnsiColors> {
        let file: serde_json::Value = serde_json::from_str(f.json).ok()?;
        let theme = |mode: &str| -> Option<[Hsla; 16]> {
            let t = file["themes"]
                .as_array()?
                .iter()
                .find(|t| t["mode"] == mode)?;
            let list = t["terminal.ansi"].as_array()?;
            let colors: Vec<Hsla> = list
                .iter()
                .filter_map(|c| parse_color(c.as_str()?))
                .collect();
            colors.try_into().ok()
        };
        Some(skyelab_terminal::AnsiColors {
            light: theme("light")?,
            dark: theme("dark")?,
        })
    }
}

/// The kit's [`skyelab_ui::install_theme`], with the terminal's colors written each time a family is shown.
pub fn install_theme(cx: &mut gpui::App) -> anyhow::Result<()> {
    cx.set_global(themes::OnShow(|f, cx| {
        // Every family has them (`terminal_colors_test`); a broken file keeps the last family's.
        if let Some(colors) = themes::ansi(f) {
            cx.set_global(colors);
        }
    }));
    skyelab_ui::install_theme(cx)
}

/// The kit's test helpers, with a `setup` that installs the themes through the app's [`install_theme`], as the app
/// starts, so the terminal's colors are there too.
#[cfg(test)]
pub mod test_support {
    pub use skyelab_ui::test_support::*;

    pub fn setup(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            super::install_theme(cx).expect("the bundled themes parse");
            super::bind_keys(cx);
        });
    }

    /// What a screen reader user can't tell apart (#106, #125, #157), among the shown controls: two controls with
    /// one role and name, a control named only by its value ("Opus", "Ask"), and a group-like node with no name. Text nodes (`Label`) may repeat.
    /// A dropdown showing its value without a name is the static audit's (`a11y_audit_test`).
    pub fn name_problems(snaps: &[ElementSnapshot]) -> Vec<String> {
        use gpui::accesskit::Role;
        let mut seen = std::collections::BTreeMap::<(String, String), usize>::new();
        let mut problems = Vec::new();
        for s in snaps.iter().filter(|s| !s.hidden()) {
            // macOS reads these as AXGroup: unnamed, a screen reader hears an empty group (#201).
            let grouping = matches!(
                s.role(),
                Some(Role::Group | Role::Paragraph | Role::ListItem | Role::Document)
            );
            if grouping && s.label().is_none_or(str::is_empty) {
                problems.push(format!(
                    "UNNAMED_GROUP: {:?} at {:?}",
                    s.role(),
                    s.path().last()
                ));
            }
            let (Some(role), Some(label)) = (s.role(), s.label()) else {
                continue;
            };
            if role == Role::Label {
                continue;
            }
            *seen
                .entry((format!("{role:?}"), label.to_owned()))
                .or_default() += 1;
            if s.value().is_some_and(|v| !v.is_empty() && v == label) {
                problems.push(format!(
                    "VALUE_ONLY: {role:?} named only by its value {label:?}"
                ));
            }
        }
        problems.extend(
            seen.into_iter()
                .filter(|(_, n)| *n > 1)
                .map(|((role, label), n)| format!("SAME_NAME: {n}× {role} {label:?}")),
        );
        problems
    }
}

#[cfg(test)]
mod a11y_audit_test;
#[cfg(test)]
mod a11y_test;
#[cfg(test)]
mod dialog_keymap_reload_test;
#[cfg(test)]
mod gallery_test;
#[cfg(test)]
mod os_notification_test;
#[cfg(test)]
mod terminal_colors_test;
#[cfg(test)]
mod text_input_context_test;
