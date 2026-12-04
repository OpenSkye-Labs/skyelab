//! A terminal on another machine (1.13) in the same bottom panel, tabs, splits and keys as a local one. The shell runs
//! there, in the shown remote thread's folder (its worktree) or its project's, under the account that folder is bound
//! to there; that machine picks the folder and the env, never this one. Its tab says "On <machine>". A lost connection
//! ends it there, and its pane says so.

use crate::environment::{ConnState, RemoteEnv};
use crate::workspace::center::Page;
use crate::workspace::terminal_panel::{Pane, TerminalPanel};
use crate::workspace::{ThreadView, Workspace};
use futures::StreamExt as _;
use gpui::{AppContext as _, Context, Entity, Focusable as _, SharedString, WeakEntity, Window};
use skyelab_client::TerminalTarget;
use skyelab_core::terminal_layout::Axis;
use skyelab_terminal::{RemoteInput, Terminal, TerminalEvent, TerminalView};
use std::path::PathBuf;

/// Runs script `id` of the shown remote thread's project, on that machine (the palette's entries there). Not
/// bindable to a key: ids are each machine's own.
#[derive(Clone, PartialEq, gpui::Action)]
#[action(namespace = skyelab, no_json)]
pub struct RunRemoteScript {
    pub id: i64,
}

/// Where a remote pane's shell runs, so a split opens another one beside it.
#[derive(Clone)]
pub struct RemotePane {
    pub env: WeakEntity<RemoteEnv>,
    /// Its project and thread there (no script: a split is a plain shell).
    pub target: TerminalTarget,
    /// "On <machine>", on its tab.
    pub machine: SharedString,
}

impl Workspace {
    /// The other machine's thread (or new-thread draft) on screen.
    pub(in crate::workspace) fn remote_page_thread(&self) -> Option<Entity<ThreadView>> {
        match &self.page {
            Page::RemoteThread(view) => view.upgrade(),
            _ => None,
        }
    }

    /// The shown remote thread's terminal target: its folder there, or its project's for a draft.
    fn remote_pane(&self, cx: &gpui::App) -> Option<(Entity<ThreadView>, RemotePane)> {
        let view = self.remote_page_thread()?;
        let v = view.read(cx);
        let link = v.remote.as_ref()?;
        let remote = RemotePane {
            env: link.env.downgrade(),
            target: TerminalTarget {
                project_id: v.project_id,
                thread_id: link.thread_id,
                script_id: None,
            },
            machine: v.env_badge()?.into(),
        };
        Some((view, remote))
    }

    /// The shown remote thread's project scripts there (id, name), for the palette and Run script.
    pub(in crate::workspace) fn remote_scripts(&self, cx: &gpui::App) -> Vec<(i64, SharedString)> {
        let Some((_, remote)) = self.remote_pane(cx) else {
            return Vec::new();
        };
        let Some(env) = remote.env.upgrade() else {
            return Vec::new();
        };
        let env = env.read(cx);
        env.projects
            .iter()
            .find(|p| p.id == remote.target.project_id)
            .map(|p| {
                p.scripts
                    .iter()
                    // Another machine's text: invisible characters shown, length bounded.
                    .map(|s| {
                        let name = skyelab_core::hidden_text::reveal(&s.name);
                        (s.id, name.chars().take(120).collect::<String>().into())
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(in crate::workspace) fn on_run_remote_script(
        &mut self,
        a: &RunRemoteScript,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let script = self
            .remote_scripts(cx)
            .into_iter()
            .find(|(id, _)| *id == a.id);
        if let Some(script) = script {
            self.new_remote_terminal(Some(script), window, cx);
        }
    }

    /// ⌘J (or Run script, with `script`) on another machine's thread: a new tab whose shell runs there.
    pub(in crate::workspace) fn new_remote_terminal(
        &mut self,
        script: Option<(i64, SharedString)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((view, remote)) = self.remote_pane(cx) else {
            return;
        };
        let name = script.as_ref().map(|(_, n)| format!("Run: {n}").into());
        let target = TerminalTarget {
            script_id: script.map(|(id, _)| id),
            ..remote.target
        };
        let term = match self.remote_terminal(&remote, target, cx) {
            Ok(term) => term,
            Err(why) => return self.say(why, window, cx),
        };
        let label = name.clone().unwrap_or_else(|| remote.machine.clone());
        self.route_remote_terminal(&term, view.downgrade(), label, window, cx);
        let pane = Pane::new(term.clone(), None, cx).on(remote);
        let panel = cx.new(|cx| TerminalPanel::new(pane, name, Some(view.entity_id()), cx));
        // Never reopened after a restart: the shell there ended with this window's connection.
        panel.update(cx, |p, _| p.one_shot = true);
        self.add_terminal_panel(panel, window, cx);
        term.read(cx).focus_handle(cx).focus(window, cx);
    }

    /// A split of a remote pane: another shell there, in the same folder.
    pub(in crate::workspace) fn split_remote(
        &mut self,
        panel: Entity<TerminalPanel>,
        remote: RemotePane,
        axis: Axis,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let term = match self.remote_terminal(&remote, remote.target, cx) {
            Ok(term) => term,
            Err(why) => return self.say(why, window, cx),
        };
        if let Some(owner) = self.remote_page_thread() {
            self.route_remote_terminal(
                &term,
                owner.downgrade(),
                remote.machine.clone(),
                window,
                cx,
            );
        }
        let pane = Pane::new(term, None, cx).on(remote);
        panel.update(cx, |p, cx| p.split(pane, axis, window, cx));
    }

    /// Opens a terminal on `remote`'s machine and wires it: what it prints arrives through its machine's
    /// connection (`environment_terminals.rs`), and what is typed, resized and closed here goes there once it is
    /// open (anything before waits, so the first resize isn't lost). A refusal (the Terminal scope off there, say)
    /// ends the pane with that machine's words.
    fn remote_terminal(
        &mut self,
        remote: &RemotePane,
        target: TerminalTarget,
        cx: &mut Context<Self>,
    ) -> Result<Entity<TerminalView>, SharedString> {
        let env = remote
            .env
            .upgrade()
            .ok_or_else(|| SharedString::from("That machine is no longer linked."))?;
        let e = env.read(cx);
        if e.state != ConnState::Connected {
            return Err(format!(
                "{} isn't connected, so no terminal can open there.",
                remote.machine
            )
            .into());
        }
        let client = e.client();
        // For the tab only: the folder as that machine lists it.
        let thread = target
            .thread_id
            .and_then(|id| e.threads.iter().find(|t| t.id == id));
        let cwd = match thread {
            Some(t) => t.row.worktree_path.clone().unwrap_or(t.row.cwd.clone()),
            None => e
                .projects
                .iter()
                .find(|p| p.id == target.project_id)
                .map(|p| p.path.clone())
                .unwrap_or_default(),
        };
        let id = client.next_terminal_id();
        let (terminal, events, feed, mut inputs) = Terminal::remote(80, 24, PathBuf::from(cwd));
        env.update(cx, |e, _| e.add_terminal(id, feed));
        let open = client.terminal_open(id, target, 80, 24);
        let weak = env.downgrade();
        drop(client); // the machine's client is reached through `weak`: a pane never keeps a connection up
        cx.spawn(async move |_, cx| {
            let opened = open.recv_async().await;
            // One close for both: an open that failed here may still finish there, and one whose pane ended while it
            // was on its way (the connection dropped, the open went out on the next one) has no pane here.
            let closed = weak.update(cx, |env, _| {
                let gone = opened.is_err() || !env.has_terminal(id);
                if gone {
                    drop(env.client().terminal_close(id));
                }
                if let Err(e) = &opened {
                    env.end_terminal(id, &format!("couldn't open a terminal there: {e}"));
                }
                gone
            });
            if !matches!(closed, Ok(false)) {
                return;
            }
            while let Some(input) = inputs.next().await {
                let Ok(client) = weak.read_with(cx, |env, _| env.client()) else {
                    return; // the machine was turned off or forgotten: its terminals ended with it
                };
                match input {
                    // One write at a time, in order: a paste never loses a middle chunk to a full queue there.
                    RemoteInput::Write(bytes) => {
                        if let Err(e) = client.terminal_write(id, &bytes).await {
                            let note = format!("some input didn't reach the shell there: {e}");
                            let _ = weak.update(cx, |env, _| env.note_terminal(id, &note));
                        }
                    }
                    RemoteInput::Resize { cols, lines } => {
                        drop(client.terminal_resize(id, cols, lines))
                    }
                    RemoteInput::Close => {
                        drop(client.terminal_close(id));
                        return;
                    }
                }
            }
        })
        .detach();
        Ok(cx.new(|cx| TerminalView::new(terminal, events, cx)))
    }

    /// A remote pane's Add to prompt goes to its own thread's composer. Its path links name the other machine's
    /// files, so they open nothing here.
    fn route_remote_terminal(
        &mut self,
        term: &Entity<TerminalView>,
        owner: WeakEntity<ThreadView>,
        label: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe_in(term, window, move |_, _, event, window, cx| {
            if let TerminalEvent::AddToPrompt(text) = event
                && let Some(thread) = owner.upgrade()
            {
                thread.update(cx, |t, cx| {
                    t.add_terminal_context(label.clone(), text, cx);
                    t.focus_prompt(window, cx);
                });
            }
        })
        .detach();
    }

    /// Remote tabs whose thread view is gone (its tab closed): their shells there end with them.
    pub(in crate::workspace) fn close_orphaned_remote_terminals(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let alive: Vec<gpui::EntityId> = self.env.tabs.iter().map(|(t, _)| t.entity_id()).collect();
        let gone: Vec<Entity<TerminalPanel>> = self
            .terminals
            .iter()
            .filter(|p| {
                let p = p.read(cx);
                p.panes.iter().any(|pane| pane.remote.is_some())
                    && p.owner.is_none_or(|o| !alive.contains(&o))
            })
            .cloned()
            .collect();
        for panel in gone {
            self.remove_terminal_tab(&panel, window, cx);
        }
    }
}

impl Pane {
    /// Marks this pane's shell as one on another machine.
    pub(in crate::workspace) fn on(mut self, remote: RemotePane) -> Self {
        self.remote = Some(remote);
        self
    }
}
