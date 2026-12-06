//! Opening terminals in the bottom dock, each under its folder's account: new tabs, split panes, the tabs that
//! follow their thread, and a selection sent to the thread's composer.

use super::terminal_panel::{Pane, SplitTerminal, SplitTerminalDown, TabEvent, TerminalPanel};
use super::{NewTerminal, Workspace};
use crate::ui::dock::{DockPlacement, panel_handle};
use gpui::{AppContext as _, Context, Entity, Focusable as _, SharedString, Window};
use skyelab_core::terminal_layout::Axis;
use skyelab_terminal::{SpawnOptions, Terminal, TerminalEvent, TerminalView};

#[path = "terminal_remote.rs"]
mod remote;
pub(super) use remote::{RemotePane, RunRemoteScript};

impl Workspace {
    pub(super) fn new_terminal(
        &mut self,
        _: &NewTerminal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shows_remote_thread() {
            // The project is on another machine: the shell runs there (a local one here would be misleading).
            return self.new_remote_terminal(None, window, cx);
        }
        // The shown thread's (or draft's) folder under its own account, never the selected project's (#66): Add
        // project or a narrowed scope selects another project while this thread stays on screen.
        if let Some(view) = self.launch_thread(cx) {
            let v = view.read(cx);
            let cwd = v.cwd.clone();
            match v.launch_account() {
                Some(id) => self.open_thread_terminal(&view, cwd, id, window, cx),
                None => {
                    let job = self.terminal_job_in(cwd, None, cx); // an unbound draft: no account, like any unbound folder
                    self.open_terminal(
                        job,
                        |_, _| true,
                        window,
                        cx,
                        |_, e, _| eprintln!("failed to open terminal: {e:#}"),
                    );
                }
            }
            return;
        }
        let job = self.terminal_job(cx);
        // A terminal for the folder the window showed when asked; a switch meanwhile drops it.
        let same_folder = |this: &Self, o: &SpawnOptions| o.cwd == this.folder;
        self.open_terminal(job, same_folder, window, cx, |_, e, _| {
            eprintln!("failed to open terminal: {e:#}")
        });
    }

    pub(super) fn split_terminal(
        &mut self,
        _: &SplitTerminal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.split_focused(Axis::Row, window, cx);
    }

    pub(super) fn split_terminal_down(
        &mut self,
        _: &SplitTerminalDown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.split_focused(Axis::Column, window, cx);
    }

    /// Splits the focused pane: a new shell beside it (`Row`) or under it (`Column`), built like a new tab (its
    /// folder's account env).
    fn split_focused(&mut self, axis: Axis, window: &mut Window, cx: &mut Context<Self>) {
        let Some((panel, at)) = self.terminals.iter().find_map(|p| {
            let at = p.read(cx).focused_pane(window, cx)?;
            Some((p.clone(), at))
        }) else {
            return;
        };
        self.split_pane(panel, at, axis, window, cx);
    }

    /// Splits pane `at` of `panel` (a tab bar button splits the tab's active pane, wherever focus is).
    pub(super) fn split_pane(
        &mut self,
        panel: Entity<TerminalPanel>,
        at: usize,
        axis: Axis,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pane) = panel.read(cx).panes.get(at) else {
            return;
        };
        if let Some(remote) = pane.remote.clone() {
            return self.split_remote(panel, remote, axis, window, cx);
        }
        let cwd = pane.view.read(cx).terminal().cwd().to_path_buf();
        // The new pane starts where the split one did (a worktree, a script's folder), under the same account.
        let job = self.terminal_job_in(cwd, pane.account.as_ref().map(|a| a.id.clone()), cx);
        let options = cx.background_spawn(async move { job() });
        cx.spawn_in(window, async move |this, cx| {
            let options = options.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let opened = options.and_then(|(o, account)| {
                    if !this.terminals.contains(&panel) {
                        return Ok(()); // the window moved on, or the tab closed, meanwhile
                    }
                    let p = panel.read(cx);
                    let title = format!("{} · {}", p.tab_label(), p.panes.len() + 1).into();
                    let view = this.terminal_view(o, title, window, cx)?;
                    let pane = Pane::new(view, account, cx);
                    panel.update(cx, |p, cx| p.split(pane, axis, window, cx));
                    this.sync_terminals(window, cx); // the new pane may not fit the page (a rebind meanwhile)
                    Ok(())
                });
                if let Err(e) = opened {
                    eprintln!("failed to split terminal: {e:#}");
                }
            });
        })
        .detach();
    }

    /// A tab running one login command, titled after the account and left out of the tabs saved for a restart.
    pub(super) fn add_login_terminal(
        &mut self,
        options: SpawnOptions,
        account: Option<skyelab_core::Account>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<Entity<TerminalPanel>> {
        let title = match &account {
            Some(a) if !a.label.is_empty() => format!("Log in: {}", a.label),
            Some(a) => format!("Log in: {}", a.id),
            None => "Log in".to_owned(),
        };
        let tab = self.add_terminal_tab(options, account.clone(), None, window, cx)?;
        if let Some(account) = account {
            self.recheck_after_login(&tab, account, cx);
        }
        tab.update(cx, |t, cx| {
            t.name = Some(title.into());
            t.one_shot = true;
            cx.notify();
        });
        Ok(tab)
    }

    /// A new tab from `options`; `account` is the one the shell's env was set up for, shown on its tab (`None`:
    /// unbound). `tab` gives its title and text typed into the new shell (a project script).
    pub(super) fn add_terminal_tab(
        &mut self,
        options: SpawnOptions,
        account: Option<skyelab_core::Account>,
        tab: TerminalTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<Entity<TerminalPanel>> {
        crate::analytics::open_page(skyelab_core::analytics::Page::Terminal);
        let (name, input) = match tab {
            Some((title, input)) => (Some(title), Some(input)),
            None => (None, None),
        };
        let label = name
            .clone()
            .unwrap_or_else(|| format!("Terminal {}", self.terminals.len() + 1).into());
        let view = self.terminal_view(options, label, window, cx)?;
        if let Some(input) = input {
            view.read(cx).terminal().write(input.into_bytes()); // read once the shell starts (scripts_env_test)
        }
        let pane = Pane::new(view.clone(), account, cx);
        let owner = self.launch_thread(cx);
        let panel = cx.new(|cx| TerminalPanel::new(pane, name, None, cx));
        self.set_terminal_owner(&panel, owner, cx);
        self.add_terminal_panel(panel.clone(), window, cx);
        view.read(cx).focus_handle(cx).focus(window, cx);
        Ok(panel)
    }

    /// The tab goes with `thread`; `None`: with whatever shows in its folder under its account.
    pub(super) fn set_terminal_owner(
        &self,
        panel: &Entity<TerminalPanel>,
        thread: Option<Entity<super::ThreadView>>,
        cx: &mut Context<Self>,
    ) {
        panel.update(cx, |p, _| p.owner = thread.map(|t| t.entity_id()));
    }

    /// Docks a new tab and follows what it tells: changes are saved with the window, its × closes it.
    pub(super) fn add_terminal_panel(
        &mut self,
        panel: Entity<TerminalPanel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe_in(
            &panel,
            window,
            |this, panel, e: &TabEvent, window, cx| match e {
                TabEvent::Changed => this.schedule_layout_save(window, cx),
                TabEvent::Close => this.close_terminal_tab(panel, window, cx),
                TabEvent::Split(axis) => {
                    let at = panel.read(cx).active;
                    this.split_pane(panel.clone(), at, *axis, window, cx)
                }
                TabEvent::New => this.new_terminal(&NewTerminal, window, cx),
                // Closes the drawer only: every shell keeps running, and ⌘J brings it back (#261).
                TabEvent::Hide => {
                    if this.dock.read(cx).is_dock_open(DockPlacement::Bottom) {
                        this.toggle(DockPlacement::Bottom, window, cx);
                    }
                }
                TabEvent::CloseActive => {
                    let p = panel.read(cx);
                    if let Some(id) = p.panes.get(p.active).map(|p| p.view.entity_id()) {
                        this.close_pane(panel.clone(), id, window, cx);
                    }
                }
            },
        )
        .detach();
        // Numbered among the unnamed tabs that started in the same folder and can show with it: no thread, or the
        // same one (a named tab already reads differently).
        let folder = |t: &TerminalPanel| t.panes.first().map(|p| p.cwd.clone());
        let (mine, owner) = (folder(panel.read(cx)), panel.read(cx).owner);
        let taken: Vec<usize> = self
            .terminals
            .iter()
            .map(|t| t.read(cx))
            .filter(|t| t.name.is_none() && folder(t) == mine)
            // A path on another machine is another folder, even when it reads the same.
            .filter(|t| {
                t.panes.iter().any(|p| p.remote.is_some())
                    == panel.read(cx).panes.iter().any(|p| p.remote.is_some())
            })
            .filter(|t| owner.is_none() || t.owner.is_none() || t.owner == owner)
            .map(|t| t.number)
            .collect();
        let number = (1..).find(|n| !taken.contains(n)).unwrap_or(1);
        panel.update(cx, |p, _| p.number = number);
        self.dock_terminal(&panel, window, cx);
        self.terminals.push(panel);
    }

    /// Starts a shell with `options` and listens to it; `label` names it on what it adds to a prompt.
    pub(super) fn terminal_view(
        &mut self,
        options: SpawnOptions,
        label: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<Entity<TerminalView>> {
        let (terminal, events) = Terminal::spawn(options)?;
        let view = cx.new(|cx| TerminalView::new(terminal, events, cx));
        cx.subscribe_in(
            &view,
            window,
            move |this, _, event, window, cx| match event {
                TerminalEvent::OpenPath(path) => this.reveal_in_changes(path, window, cx),
                TerminalEvent::AddToPrompt(text) => this.add_to_prompt(&label, text, window, cx),
            },
        )
        .detach();
        Ok(view)
    }

    /// Puts `panel` in the bottom dock and opens the dock; the placeholder leaves once a terminal is there.
    fn dock_terminal(
        &mut self,
        panel: &Entity<TerminalPanel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let empty = self.terminals_empty.take();
        panel.update(cx, |p, _| p.docked = true);
        self.dock.update(cx, |dock, cx| {
            dock.add_panel_view(
                panel_handle(panel.clone()),
                DockPlacement::Bottom,
                None,
                window,
                cx,
            );
            // Added before the placeholder leaves, so the dock never goes empty.
            if let Some(empty) = empty {
                dock.remove_panel(empty, window, cx);
            }
            if !dock.is_dock_open(DockPlacement::Bottom) {
                dock.toggle_dock(DockPlacement::Bottom, window, cx);
            }
        });
    }

    /// Shows the terminal tabs that go with the page now shown and takes the others out of the dock; they keep
    /// running, scrollback and all, until they fit again. A thread shows its own tabs and the tabs with no thread
    /// (restored, opened on no thread, a closed thread's) that started in its folder, every pane under its account.
    /// With no thread on screen, the tabs with no thread follow the selected project the same way.
    pub(super) fn sync_terminals(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_saved_terminals(window, cx);
        self.close_orphaned_remote_terminals(window, cx);
        let remote_view = self.remote_page_thread().map(|v| v.entity_id());
        let launch = self.launch_thread(cx);
        let (folder, account) = match &launch {
            Some(view) => (view.read(cx).cwd.clone(), view.read(cx).launch_account()),
            None => (self.folder.clone(), self.account_id.clone()),
        };
        let shown = launch.map(|v| v.entity_id());
        let remote = self.shows_remote_thread();
        let same_account = |p: &TerminalPanel| {
            p.panes
                .iter()
                .all(|pane| pane.account.as_ref().map(|a| &a.id) == account.as_ref())
        };
        let in_folder = |p: &TerminalPanel| {
            !folder.as_os_str().is_empty()
                && p.panes
                    .iter()
                    .all(|pane| pane.view.read(cx).terminal().cwd().starts_with(&folder))
        };
        let on_machine = |p: &TerminalPanel| p.panes.iter().any(|pane| pane.remote.is_some());
        let wanted = |p: &TerminalPanel| match (p.owner, shown) {
            // A shell on another machine shows with its own thread there only.
            _ if on_machine(p) => Some(p.owner.is_some() && p.owner == remote_view),
            _ if remote => Some(false), // the thread's folder is on another machine
            (None, _) => Some(same_account(p) && in_folder(p)),
            (Some(o), Some(s)) => Some(o == s && same_account(p)),
            (Some(_), None) => None, // Settings and Welcome leave a thread's own tabs as they were
        };
        let open = self.dock.read(cx).is_dock_open(DockPlacement::Bottom);
        let (mut show, mut hide) = (Vec::new(), Vec::new());
        for panel in &self.terminals {
            let p = panel.read(cx);
            match (wanted(p), p.docked) {
                (Some(true), false) => show.push(panel.clone()),
                (Some(false), true) => hide.push(panel.clone()),
                _ => {}
            }
        }
        let others_left = self.terminals.iter().any(|p| {
            let p = p.read(cx);
            p.docked && wanted(p) != Some(false)
        });
        if hide.is_empty() && show.is_empty() {
            return;
        }
        if show.is_empty() && !others_left && self.terminals_empty.is_none() {
            // The placeholder goes in first, so the dock never goes empty.
            let empty = cx.new(super::panels::TerminalsEmpty::new);
            self.dock.update(cx, |dock, cx| {
                dock.add_panel_view(
                    panel_handle(empty.clone()),
                    DockPlacement::Bottom,
                    None,
                    window,
                    cx,
                )
            });
            self.terminals_empty = Some(empty);
        }
        for panel in show {
            self.dock_terminal(&panel, window, cx);
        }
        for panel in hide {
            panel.update(cx, |p, _| p.docked = false);
            self.dock
                .update(cx, |dock, cx| dock.remove_panel(panel, window, cx));
        }
        // Taking tabs out or putting them back never opens or closes the dock by itself.
        self.dock.update(cx, |dock, cx| {
            if dock.is_dock_open(DockPlacement::Bottom) != open {
                dock.toggle_dock(DockPlacement::Bottom, window, cx);
            }
        });
    }

    /// [`Self::sync_terminals`] for a change made without the window at hand (bindings, the selected project).
    pub(super) fn sync_terminals_soon(&self, cx: &mut Context<Self>) {
        let (handle, ws) = (self.window_handle, cx.weak_entity());
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                ws.update(cx, |ws, cx| ws.sync_terminals(window, cx))
            });
        });
    }

    /// A closed thread's terminals keep running and from now on show by their folder and account.
    pub(super) fn orphan_terminals(
        &mut self,
        thread: gpui::EntityId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for panel in &self.terminals {
            panel.update(cx, |p, _| {
                if p.owner == Some(thread) {
                    p.owner = None;
                }
            });
        }
        self.sync_terminals(window, cx);
    }

    /// A terminal's "Add to prompt": the selection goes into the shown thread's composer as a context chip.
    fn add_to_prompt(
        &mut self,
        label: &SharedString,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(thread) = self.current_thread() else {
            return self.say(
                "Open a thread to add terminal output to its prompt.",
                window,
                cx,
            );
        };
        thread.update(cx, |t, cx| {
            t.add_terminal_context(label.clone(), text, cx);
            t.focus_prompt(window, cx);
        });
    }

    /// A path link from a terminal: shows the first open Changes tab that lists the file; otherwise nothing.
    fn reveal_in_changes(
        &mut self,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self.changes_views.iter().filter_map(|c| c.upgrade());
        for changes in open.collect::<Vec<_>>() {
            if changes.update(cx, |c, cx| c.reveal(path, cx)) {
                self.show_right_panel(changes.entity_id().into(), window, cx);
                return;
            }
        }
    }
}
/// A terminal tab's title and the text typed into its shell once it starts (a project script); `None` for a plain one.
pub(super) type TerminalTab = Option<(gpui::SharedString, String)>;
