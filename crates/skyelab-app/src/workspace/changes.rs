//! The Changes tab: a folder's changed files (as a folder tree) and their diff against `HEAD`, or against the
//! commit a worktree thread started from; unified or split, clipped or wrapped, with find (T3's DiffPanel).

#[cfg(test)]
#[path = "diff_comment_view_test.rs"]
mod comment_view_test;
#[path = "changes_comments.rs"]
mod comments;
#[path = "changes_find.rs"]
mod find;
#[path = "changes_pr.rs"]
pub(super) mod pr;
#[path = "changes_rows.rs"]
mod rows;
#[cfg(test)]
#[path = "diff_comment_split_click_test.rs"]
mod split_click_test;

use super::changes_model::{self, Changes, Scope};
use super::changes_tree::{self, SplitRow, TreeRow};
use super::thread::ThreadView;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TextInput;
use crate::ui::{h_flex, v_flex};
use gpui::{
    App, Context, Entity, FocusHandle, Focusable, FontWeight, ListAlignment, ListOffset, ListState,
    MouseButton, SharedString, Task, Window, actions, div, list, prelude::*, px,
};
use std::collections::HashSet;
use std::path::PathBuf;

pub(super) use find::bind_keys;
#[cfg(test)]
pub(super) use rows::file_rows_built;

actions!(skyelab, [RefreshChanges]);

const CONTEXT: &str = "Changes";
/// A diff row's height while lines are clipped (wrapping measures each row).
const ROW_HEIGHT: f32 = 20.;

pub struct ChangesView {
    focus: FocusHandle,
    pub(super) dir: PathBuf,
    /// `None` diffs against `HEAD`.
    pub(super) base: Option<String>,
    pub(super) title: SharedString,
    pub(super) changes: Option<Changes>,
    pub(super) error: Option<SharedString>,
    /// The diff's rows (unified) or `split` (side by side).
    pub(super) list: ListState,
    /// The file tree's visible rows, rebuilt when the diff loads or a folder folds.
    pub(super) tree: Vec<TreeRow>,
    /// Folded folders, by repo-relative path; kept across reloads.
    collapsed: HashSet<PathBuf>,
    /// The rows side by side, when `prefs.split`.
    pub(super) split: Vec<SplitRow>,
    pub(super) prefs: skyelab_core::DiffSettings,
    pub(super) find: super::thread_find::Find,
    /// The thread whose account commits, pushes and opens PRs here.
    pub(super) thread: Option<gpui::WeakEntity<ThreadView>>,
    /// A subject, then a blank line and a body when there is one.
    pub(super) commit_message: Entity<TextInput>,
    pub(super) pr_title: Entity<TextInput>,
    pub(super) pr_body: Entity<TextInput>,
    /// Files ticked for the next commit, exactly what Commit takes (`picked_paths`).
    pub(super) selected: HashSet<PathBuf>,
    /// The ticks follow the thread's files until the user changes one (`changes_ticks`).
    pub(super) auto_ticks: bool,
    /// The other threads' ticks and `auto_ticks` while this tab follows another thread in the folder.
    pub(super) other_ticks: std::collections::HashMap<gpui::EntityId, (HashSet<PathBuf>, bool)>,
    /// The file last jumped to (sidebar click or a terminal link), highlighted in the sidebar.
    pub(super) active_file: Option<PathBuf>,
    /// A file to scroll to once the diff loads (a timeline path opened this tab).
    pub(super) reveal_after_load: Option<PathBuf>,
    pub(super) publish_error: Option<SharedString>,
    pub(super) publish_note: Option<SharedString>,
    /// The folder's account, when it has no GitHub login (`changes_signin`).
    pub(super) gh_out: Option<String>,
    pub(super) _gh_check: Option<Task<()>>,
    /// The PR title and body show only once asked for (T3 keeps git actions out of the diff's way).
    pub(super) pr_form: bool,
    /// A commit, push or PR is running; another click is ignored.
    pub(super) busy: bool,
    pub(super) _publish: Option<Task<()>>,
    /// A commit message or PR being generated (Changes → sparkle).
    pub(super) generating: Option<super::changes_generate::Gen>,
    pub(super) _generate: Option<Task<()>>,
    /// Working tree, the whole thread, or one turn.
    pub(super) scope: Scope,
    /// A rewind shown for confirming.
    pub(super) rewind: Option<super::changes_turns::PendingRewind>,
    /// A rewind asked for while a turn runs, asked again once the turn ends.
    pub(super) rewind_wait: Option<super::changes_turns::RewindWait>,
    pub(super) drag: Option<comments::Drag>,
    /// The comment being written (`changes_comments.rs`).
    pub(super) draft: Option<comments::Draft>,
    /// Comments or a draft show, so rows are measured.
    pub(super) annotated: bool,
    /// Set when this tab shows a pull request's diff (`changes_pr.rs`) instead of the folder's.
    pub(super) pr: Option<pr::PrSource>,
    _load: Option<Task<()>>,
    /// Reloads when the folder changes on disk (`folder_watch`).
    _watch: Option<Task<()>>,
}

impl ChangesView {
    pub fn new(
        dir: PathBuf,
        base: Option<String>,
        title: SharedString,
        thread: Option<&Entity<ThreadView>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::blank(dir, base, title, thread, window, cx);
        this._watch = super::folder_watch::watch(&this.dir, cx, Self::reload_if_changed);
        this.refresh(cx);
        this
    }

    /// The tab before anything is read.
    fn blank(
        dir: PathBuf,
        base: Option<String>,
        title: SharedString,
        thread: Option<&Entity<ThreadView>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let commit_message = cx.new(|cx| {
            TextInput::new(window, cx)
                .auto_grow(1, 6)
                .placeholder("Commit message")
        });
        let pr_title = cx.new(|cx| TextInput::new(window, cx).placeholder("Pull request title"));
        let pr_body = cx.new(|cx| {
            TextInput::new(window, cx)
                .auto_grow(2, 6)
                .placeholder("Pull request description (optional)")
        });
        Self {
            focus: cx.focus_handle(),
            dir,
            base,
            title,
            changes: None,
            error: None,
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            tree: Vec::new(),
            collapsed: HashSet::new(),
            split: Vec::new(),
            prefs: super::thread_extras::prefs::get_diff(cx),
            find: Default::default(),
            thread: thread.map(|t| t.downgrade()),
            commit_message,
            pr_title,
            pr_body,
            selected: HashSet::new(),
            auto_ticks: true,
            other_ticks: Default::default(),
            active_file: None,
            reveal_after_load: None,
            gh_out: None,
            _gh_check: None,
            publish_error: None,
            publish_note: None,
            pr_form: false,
            busy: false,
            _publish: None,
            generating: None,
            _generate: None,
            scope: Scope::Working,
            rewind: None,
            rewind_wait: None,
            drag: None,
            draft: None,
            annotated: false,
            pr: None,
            _load: None,
            _watch: None,
        }
    }

    /// Re-reads status and diff off the UI thread. A newer refresh drops the older one.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.load(false, cx);
    }

    /// The folder changed on disk (a folder watch): like [`Self::refresh`], but a read that finds the diff shown
    /// changes nothing and draws nothing.
    pub(super) fn reload_if_changed(&mut self, cx: &mut Context<Self>) {
        self.load(true, cx);
    }

    fn load(&mut self, skip_same: bool, cx: &mut Context<Self>) {
        if self.pr.is_some() {
            return self.load_pr(cx);
        }
        self.check_github(cx);
        let (dir, base, scope) = (self.dir.clone(), self.base.clone(), self.scope);
        let (key, ws) = (self.checkpoint_key(cx), self.prefs.ignore_whitespace);
        let who = self.who(cx);
        let task = cx.background_spawn(async move {
            let who = who.as_ref();
            changes_model::load_scope(&dir, base.as_deref(), scope, key.as_deref(), ws, who)
        });
        self._load = Some(cx.spawn(async move |this, cx| {
            let loaded = task.await;
            let _ = this.update(cx, |this, cx| this.loaded(loaded, skip_same, cx));
        }));
    }

    /// Shows what a read found, or its error.
    pub(super) fn loaded(
        &mut self,
        loaded: anyhow::Result<Changes>,
        skip_same: bool,
        cx: &mut Context<Self>,
    ) {
        let this = self;
        match loaded {
            // A reload that found what is shown (an edit to an ignored file, a watch firing twice) draws nothing.
            Ok(c)
                if skip_same
                    && this.error.is_none()
                    && this.reveal_after_load.is_none()
                    && this.changes.as_ref() == Some(&c) =>
            {
                return;
            }
            Ok(c) => {
                this.retick(&c);
                this.reanchor_comments(&c, cx);
                this.set_loaded(c);
                if let Some(path) = this.reveal_after_load.take() {
                    this.reveal(&path, cx);
                }
            }
            Err(e) => {
                this.reveal_after_load = None;
                this.error = Some(format!("{e:#}").into());
            }
        }
        cx.notify();
    }

    /// Scrolls the diff to `path` (absolute) when this tab lists it; `false` when it doesn't.
    pub(super) fn reveal(&mut self, path: &std::path::Path, cx: &mut Context<Self>) -> bool {
        // The listed paths are relative to the repo root, which can be above the project folder.
        let Some(root) = self.dir.ancestors().find(|a| a.join(".git").exists()) else {
            return false;
        };
        let Ok(rel) = path.strip_prefix(root) else {
            return false;
        };
        let Some(f) = self
            .changes
            .as_ref()
            .and_then(|c| c.files.iter().find(|f| f.path == rel))
        else {
            return false;
        };
        let (row, path) = (f.first_row, f.path.clone());
        self.scroll_to_row(row);
        self.active_file = Some(path);
        cx.notify();
        true
    }

    /// Shows a freshly loaded diff: rebuilds the tree and the layout, and counts an open find again.
    pub(super) fn set_loaded(&mut self, changes: Changes) {
        // A reload (a turn ended, a commit) keeps the reader's place.
        let top = self.top_row();
        (self.changes, self.error) = (Some(changes), None);
        self.rebuild_tree();
        if self.find.input.is_some() {
            self.recount(self.find.query.clone());
        }
        self.relayout();
        let rows = self.changes.as_ref().map_or(0, |c| c.rows.len());
        if top > 0 && top < rows {
            self.scroll_to_row(top);
        }
    }

    /// The unified row at the top of the diff now, in either layout.
    pub(super) fn top_row(&self) -> usize {
        let ix = self.list.logical_scroll_top().item_ix;
        match self.split.get(ix) {
            Some(SplitRow::Full(r)) if self.prefs.split => *r,
            Some(SplitRow::Pair(l, r)) if self.prefs.split => l.or(*r).unwrap_or(0),
            _ if self.prefs.split => 0,
            _ => ix,
        }
    }

    fn rebuild_tree(&mut self) {
        let files = self.changes.as_ref().map_or(&[][..], |c| &c.files[..]);
        self.tree = changes_tree::tree_rows(files, &self.collapsed);
    }

    /// Recomputes the split rows and resets the list for the current layout (clipped rows share one height;
    /// wrapped or commented ones are measured).
    pub(super) fn relayout(&mut self) {
        let rows = self.changes.as_ref().map_or(&[][..], |c| &c.rows[..]);
        self.split = if self.prefs.split {
            changes_tree::split_rows(rows)
        } else {
            Vec::new()
        };
        let n = if self.prefs.split {
            self.split.len()
        } else {
            rows.len()
        };
        if self.prefs.wrap || self.annotated {
            self.list.reset(n);
        } else {
            self.list.reset_with_uniform_height(n, px(ROW_HEIGHT));
        }
    }

    /// Scrolls the diff so row `row` (of the unified rows) is at the top, in either layout.
    pub(super) fn scroll_to_row(&mut self, row: usize) {
        let item_ix = if self.prefs.split {
            self.split.iter().position(|s| s.shows(row)).unwrap_or(0)
        } else {
            row
        };
        self.list.scroll_to(ListOffset {
            item_ix,
            offset_in_item: px(0.),
        });
    }

    fn toggle_folder(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        if !self.collapsed.remove(path) {
            self.collapsed.insert(path.to_path_buf());
        }
        self.rebuild_tree();
        cx.notify();
    }

    fn on_refresh(&mut self, _: &RefreshChanges, _: &mut Window, cx: &mut Context<Self>) {
        self.refresh(cx);
    }
}

impl Focusable for ChangesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ChangesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("ChangesView");
        let files = self.files_column(cx);
        let (toggles, find_bar) = (self.render_toggles(cx), self.render_find(cx));
        let theme = cx.theme();
        let empty = self.changes.as_ref().is_some_and(|c| c.files.is_empty());
        let header = ui::header(theme)
            .h(px(40.))
            .px_4()
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    // The folder path gives way first (#83).
                    .child(
                        crate::workspace::shown_text::label("changes-title", self.title())
                            .min_w_0()
                            .text_ellipsis()
                            .text_size(ui::BODY)
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_shrink(100.)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis_start()
                            .text_size(ui::META)
                            .text_color(theme.muted_foreground)
                            // A PR's title already names its repo.
                            .when(self.pr.is_none(), |d| {
                                d.child(ui::short_path(&self.dir, dirs::home_dir().as_deref()))
                            }),
                    ),
            )
            .child(div().flex_none().child(toggles))
            .child(
                Button::new("refresh-changes")
                    .ghost()
                    .xsmall()
                    .icon(SkyeIcon::RefreshCw)
                    // Named by what it reloads: the sidebar has a Refresh too (#157's rule).
                    .accessibility_label("Refresh changes")
                    .tooltip("Refresh changes")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.on_refresh(&RefreshChanges, window, cx)
                    })),
            );
        let body = if let Some(e) = &self.error {
            div()
                .p_4()
                .text_size(ui::BODY)
                .text_color(crate::ui::ink(theme, theme.danger))
                .child(e.clone())
                .into_any_element()
        } else if self.changes.is_none() {
            // Not read yet: never an empty list that reads as "no changes".
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .debug_selector(|| "changes-loading".into())
                .text_size(ui::BODY)
                .text_color(theme.muted_foreground)
                .child("Loading changes…")
                .into_any_element()
        } else if empty {
            div()
                .debug_selector(|| "changes-empty".into())
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    ui::EmptyState::new("Nothing to review")
                        .hint(match self.scope {
                            _ if self.pr.is_some() => "This pull request changes no files.",
                            Scope::Turn(_) => "This turn changed no files.",
                            Scope::SinceStart => "No changes since the thread started.",
                            Scope::Working if self.base.is_some() => {
                                "No changes since this worktree was created."
                            }
                            Scope::Working => "No changes against HEAD.",
                        })
                        .page(),
                )
                .into_any_element()
        } else {
            h_flex()
                .flex_1()
                .min_h_0()
                .items_start()
                .child(files)
                .child(
                    v_flex()
                        .relative()
                        .flex_1()
                        .h_full()
                        .min_w_0()
                        // A click in the diff focuses the tab, so mod+F finds in it.
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| this.focus.focus(window, cx)),
                        )
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| this.finish_drag(window, cx)),
                        )
                        .children(find_bar)
                        .child(
                            list(self.list.clone(), cx.processor(Self::render_item))
                                .w_full()
                                .flex_1()
                                .min_h_0(),
                        ),
                )
                .into_any_element()
        };
        v_flex()
            .id("changes")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_refresh))
            .on_action(cx.listener(Self::find_in_changes))
            .on_action(cx.listener(Self::find_next))
            .on_action(cx.listener(Self::find_previous))
            .on_action(cx.listener(Self::close_find))
            .size_full()
            .bg(theme.background)
            .child(header)
            .children(self.render_scopes(cx))
            .children(self.render_rewind_confirm(cx))
            .when(self.scope == Scope::Working && self.pr.is_none(), |v| {
                v.child(self.render_publish(cx))
            })
            .when(self.scope != Scope::Working || self.pr.is_some(), |v| {
                v.children(self.publish_error.clone().map(|e| {
                    div()
                        .px_4()
                        .py_1()
                        .text_xs()
                        .text_color(crate::ui::ink(cx.theme(), cx.theme().danger))
                        .child(e)
                }))
                .children(self.publish_note.clone().map(|n| {
                    div()
                        .px_4()
                        .py_1()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(n)
                }))
            })
            .children(self.render_comments_bar(cx))
            .child(body)
    }
}
