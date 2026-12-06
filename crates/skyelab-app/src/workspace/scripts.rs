//! Project scripts (T3's project actions), kept in SkyeLab's store rather than the repo (docs/decisions.md says why).
//! Each runs in a new terminal tab on the folder's bound account, typed into the shell so the tab stays open; setup
//! scripts also run in every new worktree the user starts.

use super::lock;
use super::thread::{ThreadView, ThreadViewEvent};
use super::{SharedStore, Workspace};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::{Button, Checkbox, TextField};
use crate::ui::{TextInput, TextInputEvent};
use crate::ui::{h_flex, v_flex};
use anyhow::{Context as _, Result};
use gpui::{
    Action, App, AppContext as _, Context, Entity, FontWeight, SharedString, Task, WeakEntity,
    Window, div, prelude::*,
};
use skyelab_core::{Account, AccountsConfig};
use skyelab_store::ProjectScript;
use skyelab_terminal::SpawnOptions;
use std::path::{Path, PathBuf};

/// Runs project script `id` of the current project, in the project folder (the palette's entries).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = skyelab, no_json)]
pub struct RunProjectScript {
    pub id: i64,
}

/// A script's terminal: the folder's terminal env under the thread's account (`account_id`, which must still be
/// allowed in `cwd`), else the folder's default account, plus `SKYELAB_PROJECT_ROOT` and, in a worktree,
/// `SKYELAB_WORKTREE_PATH`. With no thread account and no default, it is refused: a script never runs without one.
pub(super) fn script_options(
    config: &AccountsConfig,
    cwd: &Path,
    project: &Path,
    account_id: Option<&str>,
) -> Result<(SpawnOptions, Option<Account>)> {
    let account = match account_id {
        Some(id) => Some(config.thread_account(cwd, Some(id))?.clone()),
        None => Some(config.default_for(cwd).cloned().with_context(|| {
            format!(
                "{} isn't bound to an account; bind it before running scripts",
                cwd.display()
            )
        })?),
    };
    let text = |p: &Path| {
        p.to_str()
            .map(str::to_owned)
            .with_context(|| format!("{} is not valid UTF-8", p.display()))
    };
    let mut env = skyelab_core::terminal_env::terminal_env_as(
        config,
        cwd,
        account.as_ref(),
        &super::unbound_root()?,
    )?;
    env.insert("SKYELAB_PROJECT_ROOT".into(), text(project)?);
    if cwd != project {
        env.insert("SKYELAB_WORKTREE_PATH".into(), text(cwd)?);
    }
    let options = SpawnOptions {
        cwd: cwd.to_owned(),
        command: None,
        env,
        cols: 80,
        lines: 24,
    };
    Ok((options, account))
}

/// What is typed into the shell (`skyelab_core::terminal_env::typed_script`).
pub(super) fn typed(command: &str) -> Result<String> {
    skyelab_core::terminal_env::typed_script(command)
}

impl Workspace {
    /// Runs `script` in a new terminal on `cwd` under its bound account.
    pub(super) fn run_script(
        &mut self,
        script: &ProjectScript,
        cwd: PathBuf,
        account_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self
            .projects
            .iter()
            .find(|p| p.id == script.project_id)
            .map(|p| p.path.clone())
        else {
            return;
        };
        let input = match typed(&script.command) {
            Ok(i) => i,
            Err(e) => return self.script_failed(e, cx),
        };
        let config = self.accounts_job(cx);
        let job = move || script_options(&config(), &cwd, &project, account_id.as_deref());
        let tab = Some((format!("Run: {}", script.name).into(), input));
        self.open_terminal_tab(
            job,
            |_, _| true,
            tab,
            window,
            cx,
            |this, e, cx| this.script_failed(e, cx),
        );
    }

    fn script_failed(&mut self, e: anyhow::Error, cx: &mut Context<Self>) {
        self.store_error = Some(format!("{:#}", e.context("running the script")).into());
        cx.notify();
    }

    pub(super) fn on_run_project_script(
        &mut self,
        a: &RunProjectScript,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shows_remote_thread() {
            return; // ids are this machine's: another machine's scripts run through `RunRemoteScript`
        }
        let Some(script) = self.scripts.iter().find(|s| s.id == a.id).cloned() else {
            return;
        };
        // The shown thread's folder and account (#66), else the selected project's; a list loaded for another
        // project (the page changed meanwhile) runs nothing.
        let (cwd, account) = match self.launch_thread(cx) {
            Some(view) => {
                let v = view.read(cx);
                (v.project_id == script.project_id).then(|| (v.cwd.clone(), v.launch_account()))
            }
            None => (self.project.as_ref().map(|p| p.id) == Some(script.project_id))
                .then(|| (self.folder.clone(), None)),
        }
        .unzip();
        let Some(cwd) = cwd else {
            return;
        };
        self.run_script(&script, cwd, account.flatten(), window, cx);
    }

    /// The project the palette's scripts are for: the shown thread's, else the selected one.
    fn scripts_project(&self, cx: &App) -> Option<i64> {
        match self.launch_thread(cx) {
            Some(view) => Some(view.read(cx).project_id),
            None => self.project.as_ref().map(|p| p.id),
        }
    }

    /// The scripts of [`Self::scripts_project`], for the palette.
    pub(super) fn load_scripts(&mut self, cx: &mut Context<Self>) {
        let target = self.scripts_project(cx);
        self.scripts.retain(|s| Some(s.project_id) == target); // never another project's list meanwhile
        let Some(project_id) = target else {
            return;
        };
        let store = self.backend.store.clone();
        let task = cx.background_spawn(async move { lock(&store)?.project_scripts(project_id) });
        self._scripts = Some(cx.spawn(async move |this, cx| {
            let loaded = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.scripts_project(cx) == Some(project_id) {
                    this.scripts = loaded.unwrap_or_default();
                }
            });
        }));
    }

    /// A new worktree thread: every setup script of its project runs in the worktree, on the thread's account.
    pub(super) fn run_setup_scripts(
        &mut self,
        project_id: i64,
        cwd: PathBuf,
        account_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let store = self.backend.store.clone();
        let task = cx.background_spawn(async move { lock(&store)?.project_scripts(project_id) });
        cx.spawn_in(window, async move |this, cx| {
            let scripts = task.await;
            let _ = this.update_in(cx, |this, window, cx| match scripts {
                Ok(scripts) => {
                    for s in scripts.iter().filter(|s| s.setup) {
                        this.run_script(s, cwd.clone(), Some(account_id.clone()), window, cx);
                    }
                }
                Err(e) => this.script_failed(e, cx),
            });
        })
        .detach();
    }
}

/// The details card's Project scripts page: the project's scripts, each with a run and a remove button, and a form to
/// add one. It takes the card's width; Enter in the command field adds.
pub struct ScriptMenu {
    owner: WeakEntity<ThreadView>,
    store: SharedStore,
    project_id: i64,
    pub(super) open: bool,
    pub(super) scripts: Vec<ProjectScript>,
    name: Entity<TextInput>,
    command: Entity<TextInput>,
    setup: bool,
    pub(super) error: Option<SharedString>,
    /// Another machine's thread: its project's scripts there, set by the owner; run there, edited only there.
    pub(super) remote: bool,
    _task: Option<Task<()>>,
    _enter: gpui::Subscription,
}

impl ScriptMenu {
    pub fn new(
        owner: WeakEntity<ThreadView>,
        store: SharedStore,
        project_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| TextInput::new(window, cx).placeholder("Name (Dev server)"));
        let command = cx.new(|cx| TextInput::new(window, cx).placeholder("Command (npm run dev)"));
        let _enter = cx.subscribe_in(
            &command,
            window,
            |this, _, e: &TextInputEvent, window, cx| match e {
                TextInputEvent::PressEnter { .. } => this.add(window, cx),
                TextInputEvent::Change => cx.notify(), // Add turns on with both fields
                _ => {}
            },
        );
        cx.subscribe(&name, |_, _, e: &TextInputEvent, cx| {
            if *e == TextInputEvent::Change {
                cx.notify();
            }
        })
        .detach(); // the field lives and dies with this menu
        let mut this = Self {
            owner,
            store,
            project_id,
            open: false,
            scripts: Vec::new(),
            name,
            command,
            setup: false,
            error: None,
            remote: false,
            _task: None,
            _enter,
        };
        this.reload(cx);
        this
    }

    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        if open {
            self.error = None;
            self.reload(cx);
        }
        cx.notify();
    }

    /// Another machine's project scripts (id, name), as its owner reads them there: this machine's store is never
    /// read or written for them (a local project may share the id), and a read already on its way is dropped.
    pub(in crate::workspace) fn set_remote_scripts(
        &mut self,
        list: Vec<(i64, String)>,
        cx: &mut Context<Self>,
    ) {
        self.remote = true;
        self._task = None;
        let scripts: Vec<ProjectScript> = (list.into_iter())
            .map(|(id, name)| ProjectScript {
                id,
                project_id: self.project_id,
                name,
                command: String::new(),
                setup: false,
            })
            .collect();
        if self.scripts != scripts {
            self.scripts = scripts;
            cx.notify();
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        if self.remote {
            return;
        }
        let id = self.project_id;
        self.store_job(false, move |s| s.project_scripts(id), cx);
    }

    /// Runs `job` on the store off the UI thread, after the jobs before it (chained, so none is dropped and edits land
    /// in order); its list replaces the shown scripts. Once an `edit` is stored the owner hears of it, so the
    /// palette's list catches up.
    fn store_job(
        &mut self,
        edit: bool,
        job: impl FnOnce(&skyelab_store::Store) -> Result<Vec<ProjectScript>> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let store = self.store.clone();
        let work = cx.background_executor().clone();
        let prev = self._task.take();
        self._task = Some(cx.spawn(async move |this, cx| {
            if let Some(prev) = prev {
                prev.await;
            }
            let done = work.spawn(async move { job(&*lock(&store)?) }).await;
            let _ = this.update(cx, |this, cx| {
                match done {
                    Ok(list) => {
                        this.scripts = list;
                        if edit {
                            this.changed(cx);
                        }
                    }
                    Err(e) => this.error = Some(format!("{e:#}").into()),
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.remote {
            return;
        }
        let name = self.name.read(cx).value().trim().to_owned();
        let command = self.command.read(cx).value().trim().to_owned();
        // A command typed but refused (a pasted line break) says why; Add is drawn off for it too.
        let bad = typed(&command).err().filter(|_| !command.is_empty());
        if name.is_empty() || command.is_empty() || bad.is_some() {
            self.error = Some(
                bad.map_or("A script needs a name and a command.".into(), |e| {
                    format!("{e:#}").into()
                }),
            );
            cx.notify();
            return;
        }
        for input in [&self.name, &self.command] {
            input.update(cx, |i, cx| i.set_value("", window, cx));
        }
        let (id, setup) = (self.project_id, std::mem::take(&mut self.setup));
        self.store_job(
            true,
            move |s| {
                s.add_project_script(id, &name, &command, setup)?;
                s.project_scripts(id)
            },
            cx,
        );
    }

    fn remove(&mut self, script: i64, cx: &mut Context<Self>) {
        if self.remote {
            return;
        }
        let id = self.project_id;
        self.store_job(
            true,
            move |s| {
                s.delete_project_script(script)?;
                s.project_scripts(id)
            },
            cx,
        );
    }

    fn changed(&self, cx: &mut Context<Self>) {
        if let Some(owner) = self.owner.upgrade() {
            owner.update(cx, |_, cx| cx.emit(ThreadViewEvent::ScriptsChanged));
        }
    }

    fn run(&mut self, script: ProjectScript, cx: &mut Context<Self>) {
        self.set_open(false, cx);
        if let Some(owner) = self.owner.upgrade() {
            owner.update(cx, |_, cx| {
                cx.emit(ThreadViewEvent::RunScript(Box::new(script)))
            });
        }
    }
}

impl Render for ScriptMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("ScriptMenu");
        let ready = !self.name.read(cx).value().trim().is_empty()
            && typed(self.command.read(cx).value().trim()).is_ok();
        let theme = cx.theme();
        let caption = |text: &'static str| {
            div()
                .px_1()
                .text_size(ui::META)
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .child(text)
        };
        let rows = self.scripts.iter().map(|s| {
            let (run, id) = (s.clone(), s.id);
            h_flex()
                .id(("script", s.id as u64))
                .gap_2()
                .child(
                    Button::new(("run-script", s.id as u64))
                        .ghost()
                        .xsmall()
                        .icon(crate::ui::Icon::new(crate::ui::SkyeIcon::Play))
                        .label(s.name.clone())
                        .on_click(cx.listener(move |this, _, _, cx| this.run(run.clone(), cx))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(ui::META)
                        .text_color(theme.muted_foreground)
                        .child(s.command.clone()),
                )
                .when(s.setup, |r| {
                    r.child(
                        div()
                            .text_size(ui::META)
                            .text_color(theme.muted_foreground)
                            .child("setup"),
                    )
                })
                .when(!self.remote, |r| {
                    r.child(
                        Button::new(("remove-script", s.id as u64))
                            .ghost()
                            .xsmall()
                            .icon(crate::ui::Icon::new(crate::ui::SkyeIcon::Trash))
                            .tooltip("Remove script")
                            .accessibility_label(format!("Remove script: {}", s.name))
                            .on_click(cx.listener(move |this, _, _, cx| this.remove(id, cx))),
                    )
                })
        });
        let setup = self.setup;
        v_flex()
            .id("script-menu")
            .w_full()
            .gap_1p5()
            // The card's back row names the page.
            .when(self.scripts.is_empty(), |v| {
                v.child(
                    div()
                        .px_1()
                        .text_size(ui::META)
                        .text_color(theme.muted_foreground)
                        .child(match self.remote {
                            false => {
                                "No scripts yet. They run in a terminal on this folder's account."
                            }
                            true => "No scripts in this project on that machine. Add them there.",
                        }),
                )
            })
            .children(rows)
            .when(self.remote, |v| {
                v.child(caption("Scripts run in a terminal on that machine"))
            })
            .when(!self.remote, |v| {
                v.child(caption("Add a script"))
                    .child(
                        div().debug_selector(|| "script-name".into()).child(
                            TextField::new(&self.name)
                                .small()
                                .accessibility_label("Script name"),
                        ),
                    )
                    .child(
                        div().debug_selector(|| "script-command".into()).child(
                            TextField::new(&self.command)
                                .small()
                                .accessibility_label("Script command"),
                        ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Checkbox::new("script-setup")
                                    .xsmall()
                                    .label("Run in every new worktree")
                                    .checked(setup)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.setup = !this.setup;
                                        cx.notify();
                                    })),
                            )
                            .child(div().flex_1())
                            .child(
                                div().debug_selector(|| "add-script".into()).child(
                                    Button::new("add-script")
                                        .small()
                                        .primary()
                                        .label("Add")
                                        .disabled(!ready)
                                        .on_click(
                                            cx.listener(|this, _, window, cx| this.add(window, cx)),
                                        ),
                                ),
                            ),
                    )
            })
            .children(self.error.clone().map(|e| {
                div()
                    .px_1()
                    .text_size(ui::META)
                    .text_color(crate::ui::ink(theme, theme.danger))
                    .child(e)
            }))
    }
}
