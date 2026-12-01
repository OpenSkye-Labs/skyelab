//! "Import from T3 Code…": T3 Code's projects and threads, previewed and confirmed per folder, then written in the
//! background. Opened from Settings → Projects, onboarding's Import step and the palette. Nothing is bound until the
//! user confirms; a folder whose binding changed since the preview is left out.

use super::Workspace;
#[path = "import_t3_job.rs"]
pub(super) mod job;
#[path = "import_t3_view.rs"]
pub(super) mod view;

use anyhow::Result;
use gpui::{AppContext as _, Context, Entity, ParentElement as _, Window, actions};
use job::Outcome;
use skyelab_agent::import::t3::{self, Snapshot};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use view::T3Import;

actions!(skyelab, [ImportFromT3Code]);

/// Where T3's data, the private scratch for its copy, and the home dir T3's default instances use are.
#[derive(Clone)]
pub(super) struct T3Paths {
    pub home: PathBuf,
    pub state: PathBuf,
    pub scratch: PathBuf,
    /// Folders no suggestion may point into: [`skyelab_core::temp_roots`] here, none in tests (their home is a temp dir).
    pub temp: Vec<PathBuf>,
}

impl T3Paths {
    /// This user's: `$T3CODE_HOME` (else `~/.t3`) for T3, SkyeLab's own data dir for the scratch copy.
    pub(super) fn here() -> Option<Self> {
        let home = dirs::home_dir()?;
        let t3_home = std::env::var_os("T3CODE_HOME").map(PathBuf::from);
        Some(Self {
            state: t3::state_dir(&home, t3_home.as_deref()),
            scratch: scratch_dir()?,
            temp: skyelab_core::temp_roots(),
            home,
        })
    }
}

/// SkyeLab's private scratch for T3 copies.
pub(crate) fn scratch_dir() -> Option<PathBuf> {
    Some(
        dirs::data_dir()?
            .join(skyelab_core::instance::APP_DIR)
            .join("t3-import"),
    )
}

/// Removes T3 copies a crashed import left behind; run once at start.
pub(crate) fn sweep_scratch() {
    if let Some(dir) = scratch_dir() {
        t3::sweep(&dir);
    }
}

/// Reads T3's data and plans the import. Blocking: run it off the UI thread.
pub(super) fn read_and_plan(
    paths: &T3Paths,
    config: &skyelab_core::AccountsConfig,
) -> Result<(Snapshot, Vec<t3::ProjectPlan>, Vec<bool>)> {
    let snap = t3::read(&paths.state, &paths.scratch)?;
    let plans = t3::plan(&snap, config, &paths.home, &Default::default(), &paths.temp);
    let exists = snap.projects.iter().map(|p| p.root.is_dir()).collect();
    Ok((snap, plans, exists))
}

impl Workspace {
    fn t3_dirs(&self) -> Option<T3Paths> {
        #[cfg(test)]
        if let Some(p) = &self.t3.paths {
            return Some(p.clone());
        }
        T3Paths::here()
    }

    pub(super) fn import_from_t3(
        &mut self,
        _: &ImportFromT3Code,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_t3_import(window, cx);
    }

    /// Opens the preview from a callback that has no `Window` (onboarding's events): deferred to this window.
    pub(super) fn open_t3_import_later(&mut self, cx: &mut Context<Self>) {
        let (handle, ws) = (self.window_handle, cx.entity().downgrade());
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                ws.update(cx, |ws, cx| ws.open_t3_import(window, cx))
            });
        });
    }

    /// Reads T3's data off the UI thread, then opens the preview.
    pub(super) fn open_t3_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_remote() {
            return self.say("T3 Code's data is read on this machine only.", window, cx);
        }
        crate::analytics::open_page(skyelab_core::analytics::Page::T3Import);
        let Some(paths) = self.t3_dirs() else {
            return self.say(
                "No home folder, so T3 Code's data can't be found.",
                window,
                cx,
            );
        };
        let config = self.accounts_job(cx);
        let ex = cx.background_executor().clone();
        let job = cx.background_spawn({
            let paths = paths.clone();
            async move {
                let off_main = !ex.is_main_thread();
                // The dialog plans every pick against this same config, as read from accounts.toml now.
                let config = config();
                read_and_plan(&paths, &config).map(|r| (r, config, off_main))
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let read = job.await;
            let _ = this.update_in(cx, |ws, window, cx| match read {
                Ok(((snap, plans, exists), config, off_main)) => {
                    let view =
                        T3Import::new(cx.entity().downgrade(), config, paths, snap, plans, exists);
                    let view = cx.new(|_| view);
                    #[cfg(test)]
                    view.update(cx, |v, _| v.off_main.push(("read", off_main)));
                    #[cfg(not(test))]
                    let _ = off_main;
                    ws.show_t3_import(view, window, cx);
                }
                Err(e) => ws.say(format!("Couldn't read T3 Code's data: {e:#}"), window, cx),
            });
        })
        .detach(); // `this` is weak
    }

    fn show_t3_import(
        &mut self,
        view: Entity<T3Import>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        #[cfg(test)]
        {
            self.t3.dialog = Some(view.downgrade());
        }
        crate::ui::open_dialog(window, cx, move |dialog, _, cx| {
            let footer = view.read(cx).footer(view.downgrade(), cx);
            dialog
                .w(gpui::px(640.))
                .title("Import from T3 Code")
                .child(view.clone())
                .footer(footer)
        });
    }

    /// Binds each confirmed folder to its account (refused for a folder whose binding changed since the preview), then
    /// writes the import in the background, reporting to `view`. Called from inside `view`'s update, so it never
    /// reads `view`; `Err` when the bindings couldn't be saved (nothing is written).
    pub(super) fn run_t3_import(
        &mut self,
        choices: Vec<job::Choice>,
        job: T3Job,
        view: gpui::WeakEntity<T3Import>,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let mut accepted = Vec::new();
        let mut refused = Vec::new();
        let saved = self.edit_accounts(
            |c| {
                // Changed since the preview means changed on disk, not by this batch's own new bindings.
                let saved = c.clone();
                for choice in &choices {
                    let dir = &choice.dir;
                    match saved.resolve(dir) {
                        Some(a) if a.id == choice.account => accepted.push(choice.clone()),
                        Some(a) => {
                            refused.push((dir.clone(), format!("it is now bound to {}", a.label)))
                        }
                        None if choice.locked => {
                            refused.push((dir.clone(), "its binding is gone".into()))
                        }
                        None => {
                            skyelab_core::onboarding::bind_project(c, dir, &choice.account)?;
                            accepted.push(choice.clone());
                        }
                    }
                }
                Ok(())
            },
            cx,
        );
        saved.map_err(|e| e.context("Couldn't save the bindings"))?;
        let T3Job { snap, cancel, home } = job;
        let (store, config) = (self.backend.store.clone(), self.config.clone());
        let (tx, rx) = flume::unbounded::<(usize, usize)>();
        let ex = cx.background_executor().clone();
        let job = cx.background_spawn(async move {
            let off_main = !ex.is_main_thread();
            let report = move |done, total| {
                let _ = tx.send((done, total));
            };
            job::write(&store, &snap, &config, &home, &accepted, &cancel, &report)
                .map(|o| (o, off_main))
        });
        cx.spawn(async move |this, cx| {
            while let Ok(p) = rx.recv_async().await {
                let _ = view.update(cx, |v, cx| v.progressed(p, cx));
            }
            let done = job.await;
            let _ = this.update(cx, |ws, cx| ws.t3_imported(done, &refused, &view, cx));
        })
        .detach();
        Ok(())
    }

    fn t3_imported(
        &mut self,
        done: Result<(Outcome, bool)>,
        refused: &[(PathBuf, String)],
        view: &gpui::WeakEntity<T3Import>,
        cx: &mut Context<Self>,
    ) {
        self.load_projects(None, cx);
        let text = match &done {
            Ok((o, _)) => job::summary(o, refused),
            Err(e) => format!("The import stopped: {e:#}"),
        };
        let _ = view.update(cx, |v, cx| {
            #[cfg(test)]
            if let Ok((_, off_main)) = &done {
                v.off_main.push(("write", *off_main));
            }
            v.finished(text.clone(), cx);
        });
        // Also as a toast: the dialog may have been closed while the import ran.
        let (handle, toast) = (self.window_handle, text.clone());
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                crate::ui::toast::push(window, crate::ui::toast::Toast::info(toast), cx)
            });
        });
        #[cfg(test)]
        self.notices.push(text.into());
    }
}

/// Test hooks: where the synthetic T3 data is, and the last dialog opened.
#[cfg(test)]
#[derive(Default)]
pub(super) struct Hooks {
    pub paths: Option<T3Paths>,
    pub dialog: Option<gpui::WeakEntity<T3Import>>,
}

/// What the import job needs from the dialog, handed over so the workspace never reads the dialog mid-update.
pub(super) struct T3Job {
    pub snap: Arc<Snapshot>,
    pub cancel: Arc<AtomicBool>,
    pub home: PathBuf,
}

/// The cancel flag a new import starts with.
pub(super) fn new_cancel() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}
