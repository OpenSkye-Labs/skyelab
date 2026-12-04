//! The branch picker in a thread's header (T3's branch toolbar): the folder's local branches, a search, and
//! "Create branch" from the typed text. On a local thread a pick switches the folder's checkout; with uncommitted
//! changes it asks first (stash them, or take them along). A new thread set to run in a worktree picks the
//! worktree's base branch instead ("From <branch>"), and nothing in the folder changes.

use super::thread::{ThreadView, ThreadViewEvent};
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::TestSupportExt as _;
use crate::ui::TextField;
use crate::ui::TextInput;
use crate::ui::{h_flex, v_flex};
use gpui::Focusable as _;
use gpui::{
    AppContext as _, Context, Entity, FontWeight, SharedString, Task, WeakEntity, Window, div,
    prelude::*, px,
};
use skyelab_git::{Branches, OnDirty, Status};
use std::path::PathBuf;

#[path = "branch_picker_anchored.rs"]
mod anchored;

/// The most rows listed at once; the search narrows a longer list.
const MAX_ROWS: usize = 50;

pub struct BranchPicker {
    owner: WeakEntity<ThreadView>,
    pub(super) dir: PathBuf,
    pub(super) open: bool,
    /// Open in the footer chip's popover (`anchored_in`), not the details card: the window it is open in.
    pub(super) anchored: Option<gpui::AnyWindowHandle>,
    pub(super) branches: Branches,
    pub(super) query: Entity<TextInput>,
    pub(super) error: Option<SharedString>,
    /// The error is a refusal while the agent works: the picker offers Stop in place, for the turn when
    /// `refused_turn`, else for the agent's background work.
    pub(super) offers_stop: bool,
    refused_turn: bool,
    /// A switch the uncommitted changes held back: the branch, and the status the user is asked about.
    pub(super) dirty: Option<(String, Status)>,
    /// The working tree's snapshot when `dirty` was shown, so a confirm also catches edits to the same files.
    shown_tree: Option<String>,
    /// The worktree base picked for a new thread (`None`: the current branch).
    pub(super) base: Option<String>,
    busy: bool,
    /// Where the focus goes back to when the list closes: the search it took is no longer drawn then.
    return_focus: Option<(gpui::AnyWindowHandle, gpui::FocusHandle)>,
    _load: Option<Task<()>>,
    /// A switch or create; apart from `_load`, so reopening the list never drops it.
    _switch: Option<Task<()>>,
    /// Redraws the list as the query changes.
    _query: gpui::Subscription,
    _enter: gpui::Subscription,
}

/// How a switch or create ended, when git didn't fail.
enum Outcome {
    Done,
    /// Uncommitted changes held it back: the status and snapshot to ask about.
    HeldBack(Status, Option<String>),
}

impl BranchPicker {
    pub fn new(
        owner: WeakEntity<ThreadView>,
        dir: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query =
            cx.new(|cx| TextInput::new(window, cx).placeholder("Search or create a branch"));
        let _query = cx.observe(&query, |_, _, cx| cx.notify());
        let _enter = cx.subscribe(
            &query,
            |this: &mut Self, _, e: &crate::ui::TextInputEvent, cx| {
                if let crate::ui::TextInputEvent::PressEnter { .. } = e {
                    this.enter(cx);
                }
            },
        );
        let mut this = Self {
            owner,
            dir,
            open: false,
            anchored: None,
            branches: Branches::default(),
            query,
            error: None,
            offers_stop: false,
            refused_turn: false,
            dirty: None,
            shown_tree: None,
            base: None,
            busy: false,
            return_focus: None,
            _load: None,
            _switch: None,
            _query,
            _enter,
        };
        this.reload(cx);
        this
    }

    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        if open {
            self.error = None;
            self.offers_stop = false;
            self.reload(cx);
        } else {
            self.dirty = None;
            if let Some(win) = self.anchored.take() {
                // Closes the popover from inside it, where the search has the focus; it puts the focus back itself.
                cx.defer(move |cx| {
                    let _ = win.update(cx, |_, window, cx| {
                        window.dispatch_action(Box::new(crate::ui::ClosePopover), cx)
                    });
                });
            }
            if let Some((win, to)) = self.return_focus.take() {
                let query = self.query.clone();
                cx.defer(move |cx| {
                    let _ = win.update(cx, |_, window, cx| {
                        if query.read(cx).focus_handle(cx).is_focused(window) {
                            to.focus(window, cx);
                        }
                    });
                });
            }
        }
        cx.notify();
    }

    /// Opens the list with the search focused, so typing narrows it (or names a new branch) at once.
    pub fn open_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.anchored = None;
        self.set_open(true, cx);
        let search = self.query.read(cx).focus_handle(cx);
        let back = window.focused(cx).filter(|h| *h != search).or_else(|| {
            let owner = self.owner.upgrade()?;
            Some(owner.read(cx).focus_handle(cx))
        });
        self.return_focus = back.map(|h| (window.window_handle(), h));
        self.query.update(cx, |q, cx| q.focus(window, cx));
    }

    /// Picking sets the worktree base rather than switching: a new thread that will run in its own worktree.
    fn picks_base(&self, cx: &gpui::App) -> bool {
        self.owner.upgrade().is_some_and(|o| {
            let o = o.read(cx);
            o.thread.is_none() && o.wt.use_worktree
        })
    }

    /// The trigger's label: the checkout's branch, or the base a new worktree starts from.
    /// `picks_base` as [`Self::picks_base`] says, passed in since the owner is mid-render when this is asked.
    pub fn label(&self, picks_base: bool) -> String {
        let current = self.branches.current.as_deref().unwrap_or("detached HEAD");
        if picks_base {
            format!("From {}", self.base.as_deref().unwrap_or(current))
        } else {
            current.to_owned()
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        // A remote thread: no folder here.
        if self.dir.as_os_str().is_empty() {
            return;
        }
        let dir = self.dir.clone();
        let task = cx.background_spawn(async move { skyelab_git::branches(&dir) });
        self._load = Some(cx.spawn(async move |this, cx| {
            let loaded = task.await;
            let _ = this.update(cx, |this, cx| {
                // Unreadable (not a repo, say): an empty list, and the header shows no picker.
                this.branches = loaded.unwrap_or_default();
                cx.notify();
            });
        }));
    }

    /// The folder's checkout must not change under the agent's live work: a running turn, or work it runs between
    /// turns (a background command, a subagent, an open approval). A plain idle agent runs nothing.
    fn refuse_while_running(&mut self, cx: &mut Context<Self>) -> bool {
        let (turn, background) = self.owner.upgrade().map_or((false, false), |o| {
            let o = o.read(cx);
            (o.working(), o.holds_background_work())
        });
        (self.offers_stop, self.refused_turn) = (turn || background, turn);
        let refusal = match (turn, background) {
            (true, _) => "Stop the turn before switching branches.",
            (false, true) => {
                "The agent's background work is still running. Stop the agent before switching branches."
            }
            (false, false) => return false,
        };
        self.error = Some(refusal.into());
        cx.notify();
        true
    }

    /// The refusal's Stop, for what it refused: the turn (the agent stays; one still starting is stopped), or the agent
    /// with its background work. Nothing when that already ended by itself.
    pub(super) fn stop_turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let turn = self.refused_turn;
        if let Some(owner) = self.owner.upgrade() {
            owner.update(cx, |t, cx| {
                if turn && t.turn_running() {
                    t.interrupt(&super::thread::Interrupt, window, cx)
                } else if (turn && t.working()) || (!turn && t.holds_background_work()) {
                    t.stop(&super::thread::Stop, window, cx)
                }
            });
        }
        (self.error, self.offers_stop) = (None, false);
        cx.notify();
    }

    pub(super) fn pick(&mut self, name: String, cx: &mut Context<Self>) {
        if self.picks_base(cx) {
            self.base = (self.branches.current.as_ref() != Some(&name)).then_some(name);
            self.set_open(false, cx);
            return;
        }
        if self.branches.current.as_ref() == Some(&name) {
            self.set_open(false, cx);
            return;
        }
        if self.branches.elsewhere.contains(&name) {
            self.error = Some(
                format!("{name} is checked out in another worktree; git can't switch to it here.")
                    .into(),
            );
            cx.notify();
            return;
        }
        self.switch(name, OnDirty::Refuse, None, cx);
    }

    /// Runs a switch. With `shown`, the status the user confirmed: the switch is refused, and asked again, if the
    /// folder's changes are no longer exactly those (the same files with the same content).
    pub(super) fn switch(
        &mut self,
        name: String,
        on_dirty: OnDirty,
        shown: Option<Status>,
        cx: &mut Context<Self>,
    ) {
        if self.busy || self.refuse_while_running(cx) {
            return;
        }
        self.busy = true;
        let dir = self.dir.clone();
        let target = name.clone();
        let shown_tree = self.shown_tree.clone();
        let task = cx.background_spawn(async move {
            let now = skyelab_git::status(&dir)?;
            let tree = skyelab_git::snapshot_tree(&dir).ok();
            if let Some(shown) = shown
                && (shown != now || shown_tree != tree)
            {
                return Ok(Outcome::HeldBack(now, tree)); // changed since the user looked
            }
            match skyelab_git::switch_branch(&dir, &target, on_dirty) {
                Err(skyelab_git::Error::Dirty(_)) => Ok(Outcome::HeldBack(now, tree)),
                other => other.map(|()| Outcome::Done),
            }
        });
        self.finish(name, task, cx);
    }

    pub(super) fn create(&mut self, name: String, cx: &mut Context<Self>) {
        if self.busy || self.refuse_while_running(cx) {
            return;
        }
        self.busy = true;
        let dir = self.dir.clone();
        let target = name.clone();
        let task = cx.background_spawn(async move {
            skyelab_git::create_branch(&dir, &target).map(|()| Outcome::Done)
        });
        self.finish(name, task, cx);
    }

    fn finish(
        &mut self,
        name: String,
        task: Task<skyelab_git::Result<Outcome>>,
        cx: &mut Context<Self>,
    ) {
        self._switch = Some(cx.spawn(async move |this, cx| {
            let done = task.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match done {
                    Ok(Outcome::Done) => {
                        this.set_open(false, cx);
                        this.reload(cx);
                        if let Some(owner) = this.owner.upgrade() {
                            owner.update(cx, |t, cx| {
                                // The details card's branch row reads the footer.
                                t.refresh_footer(cx);
                                cx.emit(ThreadViewEvent::FilesChanged)
                            });
                        }
                    }
                    Ok(Outcome::HeldBack(status, tree)) => {
                        (this.dirty, this.shown_tree) = (Some((name, status)), tree)
                    }
                    Err(e) => this.error = Some(format!("{e:#}").into()),
                }
                cx.notify();
            });
        }));
    }
}

impl Render for BranchPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("BranchPicker");
        let theme = cx.theme();
        let typed = self.query.read(cx).value().trim().to_owned();
        let picks_base = self.picks_base(cx);
        let stop_label = if self.refused_turn {
            "Stop turn"
        } else {
            "Stop agent"
        };
        let needle = typed.to_lowercase();
        let rows: Vec<String> = self
            .branches
            .local
            .iter()
            .filter(|b| b.to_lowercase().contains(&needle))
            .take(MAX_ROWS)
            .cloned()
            .collect();
        let any_rows = !rows.is_empty();
        let exists = self.branches.local.contains(&typed);
        let chosen = if picks_base {
            self.base.clone().or(self.branches.current.clone())
        } else {
            self.branches.current.clone()
        };
        let caption = |text: &'static str| {
            div()
                .debug_selector(|| "branch-caption".into())
                .px_2p5()
                .pt_1()
                .text_size(ui::META)
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .child(text)
        };
        let list = v_flex()
            .id("branch-list")
            .max_h(px(320.))
            .overflow_y_scroll()
            .a11y_scroll_area()
            .gap_0p5()
            .children(rows.into_iter().enumerate().map(|(i, name)| {
                let selected = chosen.as_ref() == Some(&name);
                let current = self.branches.current.as_ref() == Some(&name);
                let note = if current {
                    Some("current")
                } else if self.branches.elsewhere.contains(&name) {
                    Some("in a worktree")
                } else {
                    None
                };
                let picked = name.clone();
                ui::row(("branch", i), selected, theme)
                    .aria_label(name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| this.pick(picked.clone(), cx)))
                    .child(div().flex_1().min_w_0().truncate().child(name))
                    .children(note.map(|n| {
                        div()
                            .text_size(ui::META)
                            .text_color(theme.muted_foreground)
                            .child(n)
                    }))
            }));
        let dirty = self.dirty.clone().map(|(name, status)| {
            let files = super::worktree::changed_files(&status).len();
            let plural = if files == 1 { "" } else { "s" };
            let (stash_to, carry_to) = ((name.clone(), status.clone()), (name.clone(), status));
            v_flex()
                .id("branch-dirty")
                .p_2()
                .gap_1p5()
                .rounded(ui::RADIUS)
                .border_1()
                .border_color(theme.warning)
                .child(div().text_size(ui::META).child(format!(
                    "{files} uncommitted change{plural}. Switching to {name}:"
                )))
                .child(
                    h_flex()
                        .gap_1()
                        .child(
                            Button::new("branch-stash")
                                .xsmall()
                                .outline()
                                .label("Stash and switch")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let (n, s) = stash_to.clone();
                                    this.switch(n, OnDirty::Stash, Some(s), cx)
                                })),
                        )
                        .child(
                            Button::new("branch-carry")
                                .xsmall()
                                .outline()
                                .label("Take changes along")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let (n, s) = carry_to.clone();
                                    this.switch(n, OnDirty::Carry, Some(s), cx)
                                })),
                        )
                        .child(
                            Button::new("branch-cancel")
                                .xsmall()
                                .ghost()
                                .label("Cancel")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.dirty = None;
                                    cx.notify();
                                })),
                        ),
                )
        });
        v_flex()
            .id("branch-picker")
            .test_support()
            .w(px(280.))
            .gap_1()
            .child(
                TextField::new(&self.query)
                    .small()
                    .accessibility_label("Filter branches"),
            )
            .when(picks_base || any_rows, |v| {
                v.child(caption(if picks_base {
                    "Base for the new worktree"
                } else {
                    "Branches"
                }))
            })
            .child(list)
            .when(!picks_base && !typed.is_empty() && !exists, |v| {
                let name = typed.clone();
                let label = format!("Create branch \"{typed}\"");
                let busy = self.busy;
                let only = self.creates(&typed, cx);
                v.child(
                    ui::row_surface(h_flex(), "branch-create", only, theme)
                        .test_support()
                        .py_1()
                        .text_size(ui::META)
                        .aria_label(label.clone())
                        .when(busy, |r| r.opacity(0.5))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !busy {
                                this.create(name.clone(), cx)
                            }
                        }))
                        .child(div().flex_1().min_w_0().truncate().child(label)),
                )
            })
            .children(dirty)
            .children(self.error.clone().map(|e| {
                h_flex()
                    .px_2p5()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(ui::META)
                            .text_color(crate::ui::ink(theme, theme.danger))
                            .child(e),
                    )
                    .when(self.offers_stop, |row| {
                        row.child(
                            Button::new("branch-stop")
                                .xsmall()
                                .outline()
                                .label(stop_label)
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.stop_turn(window, cx)),
                                ),
                        )
                    })
            }))
    }
}
