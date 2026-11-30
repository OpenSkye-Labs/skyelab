//! Settings → Folder bindings: Remove binding with an Undo toast, and each row's note on a redundant or broad
//! binding (#40).

use super::*;
use crate::ui;
use skyelab_core::BindingNote;

impl Settings {
    /// The binding notes, on each save and when the projects change, not per keystroke: they resolve every
    /// project against every binding.
    pub(crate) fn refresh_notes(&mut self) {
        let projects: Vec<PathBuf> = self.projects.iter().map(|(_, p)| p.clone()).collect();
        self.notes = self
            .config
            .binding_notes(&projects, dirs::home_dir().as_deref());
    }

    /// Removes the binding at once (from the file as it is on disk) and offers Undo, which puts back that exact
    /// binding, confirmed snapshot and place included, so Undo can never re-confirm a stale binding.
    pub(super) fn remove_binding(
        &mut self,
        a: &RemoveBinding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut removed = None;
        let path = a.path.clone();
        let ok = self.apply(
            |c| {
                removed = c
                    .bindings
                    .iter()
                    .position(|b| b.path == path)
                    .map(|i| (i, c.bindings[i].clone()));
                c.remove_binding(&path)
            },
            window,
            cx,
        );
        let Some((at, binding)) = removed.filter(|_| ok) else {
            return;
        };
        let name = folder_name(&binding.path);
        let view = cx.entity().downgrade();
        // The toast stays only while Undo would still work (#67), judged as Undo judges it and against the file as it
        // is now: the workspace (Add project, a handoff) binds folders without telling this page.
        let live = {
            let (view, binding) = (view.clone(), binding.clone());
            move |cx: &gpui::App| {
                view.upgrade().is_some_and(|v| {
                    let v = v.read(cx);
                    let now = match &v.path {
                        Some(path) => AccountsConfig::load(path).ok(),
                        None => Some(v.config.clone()),
                    };
                    now.is_some_and(|mut c| c.restore_binding(at, binding.clone()).is_ok())
                })
            }
        };
        let toast = ui::toast::Toast::new(format!("Removed binding for {name}"))
            .action("Undo", move |window, cx| {
                let binding = binding.clone();
                let _ = view.update(cx, |this, cx| {
                    this.apply(|c| c.restore_binding(at, binding), window, cx);
                });
            })
            .live_while(live);
        ui::toast::push(window, toast, cx);
    }
}

fn folder_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// What a row says about `note`, in one sentence.
pub(super) fn note_text(note: &BindingNote) -> String {
    match note {
        BindingNote::Redundant { under } => format!(
            "Redundant: {} already binds this folder to the same account.",
            ui::short_path(under, dirs::home_dir().as_deref())
        ),
        BindingNote::Broad { home, projects } => {
            let whole = if *home {
                "Binds your whole home folder: every folder in it runs on this account unless a deeper binding says otherwise."
            } else {
                ""
            };
            if projects.is_empty() {
                return whole.into();
            }
            let mut names: Vec<String> = projects.iter().take(3).map(|p| folder_name(p)).collect();
            if projects.len() > 3 {
                names.push(format!("{} more", projects.len() - 3));
            }
            let n = projects.len();
            let covers = format!(
                "Also decides the account for {n} other project{}: {}.",
                if n == 1 { "" } else { "s" },
                names.join(", ")
            );
            [whole, &covers].join(" ").trim_start().to_string()
        }
    }
}
