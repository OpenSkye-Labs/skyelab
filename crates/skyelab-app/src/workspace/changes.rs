//! The Changes tab: a folder's changed files (as a folder tree) and their diff against `HEAD`, or against the
//! commit a worktree thread started from; unified or split, clipped or wrapped, with find (T3's DiffPanel).

#[cfg(test)]
#[path = "diff_comment_view_test.rs"]
mod comment_view_test;
#[path = "changes_comments.rs"]
mod comments;
#[path = "changes_find.rs"]
mod find;
#[path = "changes_fit.rs"]
pub(super) mod fit;
#[path = "changes_keys.rs"]
mod keys;
#[path = "changes_pr.rs"]
pub(super) mod pr;
#[path = "changes_remote.rs"]
pub(super) mod remote;
#[path = "changes_rows.rs"]
mod rows;
#[cfg(test)]
#[path = "diff_comment_split_click_test.rs"]
mod split_click_test;

use super::changes_model::{self, Changes, Scope};
use super::changes_tree::{self, SplitRow, TreeRow};
use super::thread::ThreadView;
use crate::ui::TestSupportExt as _;
use crate::ui::{self, ActiveTheme as _, Button, SkyeIcon, TextInput, h_flex, v_flex};
use gpui::{
    App, Context, Entity, FocusHandle, Focusable, FontWeight, ListAlignment, ListState,
    SharedString, Task, Window, actions, div, prelude::*, px,
};
use std::collections::HashSet;
use std::path::PathBuf;

pub(super) fn bind_keys(cx: &mut App) {
    find::bind_keys(cx);
    keys::bind_keys(cx);
}
#[cfg(test)]
pub(super) use rows::file_rows_built;

actions!(skyelab, [RefreshChanges]);

const CONTEXT: &str = "Changes";
/// A diff row's height while lines are clipped (wrapping measures each row).
const ROW_HEIGHT: f32 = 20.;

pub struct ChangesView {
    focus: FocusHandle,
    keys: keys::RowKeys,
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
    /// Commit drawn off, empty (`message_field`).
    pub(super) drawn_empty: std::cell::Cell<bool>,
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
    fit: fit::Fit,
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
    /// The branch PR's title the header last drew: a PR read redraws the tab only when it changes it.
    pr_heading: Option<SharedString>,
    /// Another machine's thread: its diff and git actions run there (`changes_remote.rs`).
    pub(super) remote: Option<remote::RemoteSource>,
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
        let commit_message = super::changes_publish::message_field(window, cx);
        let pr_title = cx.new(|cx| TextInput::new(window, cx).placeholder("Pull request title"));
        let pr_body = cx.new(|cx| {
            TextInput::new(window, cx)
                .auto_grow(2, 6)
                .placeholder("Pull request description (optional)")
        });
        // The branch's PR title in the header comes from the workspace's PR reads; a batch that leaves it alone (every
        // PR read lands as one) doesn't redraw the diff.
        cx.observe_global::<super::pr_watch::PrStatuses>(|this, cx| {
            if this.pr.is_none() && this.branch_pr_title(cx) != this.pr_heading {
                cx.notify();
            }
        })
        .detach();
        Self {
            focus: cx.focus_handle(),
            keys: keys::RowKeys::new(cx),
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
            drawn_empty: true.into(),
            pr_title,
            pr_body,
            selected: HashSet::new(),
            auto_ticks: true,
            other_ticks: Default::default(),
            active_file: None,
            fit: Default::default(),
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
            pr_heading: None,
            remote: None,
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
        if self.remote.is_some() {
            return self.load_remote(skip_same, cx);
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
        self.keep_file_in_view(&path);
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

    fn rebuild_tree(&mut self) {
        let files = self.changes.as_ref().map_or(&[][..], |c| &c.files[..]);
        self.tree = changes_tree::tree_rows(files, &self.collapsed);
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("ChangesView");
        self.keys.diff_cursor = self.diff_cursor_row();
        let (toggles, find_bar) = (self.render_toggles(cx), self.render_find(cx));
        let listed =
            self.error.is_none() && self.changes.as_ref().is_some_and(|c| !c.files.is_empty());
        let diffs = listed.then(|| self.render_body(find_bar, cx));
        let empty = self.changes.as_ref().is_some_and(|c| c.files.is_empty());
        let scopes = self.render_scopes(cx);
        let has_scopes = scopes.is_some();
        // A PR's tab names its PR; a thread's tab, the PR on its branch once one is read (#251).
        let heading = match self.pr {
            Some(_) => Some(self.title()),
            None => {
                self.pr_heading = self.branch_pr_title(cx);
                self.pr_heading.clone()
            }
        };
        let titled = heading.is_some();
        let theme = cx.theme();
        let header = ui::header(theme)
            .h(px(40.))
            .px_4()
            .child(
                h_flex()
                    .id("changes-heading")
                    .debug_selector(|| "changes-heading".into())
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    // The folder gives way first (#83). The tab already says "Changes": only a PR's title shows (#251).
                    // A PR title takes what the scope picker leaves: the picker stays whole (#251).
                    .children(heading.map(|title| {
                        rows::names::readable_or_gone(
                            crate::workspace::shown_text::label("changes-title", title)
                                .text_size(ui::BODY)
                                .font_weight(FontWeight::MEDIUM),
                        )
                    }))
                    // The scope picker in the folder's place: the tab follows the thread, so its folder is known.
                    .children(scopes.map(|s| div().flex_none().child(s)))
                    // A PR names its repo. The folder's whole path shows on hover, until the picker takes its place.
                    // A PR title takes the folder's place too: side by side they split the row and cut the title.
                    .when(self.pr.is_none() && !has_scopes && !titled, |d| {
                        let home = dirs::home_dir();
                        d.tooltip(ui::Tooltip::text(ui::short_path(
                            &self.dir,
                            home.as_deref(),
                        )))
                        .child(rows::names::heading_folder(
                            &self.dir,
                            theme.muted_foreground,
                        ))
                    }),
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
            diffs.unwrap_or_else(|| div().into_any_element())
        };
        let root = v_flex()
            .id("changes")
            .test_support()
            // F6's stop in the panel: a named group, never a bare handle (#231).
            .role(gpui::accesskit::Role::Group)
            .aria_label("Changes")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_refresh))
            .on_action(cx.listener(Self::next_row))
            .on_action(cx.listener(Self::prev_row))
            .on_action(cx.listener(Self::open_row))
            .on_action(cx.listener(Self::fold_row))
            .on_action(cx.listener(Self::unfold_row))
            .on_action(cx.listener(Self::find_in_changes))
            .on_action(cx.listener(Self::find_next))
            .on_action(cx.listener(Self::find_previous))
            .on_action(cx.listener(Self::close_find))
            .size_full()
            .bg(theme.background)
            .child(header)
            .children(self.render_shared_note(cx))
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
            .child(body);
        ui::focus_scroll::track_focused(self.focus.is_focused(window), root)
    }
}
