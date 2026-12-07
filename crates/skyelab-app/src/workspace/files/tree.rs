//! The Files tab (Open a surface → Files): the thread folder as a tree, folders read one at a time when opened
//! (`skyelab_core::files::list_dir`, which never lists `.git`, ignored entries or through a symlink), git marks from
//! `git status`, and a refresh on every change the folder watch sees. A file opens in a preview beside the tree, in
//! the same tab (T3's Files surface). The header filters by path, expands or collapses every folder, and refreshes.

use super::preview::PreviewPanel;
use super::tree_model::{self, Marks, Row, RowKind, Tree};
use crate::ui::dock::{BasePanel, Panel};
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyBinding, Pixels,
    Point, SharedString, Subscription, Task, UniformListScrollHandle, Window, actions, prelude::*,
    px,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// A folder lists at most this many entries; a note row says when there are more. The filter shows as many files.
pub(in crate::workspace) const MAX_ENTRIES: usize = 5_000;
/// Expand all opens at most this many folders.
const MAX_EXPAND: usize = 500;
const ROW: Pixels = px(24.);
const INDENT: f32 = 12.;
/// Letters typed closer together than this make one prefix for type-to-find.
const TYPE_PAUSE: Duration = Duration::from_secs(1);
const CONTEXT: &str = "FileTree";

actions!(
    file_tree,
    [
        SelectNext,
        SelectPrev,
        Expand,
        Collapse,
        Activate,
        OpenRowMenu
    ]
);

#[path = "tree_expand.rs"]
mod expand;
#[path = "tree_filter.rs"]
mod filter;
#[path = "tree_header.rs"]
mod header;
#[path = "tree_keys.rs"]
mod keys;
#[path = "tree_menu.rs"]
mod menu;
#[path = "tree_remote.rs"]
mod remote;
#[path = "tree_rows.rs"]
mod rows;
#[path = "tree_split.rs"]
mod split;

#[cfg(test)]
pub(in crate::workspace) use filter::filter_ran_on_main;
#[cfg(test)]
pub(in crate::workspace) use menu::revealed_in_file_manager;
pub(in crate::workspace) use menu::{DragChip, DraggedFile, MentionFile, mention_text};

pub(in crate::workspace) fn bind_keys(cx: &mut App) {
    let c = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("down", SelectNext, c),
        KeyBinding::new("up", SelectPrev, c),
        KeyBinding::new("right", Expand, c),
        KeyBinding::new("left", Collapse, c),
        KeyBinding::new("enter", Activate, c),
        KeyBinding::new("shift-f10", OpenRowMenu, c),
    ]);
}

/// A file or link row was opened (it shows beside the tree): the view tests' record of what opened.
#[cfg(test)]
pub(in crate::workspace) struct OpenFile {
    pub path: PathBuf,
}

/// A reveal's scroll, gliding from where the list was to the row (`from` is set on its first frame).
struct Glide {
    to: usize,
    from: Option<(f32, Instant)>,
}

pub(in crate::workspace) struct FileTreePanel {
    focus: FocusHandle,
    pub(in crate::workspace) root: PathBuf,
    /// The folder as listed; while a filter is set, the rows come from its own tree instead.
    pub(in crate::workspace) tree: Tree,
    pub(in crate::workspace) rows: Vec<Row>,
    pub(in crate::workspace) selected: Option<String>,
    pub(in crate::workspace) marks: Marks,
    pub(in crate::workspace) scroll: UniformListScrollHandle,
    /// Every folder read, in order: the tests' proof that nothing is walked up front.
    #[cfg(test)]
    pub(in crate::workspace) reads: Vec<String>,
    /// How many times the rows were rebuilt: the tests' proof that reads landing together rebuild once.
    #[cfg(test)]
    pub(in crate::workspace) rebuilds: usize,
    /// Folders being read now.
    reading: HashSet<String>,
    /// Folders that changed while being read: read once more when that read lands.
    again: HashSet<String>,
    /// Bumped when the root changes: a read of the old folder lands nowhere.
    generation: u64,
    error: Option<SharedString>,
    typed: String,
    typed_at: Option<Instant>,
    filter: filter::Filter,
    /// Expand all is opening folders as they are read.
    expanding: bool,
    /// Expand all ran (and nothing was collapsed since): the header offers Collapse all.
    expanded_all: bool,
    /// Folders Expand all found cut at the cap: it leaves them closed.
    skip: HashSet<String>,
    flush_queued: bool,
    /// A file to reveal once the folders on its way are listed.
    pending_reveal: Option<String>,
    glide: Option<Glide>,
    /// When each folder's rows appeared, for their fade.
    appeared: HashMap<String, Instant>,
    /// The window shows a thread, so Add to prompt has a composer to go to.
    mention_ok: bool,
    menu: Option<(Point<Pixels>, Entity<crate::ui::PopupMenu>)>,
    /// A file opened from the tree, shown beside it on the next draw (making the preview needs the window).
    pending_open: Option<PathBuf>,
    /// The file opened from the tree, shown beside it.
    pub(in crate::workspace) preview: Option<Entity<PreviewPanel>>,
    /// The tree column's width while a file is shown beside it.
    pub(in crate::workspace) explorer_w: Pixels,
    /// The user's Show/Hide file tree beside an open file; `None`: shown only when the panel has room (#122).
    pub(in crate::workspace) tree_shown: Option<bool>,
    /// The tab's width as last drawn, which decides that.
    panel_w: std::rc::Rc<std::cell::Cell<Pixels>>,
    divider_focus: FocusHandle,
    _preview: Vec<Subscription>,
    /// Another machine's thread or project (1.12): its folders are listed there (`tree_remote.rs`).
    pub(in crate::workspace) remote: Option<(
        Entity<crate::environment::RemoteEnv>,
        skyelab_protocol::GitAt,
    )>,
    _watch: Option<Task<()>>,
    _status: Option<Task<()>>,
}

impl FileTreePanel {
    pub fn new(root: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            focus: cx.focus_handle(),
            root: PathBuf::new(),
            tree: Tree::default(),
            rows: Vec::new(),
            selected: None,
            marks: Marks::default(),
            scroll: UniformListScrollHandle::new(),
            #[cfg(test)]
            reads: Vec::new(),
            #[cfg(test)]
            rebuilds: 0,
            reading: HashSet::new(),
            again: HashSet::new(),
            generation: 0,
            error: None,
            typed: String::new(),
            typed_at: None,
            filter: filter::Filter::new(window, cx),
            expanding: false,
            expanded_all: false,
            skip: HashSet::new(),
            flush_queued: false,
            pending_reveal: None,
            glide: None,
            appeared: HashMap::new(),
            mention_ok: false,
            menu: None,
            pending_open: None,
            remote: None,
            preview: None,
            explorer_w: split::DEFAULT_W,
            tree_shown: None,
            panel_w: Default::default(),
            divider_focus: cx.focus_handle(),
            _preview: Vec::new(),
            _watch: None,
            _status: None,
        };
        // An empty root: another machine's tree, which `set_remote` fills; nothing of this disk is read for it.
        if !root.as_os_str().is_empty() {
            this.set_root(root, cx);
        }
        this
    }

    /// Shows another folder: everything starts closed there. A preview beside the tree closes, unless it holds
    /// unsaved edits: then it stays on its own file until the user closes it.
    pub fn set_root(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if root == self.root && self.generation > 0 {
            return;
        }
        self.generation += 1;
        (self.root, self.remote) = (root, None);
        self.clear(cx);
        self._watch = crate::workspace::folder_watch::watch(&self.root, cx, Self::refresh);
        self.read_shown(cx);
        self.read_status(cx);
        cx.notify();
    }

    /// The window shows another machine: none of this folder's files are shown (they aren't that machine's).
    pub fn unavailable(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        (self.root, self.remote) = (PathBuf::new(), None);
        self.clear(cx);
        (self._watch, self._status) = (None, None);
        self.error = Some("Files aren't available for another machine.".into());
        cx.notify();
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        (self.tree, self.marks) = (Tree::default(), Marks::default());
        self.rows.clear();
        self.selected = None;
        self.reading.clear();
        self.again.clear();
        self.error = None;
        self.filter.reset();
        (self.expanding, self.expanded_all) = (false, false);
        self.skip.clear();
        (self.pending_reveal, self.glide) = (None, None);
        self.appeared.clear();
        if self.preview.as_ref().is_some_and(|p| !p.read(cx).unsaved()) {
            self.preview = None;
            self._preview.clear();
        }
    }

    /// The tree the rows come from: the filter's while one is set.
    fn active(&self) -> &Tree {
        self.filter.tree.as_ref().unwrap_or(&self.tree)
    }

    fn active_mut(&mut self) -> &mut Tree {
        self.filter.tree.as_mut().unwrap_or(&mut self.tree)
    }

    fn rebuild(&mut self) {
        self.rows = self.active().rows();
        #[cfg(test)]
        {
            self.rebuilds += 1;
        }
    }

    /// The folder changed on disk: every shown folder and the marks are read again; what is open, selected and
    /// scrolled stays. Folders not shown are forgotten, to be read when opened. A filter matches again against a
    /// fresh file list.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let shown = self.tree.shown_dirs();
        self.tree.loaded.retain(|dir, _| shown.contains(dir));
        for dir in shown {
            self.read(dir, cx);
        }
        self.read_status(cx);
        self.refilter(cx);
    }

    /// The header's Refresh: what a change on disk does.
    pub fn refresh_now(&mut self, cx: &mut Context<Self>) {
        self.refresh(cx);
    }

    /// Reads the shown folders not listed yet (and not being read).
    pub(super) fn read_shown(&mut self, cx: &mut Context<Self>) {
        let mut todo = self.active().to_read();
        todo.retain(|d| !self.reading.contains(d));
        for dir in todo {
            self.read(dir, cx);
        }
    }

    /// The one place a folder is read.
    fn read(&mut self, dir: String, cx: &mut Context<Self>) {
        if !self.reading.insert(dir.clone()) {
            self.again.insert(dir);
            return;
        }
        #[cfg(test)]
        self.reads.push(dir.clone());
        let (root, generation) = (self.root.clone(), self.generation);
        let read = match self.list_remote(&dir, cx) {
            Some(read) => read,
            None => cx.background_spawn({
                let dir = dir.clone();
                async move { skyelab_core::files::list_dir(&root, &dir, MAX_ENTRIES) }
            }),
        };
        cx.spawn(async move |this, cx| {
            let listing = read.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.landed(dir, listing, cx);
                }
            });
        })
        .detach();
    }

    fn landed(
        &mut self,
        dir: String,
        listing: anyhow::Result<skyelab_core::files::Listing>,
        cx: &mut Context<Self>,
    ) {
        self.reading.remove(&dir);
        match listing {
            Ok(listing) => {
                // A folder the user opened under the filter shows what is in it (#127).
                // Only one it hasn't listed: the filter's own folders hold just their hits.
                let filled = match self.filter.tree.as_mut() {
                    Some(f) if f.open.contains(&dir) && !f.loaded.contains_key(&dir) => {
                        f.loaded.insert(dir.clone(), listing.clone());
                        true
                    }
                    _ => false,
                };
                let first = !self.tree.loaded.contains_key(&dir);
                // A root that failed before shows again even when it lists the same (empty) folder.
                let cleared = dir.is_empty() && self.error.is_some();
                let same = self.tree.loaded.get(&dir) == Some(&listing);
                // Expand all leaves a folder cut at the cap closed: its listing is only the first part.
                if self.expanding && listing.truncated && !dir.is_empty() {
                    self.tree.open.remove(&dir);
                    self.skip.insert(dir.clone());
                }
                self.tree.loaded.insert(dir.clone(), listing);
                if dir.is_empty() {
                    self.error = None;
                } else if first {
                    self.appeared
                        .insert(dir.clone(), cx.background_executor().now());
                }
                // Nothing changed here (a refresh of an untouched folder): no rebuild, no redraw.
                if same && !filled && !self.again.contains(&dir) && !cleared {
                    return;
                }
            }
            // Gone (or no longer a real folder): it closes; the root says why.
            Err(e) => {
                self.tree.loaded.remove(&dir);
                let inner = format!("{dir}/");
                self.tree
                    .open
                    .retain(|o| o != &dir && !o.starts_with(&inner));
                // The filter's copy too, or it asks for the folder again on every flush.
                if let Some(f) = self.filter.tree.as_mut() {
                    f.open.retain(|o| o != &dir && !o.starts_with(&inner));
                }
                if dir.is_empty() {
                    self.error = Some(format!("{e:#}").into());
                    // Listed as empty until Refresh, or every flush would read it again at once.
                    self.tree.loaded.insert(dir.clone(), Default::default());
                }
            }
        }
        if self.again.remove(&dir) {
            self.read(dir, cx);
        }
        self.queue_flush(cx);
    }

    /// Reads that land together rebuild the rows once: a spawned task runs after the landings already queued.
    fn queue_flush(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.flush_queued, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let _ = this.update(cx, |this, cx| this.flush(cx));
        })
        .detach();
    }

    fn flush(&mut self, cx: &mut Context<Self>) {
        self.flush_queued = false;
        // Folders listed before (Expand all again after Collapse all) open level after level here, with no read.
        while self.expanding && self.open_more(cx) {}
        self.rebuild();
        self.read_shown(cx);
        if self.reading.is_empty() {
            self.expanding = false;
        }
        self.try_reveal(cx);
        cx.notify();
    }

    fn read_status(&mut self, cx: &mut Context<Self>) {
        // Another machine's files: marked from its `status` (1.14), never this disk's.
        if self.remote.is_some() {
            return self.read_remote_status(cx);
        }
        let (root, generation) = (self.root.clone(), self.generation);
        let read = cx.background_spawn(async move {
            let folder = root.canonicalize().ok()?;
            let repo = skyelab_git::repo_root(&folder).ok()?.canonicalize().ok()?;
            let status = skyelab_git::status(&folder).ok()?;
            Some(Marks::from_status(&status, &repo, &folder))
        });
        // A newer read replaces this one.
        self._status = Some(cx.spawn(async move |this, cx| {
            let marks = read.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                if this.generation == generation && this.marks != marks {
                    this.marks = marks;
                    cx.notify();
                }
            });
        }));
    }

    /// Opens or closes folder `path`.
    pub fn toggle(&mut self, path: &str, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        if self.active_mut().open.remove(path) {
            self.expanded_all = false;
        } else {
            self.active_mut().open.insert(path.to_owned());
            self.appeared.insert(path.to_owned(), now);
        }
        self.rebuild();
        self.read_shown(cx);
        cx.notify();
    }

    /// The filter's query.
    #[cfg(all(test, unix))] // read only by tree_reveal_test, which runs the fake agent
    pub fn filter_query(&self) -> &str {
        &self.filter.query
    }

    /// Whether Add to prompt has a composer to go to.
    pub fn set_mention_ok(&mut self, ok: bool, cx: &mut Context<Self>) {
        if self.mention_ok != ok {
            self.mention_ok = ok;
            cx.notify();
        }
    }

    /// What a click (or Enter) on row `path` does: a folder toggles, a file or link opens beside the tree.
    pub fn activate(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(row) = self.rows.iter().find(|r| r.path == path).cloned() else {
            return;
        };
        self.selected = Some(row.path.clone());
        match row.kind {
            RowKind::Dir { .. } => self.toggle(&row.path, cx),
            RowKind::File | RowKind::Link => {
                #[cfg(test)]
                cx.emit(OpenFile {
                    path: PathBuf::from(&row.path),
                });
                self.pending_open = Some(PathBuf::from(&row.path));
                cx.notify();
            }
            RowKind::More(_) => {}
        }
    }
}

#[cfg(test)]
impl EventEmitter<OpenFile> for FileTreePanel {}
impl EventEmitter<MentionFile> for FileTreePanel {}
impl EventEmitter<super::preview::OpenInEditor> for FileTreePanel {}

impl BasePanel for FileTreePanel {
    fn panel_name(&self) -> &'static str {
        "FileTree"
    }
    fn zoomable(&self, _: &App) -> bool {
        false
    }
    /// Not while the preview beside the tree holds unsaved edits: the tab's Close asks first.
    fn closable(&self, cx: &App) -> bool {
        !self.preview.as_ref().is_some_and(|p| p.read(cx).unsaved())
    }
}

impl Panel for FileTreePanel {
    fn tab_name(&self, _: &App) -> Option<SharedString> {
        Some("Files".into())
    }
    fn title(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::workspace::tab_context_menu::tab_title(cx.entity_id().into(), "Files")
    }
    fn zoom_control(&self, _: &App) -> Option<crate::ui::dock::PanelControl> {
        None
    }
}

impl Focusable for FileTreePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
