//! A thread tab: a prompt, and the agent session it starts under the folder's bound account.
//!
//! Store writes and every Session call run off the UI thread: SQLite is file I/O, and killing
//! reaps the child while holding the session lock.

use super::thread_model::{Item, Record, limit_after, replay};
use super::{Backend, SharedStore, lock};
use crate::ui::{TextInput, motion::Appeared};
use anyhow::Result;
use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, SharedString,
    Subscription, Task, Window, actions,
};
use skyelab_agent::{Mode, Session};
use skyelab_core::AccountsConfig;
use skyelab_store::Thread;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

actions!(skyelab, [SendPrompt, Interrupt, Stop, RestartAgentSession]);

pub(super) const CONTEXT: &str = "Thread";

#[path = "thread_access.rs"]
mod access;
#[path = "thread_answers.rs"]
mod answers;
/// The composer under the thread (`composer.rs` and its parts).
#[path = "composer.rs"]
pub(super) mod composer;
#[path = "thread_follow_up.rs"]
mod follow_up;
#[path = "thread_launch.rs"]
mod launch;
#[path = "thread_mode.rs"]
mod mode;
#[path = "plan_review.rs"]
pub(super) mod plan_review;
#[path = "thread_release.rs"]
pub(super) mod release;
#[path = "thread_restart.rs"]
mod restart;
#[path = "thread_resume.rs"]
mod resume;
pub(in crate::workspace) use resume::{can_continue, history_refusal};
#[path = "thread_push.rs"]
mod push;
#[path = "thread_remote.rs"]
pub(super) mod remote_link;
#[path = "thread_saves.rs"]
mod saves;
#[path = "thread_session.rs"]
mod session;
#[path = "thread_stop.rs"]
mod stop;
#[path = "thread_teardown.rs"]
mod teardown;
#[path = "thread_window.rs"]
mod window_owner;
pub(in crate::workspace) use window_owner::{Motion, PLACEHOLDER, Timeline};

#[path = "thread_context.rs"]
pub(super) mod context_meter;
#[path = "thread_event.rs"]
mod event;
pub use super::thread_details::ChildLink;
pub use event::{GitAction, ThreadViewEvent};

pub struct ThreadView {
    /// Debug mode's live count (docs/debugging.md): growing as threads close is a leak.
    _live: skyelab_core::debug::Live,
    pub(super) focus: FocusHandle,
    /// The docked ask's Deny button (`ItemsView::ask_focus`), where the focus lands after a card is answered.
    ask_focus: FocusHandle,
    /// The last card's answer landed on the empty prompt with no card waiting yet: Claude asks one call at a time, so
    /// the next card may follow, and the focus moves on to its Deny if the user hasn't typed or moved it (#219).
    pub(super) card_follows: bool,
    pub(super) project_id: i64,
    /// The project's name, as the sidebar shows it (kept current across renames).
    pub(super) project_name: SharedString,
    pub(super) cwd: PathBuf,
    pub(super) config: AccountsConfig,
    /// The account a new thread in `cwd` would start under now, for display (touches the disk, so never in render).
    pub(super) folder_account: Option<skyelab_core::Account>,
    pub(super) backend: Backend,
    pub(super) prompt: Entity<TextInput>,
    pub(super) thread: Option<Thread>,
    pub(super) session: Option<Arc<Mutex<Session>>>,
    /// Prompts the session was sent that haven't had their result yet. The row says `idle` only at zero, so a
    /// follow-up queued behind a running turn keeps its child slot until that one is done too.
    pub(super) turns: Arc<std::sync::atomic::AtomicUsize>,
    /// The folder was unbound at send time; the view shows the bind call to action.
    pub(super) needs_binding: bool,
    pub(super) items: super::thread_model::Items,
    /// `Some(resets_at)` while the account's usage limit holds the agent back.
    pub(super) limited: Option<Option<i64>>,
    /// `/clear` ran and no agent has reported a session since: the next start is a new session (`composer_clear.rs`).
    pub(super) new_session: bool,
    pub(super) context: context_meter::Reading,
    /// Redraws the limit banner (`limit_banner.rs`).
    pub(super) limit_tick: Option<Task<()>>,
    /// The timeline's list state, one per window that shows the thread (`window_owner::Lists`).
    pub(super) lists: window_owner::Lists,
    /// Rows a live record just added: from this index on, and when (the insertion fade). Never set by loads.
    pub(super) appeared: Option<(usize, Appeared)>,
    expanded: HashSet<String>,
    /// Turn files, the find bar, a closed failure banner.
    pub(super) timeline: super::turn_files::Timeline,
    /// Unsent AskUserQuestion picks, by ask id.
    pub(super) drafts: std::collections::HashMap<String, super::ask_cards::QuestionDraft>,
    pub(super) error: Option<SharedString>,
    pub(super) starting: bool,
    /// When the running (or last) turn's prompt was sent (epoch ms): the "Working 1m 12s" timers.
    pub(super) turn_started_ms: Option<i64>,
    /// How long the running turn took to its first streamed text (analytics).
    pub(super) first_token_ms: Option<i64>,
    /// Since when the turn waits on the user's answer (`pause_while_asked`).
    pub(super) asked_ms: Option<i64>,
    pub(super) _tick: Option<Task<()>>,
    /// Hooks the agent runs now, newest last.
    pub(super) hooks: Vec<super::thread_hooks::Hook>,
    /// The launch that hasn't reported its session or output yet: the working row names its step
    pub(super) startup: Option<super::thread_hooks::Startup>,
    /// A resume's prompt, kept until its session answers: rerun anew if it was gone.
    pub(super) resumed_prompt: Option<String>,
    /// Images sent in this thread, by shown text, for the thumbnails and viewer: kept in the store too (#252).
    pub(super) sent: super::sent_message::SentMessages,
    /// Set when the resumed session was gone: rerun when this agent has ended.
    pub(super) rerun: Option<String>,
    /// Started without the user (delegated, or from another device): marked unread when it gets one.
    pub(super) background: bool,
    /// The window that owns it (last showed it): its prompt lives there; only it acts on the view's events.
    pub(super) window: gpui::AnyWindowHandle,
    stop_requested: bool,
    /// Bumped by every launch; a pump from an earlier launch never ends a later one.
    pub(super) launches: u64,
    /// Nothing to send to: the agent never reported a session id to resume, or a reopened
    /// thread's row is still loading.
    pub(super) read_only: bool,
    /// The pick the last turn ran with, once the user changes it: the next prompt stores the switch.
    pub(super) switched_from: Option<skyelab_store::ModelChoice>,
    pub(super) wt: super::thread_worktree::WorktreeState,
    /// The header's branch picker, on the folder this view opened on.
    pub(super) branch_picker: Entity<super::branch_picker::BranchPicker>,
    /// The header's Run menu: the project's scripts.
    pub(super) scripts: Entity<super::scripts::ScriptMenu>,
    /// Why continuing this thread was refused (its folder no longer resolves to its account).
    pub(super) resume_refused: Option<SharedString>,
    /// Records the store refused, held for a retry, and how many (shown as a warning).
    unsaved: saves::Unsaved,
    pub(super) unsaved_events: usize,
    retrying_saves: bool,
    /// The thread whose agent started this one: (id, title).
    pub(super) parent: Option<(i64, SharedString)>,
    /// Or the other machine's agent that did.
    pub(super) remote_parent: Option<skyelab_store::DelegatedOrigin>,
    /// A delegated start runs only under the account its delegation was approved for.
    pub(super) required_account: Option<String>,
    /// The multi-model send this draft is one model of: written on its row at launch.
    pub(super) compare_group: Option<i64>,
    /// The scheduled task this new thread runs for: written on its row (the sidebar's badge).
    pub(super) scheduled_task: Option<i64>,
    pub(super) children: Vec<ChildLink>,
    /// The details card's state for this thread.
    pub(super) details: super::thread_details::Details,
    /// Which tool calls the agent makes without asking: stored on the row, used at every launch.
    pub(super) mode: Mode,
    /// Full access was picked and waits for the user to confirm it.
    pub(super) confirm_bypass: bool,
    /// The permissions popover's segments, one per `Mode::ALL` entry, so it opens on the picked one.
    pub(super) mode_focus: Vec<gpui::FocusHandle>,
    /// Mode writes run one at a time, each writing the newest pick, so two quick picks can't land out of order.
    mode_writes: Arc<Mutex<()>>,
    mode_now: Arc<std::sync::atomic::AtomicUsize>,
    /// This session's right to SkyeLab's MCP tools; dropped when the agent is gone.
    grant: Option<super::orchestrate::Grant>,
    pub(super) send_chain: Option<Task<()>>,
    /// Answered with the next follow-up's result, once its store write (and slot claim) ran.
    pub(super) on_sent: Option<flume::Sender<Result<(), String>>>,
    /// Attachments, menus, the model pick, the queue and the footer (`composer_state.rs`).
    pub(super) composer: composer::Composer,
    /// The rows and minimap, cached so a composer-only redraw (caret blink) doesn't rebuild them.
    pub(super) timeline_view: Entity<super::timeline_view::TimelineView>,
    _pump: Option<Task<()>>,
    /// Ends the agent once it has sat idle a while (`thread_release.rs`).
    pub(super) release: release::Release,
    _task: Option<Task<()>>,
    pub(super) _subs: Vec<Subscription>,
    pub(super) _watch: Option<Task<()>>,
    /// Set when the thread is on another machine (`thread_remote.rs`): `thread` and `session` then stay `None`.
    pub(super) remote: Option<remote_link::RemoteLink>,
}

impl EventEmitter<ThreadViewEvent> for ThreadView {}

impl ThreadView {
    pub fn new(
        project: &skyelab_store::Project,
        config: AccountsConfig,
        backend: Backend,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(
            project.id,
            project.path.clone(),
            config,
            backend,
            true,
            window,
            cx,
        );
        this.project_name = project.name.clone().into();
        this.load_composer(cx);
        this.init_extras(window, cx);
        this
    }

    /// Reopens a stored thread and replays its events.
    pub fn open(
        thread: Thread,
        config: AccountsConfig,
        backend: Backend,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(
            thread.project_id,
            thread.cwd.clone(),
            config,
            backend,
            true,
            window,
            cx,
        );
        let (store, id) = (this.backend.store.clone(), thread.id);
        this.thread = Some(thread);
        this.load_composer(cx);
        this.init_extras(window, cx);
        // Read-only until the fresh row below says whether there's a session to resume.
        this.read_only = true;
        this._task = Some(cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_spawn(async move {
                    // The sidebar's copy can predate the init event that stored the session id.
                    let row = lock(&store)?.thread(id)?;
                    let parent = match row.as_ref().and_then(|t| t.parent_thread_id) {
                        Some(p) => lock(&store)?.thread(p)?.map(|t| (t.id, t.title.into())),
                        None => None,
                    };
                    let children = super::thread_details::load_links(&*lock(&store)?, id)?;
                    let rows = lock(&store)?.events_since(id, 0)?;
                    // One unreadable row (an older format) must not hide the rest of the thread.
                    let records: Vec<_> = rows
                        .iter()
                        .filter_map(|e| {
                            Some((
                                Record::from_row(&e.kind, &e.payload_json).ok()?,
                                e.created_at,
                            ))
                        })
                        .collect();
                    let sides = lock(&store)?.side_chats(id)?;
                    let sides = sides.into_iter().map(|t| (t.id, t.title.into())).collect();
                    let from = lock(&store)?.delegated_from(id)?;
                    let lineage = (parent, children, sides, from);
                    let mark = lock(&store)?.scroll_mark(id)?;
                    // Unreadable files and chips leave their messages' text only; the thread still opens.
                    let images = lock(&store)?.sent_images(id).unwrap_or_default();
                    let images = (images, lock(&store)?.sent_messages(id).unwrap_or_default());
                    let rows_read = (rows.len() - records.len(), records, mark, images);
                    anyhow::Ok((row, lineage, rows_read))
                })
                .await;
            let _ = this.update(cx, |this, cx| match loaded {
                Ok((row, (parent, children, sides, from), (skipped, records, mark, images))) => {
                    this.sent.load(images.0, images.1);
                    if let Some(row) = row {
                        this.mode = super::side_chat::row_mode(&row);
                        this.thread = Some(row);
                    }
                    this.parent = parent;
                    this.remote_parent = from;
                    this.children = children;
                    this.details.side_chats = sides;
                    this.finish(cx);
                    let fork_made = this.thread.as_ref().filter(|t| t.forked_from.is_some());
                    let fork_made = fork_made.map(|t| t.created_at);
                    let _span = tracing::info_span!("thread.replay").entered();
                    for (r, at) in &records {
                        replay(&mut this.items, r, *at, fork_made);
                        this.limited = limit_after(this.limited, r);
                        this.new_session = composer::new_session_after(this.new_session, r);
                        this.note_model(r, false);
                        // A fork's copied rows are its source's processes, not its own.
                        if fork_made.is_none_or(|made| *at > made) {
                            super::thread_details::fold_mcp(&mut this.details.mcp, r);
                        }
                        this.note_context(r);
                    }
                    this.lists.reset(this.items.len(), cx);
                    this.lists.restore(mark);
                    crate::debug_mode::launch_milestone("thread replayed");
                    this.load_turn_files(cx);
                    if skipped > 0 {
                        this.error =
                            Some(format!("{skipped} stored events couldn't be read").into());
                    }
                    cx.notify();
                }
                Err(e) => this.show_error(e, cx),
            });
        }));
        this
    }

    /// `local`: the folder is on this machine (a remote view has none to watch or read git in).
    fn build(
        project_id: i64,
        cwd: PathBuf,
        config: AccountsConfig,
        backend: Backend,
        local: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let prompt = window_owner::new_prompt(window, cx);
        let subs = vec![
            window_owner::prompt_subscription(&prompt, window, cx),
            // A send shortcut or rich text switch changed in Settings reaches the prompt now, focused or not.
            cx.observe_global::<super::thread_extras::prefs::ThreadPrefs>(|this, cx| {
                window_owner::follow_send_shortcut(&this.prompt, cx)
            }),
            cx.on_app_quit(|this, _| this.quitting()),
        ];
        let lists = window_owner::Lists::new(window.window_handle(), cx);
        let watch = local
            .then(|| super::folder_watch::watch(&cwd, cx, Self::folder_changed))
            .flatten();
        let owner = cx.weak_entity();
        let branch_picker = cx.new(|cx| {
            super::branch_picker::BranchPicker::new(owner.clone(), cwd.clone(), window, cx)
        });
        let scripts = cx.new(|cx| {
            super::scripts::ScriptMenu::new(owner, backend.store.clone(), project_id, window, cx)
        });
        let this = cx.entity();
        let timeline_view = cx.new(|cx| super::timeline_view::TimelineView::new(&this, cx));
        Self {
            window: window.window_handle(),
            branch_picker,
            scripts,
            folder_account: config.thread_account(&cwd, None).ok().cloned(),
            _live: skyelab_core::debug::Live::new("thread views"),
            focus: cx.focus_handle(),
            ask_focus: cx.focus_handle(),
            card_follows: false,
            project_id,
            // The folder's name until the workspace names the project (`new` and `open_stored` do at once).
            project_name: cwd.file_name().map_or_else(
                || cwd.display().to_string().into(),
                |n| n.to_string_lossy().into_owned().into(),
            ),
            cwd,
            config,
            backend,
            prompt,
            thread: None,
            session: None,
            needs_binding: false,
            items: Default::default(),
            limited: None,
            new_session: false,
            context: Default::default(),
            limit_tick: None,
            lists,
            appeared: None,
            expanded: HashSet::new(),
            timeline: Default::default(),
            drafts: Default::default(),
            error: None,
            starting: false,
            turn_started_ms: None,
            first_token_ms: None,
            asked_ms: None,
            _tick: None,
            hooks: Vec::new(),
            startup: None,
            resumed_prompt: None,
            sent: Default::default(),
            rerun: None,
            background: false,
            stop_requested: false,
            launches: 0,
            read_only: false,
            switched_from: None,
            wt: Default::default(),
            resume_refused: None,
            unsaved: Default::default(),
            unsaved_events: 0,
            retrying_saves: false,
            turns: Arc::default(),
            parent: None,
            remote_parent: None,
            required_account: None,
            compare_group: None,
            scheduled_task: None,
            children: Vec::new(),
            details: Default::default(),
            mode: Mode::Default,
            confirm_bypass: false,
            mode_focus: Mode::ALL.iter().map(|_| cx.focus_handle()).collect(),
            mode_writes: Arc::default(),
            mode_now: Arc::default(),
            grant: None,
            send_chain: None,
            on_sent: None,
            composer: Default::default(),
            timeline_view,
            _pump: None,
            release: Default::default(),
            _task: None,
            _watch: watch,
            _subs: subs,
            remote: None,
        }
    }

    /// May start or drive other threads: its agent runs (or is starting) and the user hasn't stopped it.
    pub(super) fn is_live(&self) -> bool {
        (self.session.is_some() || self.starting) && !self.stop_requested
    }

    pub(in crate::workspace) fn show_error(&mut self, e: anyhow::Error, cx: &mut Context<Self>) {
        self.error = Some(format!("{e:#}").into());
        cx.notify();
    }

    pub(super) fn send_prompt(
        &mut self,
        _: &SendPrompt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit(composer::Submit::Send, window, cx);
    }
}

impl Focusable for ThreadView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
