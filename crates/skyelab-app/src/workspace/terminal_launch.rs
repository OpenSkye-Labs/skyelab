//! What a project terminal launches with beyond skyelab-terminal's inherited allowlist: the folder's account.

use super::Workspace;
use super::thread::ThreadView;
use gpui::{App, AppContext as _, Context, Entity, Window};
use skyelab_core::AccountsConfig;
use skyelab_terminal::SpawnOptions;
use std::path::PathBuf;

#[cfg(test)]
pub(super) use skyelab_core::terminal_env::terminal_env;
pub(super) use skyelab_core::terminal_env::unbound_root;

impl Workspace {
    /// What a new terminal runs with: the current folder, under its bound account or none. Blocking (it runs
    /// `git config`), so the job runs off the UI thread.
    pub(super) fn terminal_job(
        &self,
        cx: &App,
    ) -> impl FnOnce() -> anyhow::Result<(SpawnOptions, Option<skyelab_core::Account>)> + Send + use<>
    {
        self.terminal_job_in(self.folder.clone(), None, cx)
    }

    /// [`Self::terminal_job`] for `folder`: its bound account or none, like any terminal.
    pub(super) fn terminal_job_in(
        &self,
        folder: PathBuf,
        account_id: Option<String>,
        cx: &App,
    ) -> impl FnOnce() -> anyhow::Result<(SpawnOptions, Option<skyelab_core::Account>)> + Send + use<>
    {
        let config = self.accounts_job(cx);
        move || {
            let config = config();
            // The tab shows the account this env was built for, from the same read of accounts.toml.
            let account = match account_id {
                Some(id) => Some(config.thread_account(&folder, Some(&id))?.clone()),
                None => config.default_for(&folder).cloned(),
            };
            let options = SpawnOptions {
                env: skyelab_core::terminal_env::terminal_env_as(
                    &config,
                    &folder,
                    account.as_ref(),
                    &unbound_root()?,
                )?,
                cwd: folder,
                command: None,
                cols: 80,
                lines: 24,
            };
            Ok((options, account))
        }
    }

    /// A terminal for `view`'s thread in `cwd`, refused unless the folder still resolves to `account_id` (the error
    /// shows on the thread).
    pub(super) fn open_thread_terminal(
        &mut self,
        view: &Entity<ThreadView>,
        cwd: PathBuf,
        account_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let config = self.accounts_job(cx);
        let view = view.downgrade();
        let job = move || {
            let config = config();
            let account = config.accounts.iter().find(|a| a.id == account_id).cloned();
            Ok((
                super::worktree::terminal_options(&config, &cwd, &account_id)?,
                account,
            ))
        };
        self.open_terminal(
            job,
            |_, _| true,
            window,
            cx,
            move |_, e, cx| {
                let _ = view.update(cx, |v, cx| {
                    v.error = Some(format!("{e:#}").into());
                    cx.notify();
                });
            },
        );
    }

    /// The accounts as accounts.toml says when the job runs (the window's copy without a file), like an agent
    /// launch: an outside edit applies to the next terminal at once.
    pub(super) fn accounts_job(&self, cx: &App) -> impl FnOnce() -> AccountsConfig + Send + use<> {
        let file = cx.try_global::<super::AccountsFile>().map(|f| f.0.clone());
        let config = self.config.clone();
        move || super::accounts_now(file.as_deref(), &config)
    }

    /// Builds a terminal's options with `job` in the background, then opens it here (or hands the error to `failed`),
    /// unless the window moved on meanwhile: to another machine, or `wanted` says no.
    pub(super) fn open_terminal(
        &mut self,
        job: impl FnOnce() -> anyhow::Result<(SpawnOptions, Option<skyelab_core::Account>)>
        + Send
        + 'static,
        wanted: impl FnOnce(&Self, &SpawnOptions) -> bool + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
        failed: impl FnOnce(&mut Self, anyhow::Error, &mut Context<Self>) + 'static,
    ) {
        self.open_terminal_tab(job, wanted, None, window, cx, failed);
    }

    /// [`Self::open_terminal`] with a tab title and typed input (see [`Workspace::add_terminal_tab`]).
    pub(super) fn open_terminal_tab(
        &mut self,
        job: impl FnOnce() -> anyhow::Result<(SpawnOptions, Option<skyelab_core::Account>)>
        + Send
        + 'static,
        wanted: impl FnOnce(&Self, &SpawnOptions) -> bool + 'static,
        tab: super::terminals::TerminalTab,
        window: &mut Window,
        cx: &mut Context<Self>,
        failed: impl FnOnce(&mut Self, anyhow::Error, &mut Context<Self>) + 'static,
    ) {
        let options = cx.background_spawn(async move { job() });
        // The tab belongs to the thread shown when it was asked for, even if another shows by the time it opens.
        let owner = self.launch_thread(cx);
        cx.spawn_in(window, async move |this, cx| {
            let options = options.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let opened = options.and_then(|(o, account)| {
                    if !wanted(this, &o) {
                        return Ok(());
                    }
                    let panel = this.add_terminal_tab(o, account, tab, window, cx)?;
                    this.set_terminal_owner(&panel, owner, cx);
                    this.sync_terminals(window, cx);
                    if !panel.read(cx).docked {
                        this.focus.focus(window, cx); // the page moved on meanwhile: no keys to a hidden shell
                    }
                    Ok(())
                });
                if let Err(e) = opened {
                    failed(this, e, cx);
                }
            });
        })
        .detach();
    }
}
