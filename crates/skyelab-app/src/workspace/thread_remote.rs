//! A thread on another machine in the same `ThreadView` as a local one (docs/remote.md, "One thread view"): its
//! records come from that machine's events into the same `push`, and sending, Interrupt and every answer go to
//! that machine's daemon. The composer lists that machine's models and modes (its 1.9 resources), and a send carries
//! the picks and files (1.10); that machine checks each and runs it under its own folder binding.
//!
//! Nothing here touches this machine's store, folders, git or agents: `thread` (the local store row) stays `None`, so
//! no store write can use a remote id, and the view lives in its machine's tab list, never `open_threads`.

use super::ThreadView;
use crate::environment::{ConnState, EnvEvent, Machines, RemoteEnv};
use crate::workspace::thread_model::Record;
use gpui::{Context, Entity, SharedString, Subscription, Window};
use skyelab_agent::{Mode, ModelInfo};
use skyelab_client::{Client, Pending, WatchId};
use skyelab_core::Provider;
use skyelab_protocol::{MachineResources, TurnOptions, WireAttachment};
use std::rc::Rc;

#[path = "thread_remote_answers.rs"]
mod answers;
#[path = "thread_remote_git.rs"]
mod git;
#[path = "thread_remote_sent.rs"]
mod sent;
#[cfg(test)]
pub(in crate::workspace) use git::REMOTE_FOOTER_POLL;

/// The composer's hint on another machine's thread: its `$` `/` `#` menus would list this machine's skills, commands
/// and threads, so they are off there, and its `@` menu needs a 1.14 machine; the hint names none of them.
pub(in crate::workspace) const REMOTE_PLACEHOLDER: &str = "Ask anything";

/// The other machine a remote thread view acts on, and what it knows of the thread there.
pub(in crate::workspace) struct RemoteLink {
    pub env: Entity<RemoteEnv>,
    client: Rc<Client>,
    pub host: SharedString,
    /// `None` until the first message started the thread there.
    pub thread_id: Option<i64>,
    /// This view's own watch, so closing it never ends another view's watch on the same thread.
    watch: Option<WatchId>,
    /// The last seq shown: watching again (a reconnect) replays from the start.
    last_seq: i64,
    pub title: SharedString,
    /// The folder's provider there (`Project::provider`), else the thread's account's (from that machine's resources).
    pub provider: Option<Provider>,
    /// The thread's account there as "Label · id" (ids are opaque: the serving machine maps them).
    pub account: Option<String>,
    /// That machine's models and modes for `provider` (its 1.9 resources); empty until known.
    pub models: Vec<ModelInfo>,
    pub modes: Vec<Mode>,
    /// A turn runs there: a prompt arrived and its result hasn't (or its row says it ended without one).
    pub running: bool,
    /// The thread's row said it was working when last read: its end, with no result (a crash, a Stop there),
    /// ends `running` too.
    row_working: bool,
    /// When this view started following the thread (ms): an older prompt with no result never marks it running.
    opened_ms: i64,
    /// A start or send waits for that machine's answer.
    pub sending: bool,
    /// The mode the thread runs in there, as last known: a send carries the mode only when it differs.
    known_mode: Mode,
    skipped: usize,
    footer: git::FooterFollow,
    _subs: Vec<Subscription>,
}

impl Drop for RemoteLink {
    fn drop(&mut self) {
        if let Some(w) = self.watch.take() {
            self.client.unwatch(w);
        }
    }
}

/// A provider kind as resources name it.
fn provider_of(kind: &str) -> Option<Provider> {
    Provider::ALL
        .into_iter()
        .find(|p| crate::machine_resources::kind(*p) == kind)
}

impl ThreadView {
    /// A view of `thread` (id, title) on `env`'s machine, or a new thread in its project `project_id` when `None`.
    pub fn remote(
        env: Entity<RemoteEnv>,
        project_id: i64,
        thread: Option<(i64, String)>,
        backend: super::super::Backend,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let config = skyelab_core::AccountsConfig::default();
        let mut this = Self::build(
            project_id,
            Default::default(),
            config,
            backend,
            false,
            window,
            cx,
        );
        let (thread_id, title) = match thread {
            Some((id, title)) => (
                Some(id),
                skyelab_core::hidden_text::reveal(&title)
                    .into_owned()
                    .into(),
            ),
            None => (None, "New thread".into()),
        };
        this.remote = Some(this.new_link(env, thread_id, title, cx));
        this.refresh_remote(cx);
        this.remote_scripts_follow(cx);
        this.refresh_footer(cx);
        this.read_only = false;
        this
    }

    fn new_link(
        &mut self,
        env: Entity<RemoteEnv>,
        thread_id: Option<i64>,
        title: SharedString,
        cx: &mut Context<Self>,
    ) -> RemoteLink {
        let machines = Machines::shared(cx);
        let subs = vec![
            cx.subscribe(&env, |this, _, e: &EnvEvent, cx| {
                if let EnvEvent::Thread(event) = e {
                    this.remote_event(event, cx);
                }
            }),
            // Its state, rows and resources follow the machine.
            cx.observe(&env, |this, _, cx| {
                this.refresh_remote(cx);
                this.footer_follows_connection(cx);
                this.remote_scripts_follow(cx);
            }),
            cx.observe(&machines, |this, _, cx| this.refresh_remote(cx)),
        ];
        let (client, host) = {
            let e = env.read(cx);
            (e.client(), SharedString::from(e.host.clone()))
        };
        let known_mode = thread_id
            .and_then(|id| env.read(cx).threads.iter().find(|t| t.id == id).cloned())
            .map_or(Mode::Default, |t| Mode::parse(&t.row.permission_mode));
        if thread_id.is_some() {
            self.mode = known_mode;
        }
        let watch = thread_id.map(|id| client.watch(id, 0));
        let footer = git::FooterFollow::new(env.read(cx).ups, cx);
        RemoteLink {
            env,
            client,
            host,
            thread_id,
            watch,
            last_seq: 0,
            title,
            provider: None,
            account: None,
            models: Vec::new(),
            modes: Vec::new(),
            running: false,
            row_working: false,
            opened_ms: crate::ui::now_ms(),
            sending: false,
            known_mode,
            skipped: 0,
            footer,
            _subs: subs,
        }
    }

    /// Retry or a reconnect made a new connection to the same machine: the view follows it there, keeping its rows,
    /// and its watch picks up after the last event shown.
    pub(in crate::workspace) fn rebind_remote(
        &mut self,
        env: Entity<RemoteEnv>,
        cx: &mut Context<Self>,
    ) {
        let Some(old) = self.remote.take() else {
            return;
        };
        let mut link = self.new_link(env, None, old.title.clone(), cx);
        link.thread_id = old.thread_id;
        link.last_seq = old.last_seq;
        link.known_mode = old.known_mode;
        link.running = old.running;
        link.sending = old.sending;
        link.row_working = old.row_working;
        link.watch = old.thread_id.map(|id| link.client.watch(id, old.last_seq));
        self.remote = Some(link);
        self.refresh_remote(cx);
    }

    /// Its machine was turned off, forgotten or untrusted: stop following the thread, so the client stops fetching
    /// its events. The view keeps its link (it never turns into a local view) and is dropped by its owner.
    pub(in crate::workspace) fn remote_closed(&mut self) {
        if let Some(r) = self.remote.as_mut()
            && let Some(w) = r.watch.take()
        {
            r.client.unwatch(w);
        }
    }

    /// The machine this remote view is on.
    pub(in crate::workspace) fn remote_env(&self) -> Option<&Entity<RemoteEnv>> {
        self.remote.as_ref().map(|r| &r.env)
    }

    /// The remote thread's id there.
    pub(in crate::workspace) fn remote_thread_id(&self) -> Option<i64> {
        self.remote.as_ref().and_then(|r| r.thread_id)
    }

    /// Reads the provider, account, models and modes again from the machine's rows and resources.
    fn refresh_remote(&mut self, cx: &mut Context<Self>) {
        let machines = Machines::shared(cx);
        let Some(link) = self.remote.as_mut() else {
            return;
        };
        let env = link.env.read(cx);
        let per_account = env.speaks(skyelab_protocol::GIT_MORE_SINCE_MINOR);
        let project = env.projects.iter().find(|p| p.id == self.project_id);
        if let Some(p) = project {
            self.project_name = p.name.clone().into();
        }
        let thread = link
            .thread_id
            .and_then(|id| env.threads.iter().find(|t| t.id == id));
        let host = env.host.clone();
        let resources: Option<MachineResources> = machines
            .read(cx)
            .all()
            .find(|(h, _)| h.eq_ignore_ascii_case(&host))
            .map(|(_, r)| r.clone());
        let by_account = thread.and_then(|t| {
            let a = resources
                .as_ref()?
                .accounts
                .iter()
                .find(|a| a.id == t.account_id)?;
            provider_of(&a.provider)
        });
        let provider = project
            .and_then(|p| p.provider.as_deref())
            .and_then(provider_of)
            .or(by_account);
        if let Some(t) = thread {
            use crate::ui::Status;
            let working = matches!(Status::parse(&t.status), Status::Starting | Status::Running);
            if link.row_working && !working {
                link.running = false;
                self.composer.interrupting = None;
                self.composer.stalled = false;
            }
            link.row_working = working;
            // A mode changed there (a plan approved, a pick at that machine) shows here, unless a new pick waits.
            let there = Mode::parse(&t.row.permission_mode);
            if there != link.known_mode {
                if self.mode == link.known_mode {
                    self.mode = there;
                }
                link.known_mode = there;
            }
            // The title that machine gave it (a generated one replaces the first line typed here).
            link.title = skyelab_core::hidden_text::reveal(&t.title)
                .into_owned()
                .into();
            link.account = Some(match &t.account_label {
                Some(label) => format!("{label} · {}", t.account_id),
                None => t.account_id.clone(),
            });
        }
        link.provider = provider.or(link.provider);
        // The thread's own account's list where that machine keeps one per account (Cursor, Antigravity).
        let account = thread.map(|t| t.account_id.as_str());
        link.models = crate::machine_resources::thread_models(
            resources.as_ref(),
            account,
            link.provider,
            per_account,
        );
        let offered = link.provider.and_then(|p| {
            let kind = crate::machine_resources::kind(p);
            resources?.providers.into_iter().find(|i| i.kind == kind)
        });
        // Full access is turned on at that machine, never from here (the serving machine refuses it too).
        link.modes = offered
            .map(|o| {
                Mode::ALL
                    .into_iter()
                    .filter(|m| {
                        *m != Mode::Bypass && o.permission_modes.iter().any(|p| p == m.as_str())
                    })
                    .collect()
            })
            .unwrap_or_default();
        cx.notify();
    }

    /// Whether this view can act on the other machine now: connected and trusted.
    pub(in crate::workspace) fn remote_connected(&self, cx: &gpui::App) -> bool {
        self.remote
            .as_ref()
            .is_some_and(|r| r.env.read(cx).state == ConnState::Connected)
    }

    pub(in crate::workspace) fn remote_event(
        &mut self,
        event: &skyelab_client::ThreadEvent,
        cx: &mut Context<Self>,
    ) {
        let Some(link) = self.remote.as_mut() else {
            return;
        };
        if Some(event.thread_id) != link.thread_id || event.seq <= link.last_seq {
            return;
        }
        link.last_seq = event.seq;
        let Ok(record) = Record::from_row(&event.kind, &event.payload_json) else {
            // One unreadable event (a newer format) must not hide the rest.
            link.skipped += 1;
            self.error = Some(format!("{} events couldn't be read", link.skipped).into());
            return cx.notify();
        };
        self.push_dated(&record, event.created_at, cx);
        self.remote_sent(event, &record, cx);
        let link = self.remote.as_mut().expect("set above");
        match &record {
            // A prompt older than this view with no result yet: its turn ended there without one, unless the row
            // still says it runs.
            Record::Prompt(_) | Record::Steer(_)
                if link.row_working || event.created_at >= link.opened_ms - 5_000 =>
            {
                link.running = true
            }
            Record::Agent(skyelab_agent::Event::Result { .. }) => {
                link.running = false;
                self.composer.interrupting = None;
                self.composer.stalled = false;
            }
            _ => {}
        }
        // A turn ended there since this view opened (not an old one replayed): its git state may have moved.
        let fresh = event.created_at >= link.opened_ms - 5_000;
        if fresh && matches!(record, Record::Agent(skyelab_agent::Event::Result { .. })) {
            self.refresh_footer(cx);
        }
        cx.notify();
    }

    /// The composer's send on a remote thread: the text, the picked model, effort and mode, and the files, to the
    /// other machine. The prompt shows when that machine stores it and its event comes back, so never twice.
    pub(in crate::workspace) fn remote_submit(
        &mut self,
        how: super::composer::Submit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let external = how == super::composer::Submit::External;
        let text = self.prompt.read(cx).value().trim().to_string();
        let has_files = !external && !self.composer.attachments.is_empty();
        let Some(link) = self.remote.as_ref() else {
            return;
        };
        if (text.is_empty() && !has_files) || link.sending {
            return;
        }
        if !external && self.local_command(&text, window, cx) {
            self.prompt.update(cx, |p, cx| p.set_value("", window, cx));
            self.restore_draft(window, cx);
            return cx.notify();
        }
        if crate::workspace::side_chat::side_question(&text).is_some() {
            self.composer.notice = Some("Side chats run on this machine's threads only.".into());
            return cx.notify();
        }
        if let Some(why) = skyelab_core::prompt::over_limit(&self.with_contexts(&text, external)) {
            self.composer.notice = Some(why.into());
            return cx.notify();
        }
        // The client would refuse it anyway; say so and keep what was typed.
        if !self.remote_connected(cx) {
            let host = self
                .remote
                .as_ref()
                .map(|r| r.host.clone())
                .unwrap_or_default();
            self.error = Some(format!("Not connected to {host}. Your text is kept.").into());
            return cx.notify();
        }
        let files = self.take_attachments(external);
        let options = self.remote_options(&files, cx);
        let text = self.take_contexts(text, external);
        self.error = None;
        self.composer.menu = None;
        self.prompt.update(cx, |p, cx| p.set_value("", window, cx));
        self.restore_draft(window, cx);
        self.own_list().scroll_to_end();
        let link = self.remote.as_mut().expect("checked above");
        link.sending = true;
        let sent_mode = options.mode.as_deref().map(Mode::parse);
        match link.thread_id {
            Some(id) => {
                let pending = link.client.send_message_with(id, text.clone(), options);
                self.await_remote(pending, (text, files), window, cx, move |this, (), _| {
                    if let (Some(m), Some(r)) = (sent_mode, this.remote.as_mut()) {
                        r.known_mode = m;
                    }
                });
            }
            None => {
                let pending = link
                    .client
                    .start_thread_with(self.project_id, text.clone(), options);
                let title: String = skyelab_core::hidden_text::reveal(&text)
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .take(60)
                    .collect();
                self.await_remote(pending, (text, files), window, cx, move |this, id, cx| {
                    if let Some(r) = this.remote.as_mut() {
                        r.thread_id = Some(id);
                        r.title = title.into();
                        r.known_mode = sent_mode.unwrap_or(r.known_mode);
                        r.watch = Some(r.client.watch(id, 0));
                    }
                    cx.emit(super::ThreadViewEvent::RemoteStarted);
                });
            }
        }
        cx.notify();
    }

    /// What a send carries besides its text. Empty (nothing picked, the mode as it runs there, no files) goes out as a
    /// plain call any machine takes.
    fn remote_options(&self, files: &[skyelab_agent::Attachment], cx: &gpui::App) -> TurnOptions {
        let known = self.remote.as_ref().map_or(Mode::Default, |r| r.known_mode);
        TurnOptions {
            model: self.composer.pick.model.clone(),
            effort: self.composer.pick.effort.clone(),
            mode: (self.mode != known).then(|| self.mode.as_str().to_owned()),
            attachments: files
                .iter()
                .map(|a| WireAttachment::new(a.name.clone(), &a.data))
                .collect(),
            worktree: self.remote_new_worktree(),
            worktree_base: self.remote_worktree_base(cx),
        }
    }

    /// Applies the other machine's answer when it comes, never waiting on the UI thread. On an error it says why and
    /// puts the text and files back, unless the user has typed something new meanwhile.
    fn await_remote<T: 'static>(
        &mut self,
        pending: Pending<T>,
        (text, files): (String, Vec<skyelab_agent::Attachment>),
        window: &mut Window,
        cx: &mut Context<Self>,
        on_ok: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let reply = pending.recv_async().await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(r) = this.remote.as_mut() {
                    r.sending = false;
                }
                match reply {
                    Ok(value) => on_ok(this, value, cx),
                    Err(e) => {
                        this.error = Some(answers::shown(&e));
                        if this.prompt.read(cx).value().is_empty() {
                            this.prompt
                                .update(cx, |p, cx| p.set_value(text, window, cx));
                            this.composer.attachments.splice(0..0, files);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
