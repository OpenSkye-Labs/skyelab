//! The Files tab (Open a surface → Files): the thread folder as a tree, folders read one at a time when opened
//! (`skyelab_core::files::list_dir`, which never lists `.git`, ignored entries or through a symlink), git marks from
//! `git status`, and a refresh on every change the folder watch sees. A file opens in the Preview tab.

use super::tree_model::{self, Marks, Row, RowKind, Tree};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::TestSupportExt as _;
use crate::ui::dock::{BasePanel, Panel};
use crate::ui::v_flex;
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, KeyBinding, KeyDownEvent,
    ScrollStrategy, SharedString, Task, UniformListScrollHandle, Window, actions, div, prelude::*,
    px, uniform_list,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// A folder lists at most this many entries; a note row says when there are more.
pub(in crate::workspace) const MAX_ENTRIES: usize = 5_000;
const ROW: gpui::Pixels = px(24.);
const INDENT: f32 = 12.;
/// Letters typed closer together than this make one prefix for type-to-find.
const TYPE_PAUSE: Duration = Duration::from_secs(1);
const CONTEXT: &str = "FileTree";

actions!(
    file_tree,
    [SelectNext, SelectPrev, Expand, Collapse, Activate]
);

#[path = "tree_rows.rs"]
mod rows;

pub(in crate::workspace) fn bind_keys(cx: &mut App) {
    let c = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("down", SelectNext, c),
        KeyBinding::new("up", SelectPrev, c),
        KeyBinding::new("right", Expand, c),
        KeyBinding::new("left", Collapse, c),
        KeyBinding::new("enter", Activate, c),
    ]);
}

/// A file or link row was opened: preview `path` (relative to `root`).
pub(in crate::workspace) struct OpenFile {
    pub root: PathBuf,
    pub path: PathBuf,
}

pub(in crate::workspace) struct FileTreePanel {
    focus: FocusHandle,
    pub(in crate::workspace) root: PathBuf,
    pub(in crate::workspace) tree: Tree,
    pub(in crate::workspace) rows: Vec<Row>,
    pub(in crate::workspace) selected: Option<String>,
    pub(in crate::workspace) marks: Marks,
    pub(in crate::workspace) scroll: UniformListScrollHandle,
    /// Every folder read, in order: the tests' proof that nothing is walked up front.
    #[cfg(test)]
    pub(in crate::workspace) reads: Vec<String>,
    /// Folders being read now.
    reading: HashSet<String>,
    /// Folders that changed while being read: read once more when that read lands.
    again: HashSet<String>,
    /// Bumped when the root changes: a read of the old folder lands nowhere.
    generation: u64,
    error: Option<SharedString>,
    typed: String,
    typed_at: Option<Instant>,
    _watch: Option<Task<()>>,
    _status: Option<Task<()>>,
}

impl FileTreePanel {
    pub fn new(root: PathBuf, _: &mut Window, cx: &mut Context<Self>) -> Self {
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
            reading: HashSet::new(),
            again: HashSet::new(),
            generation: 0,
            error: None,
            typed: String::new(),
            typed_at: None,
            _watch: None,
            _status: None,
        };
        this.set_root(root, cx);
        this
    }

    /// Shows another folder: everything starts closed there.
    pub fn set_root(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if root == self.root && self.generation > 0 {
            return;
        }
        self.generation += 1;
        self.root = root;
        self.tree = Tree::default();
        self.rows.clear();
        self.selected = None;
        self.marks = Marks::default();
        self.reading.clear();
        self.again.clear();
        self.error = None;
        self._watch = crate::workspace::folder_watch::watch(&self.root, cx, Self::refresh);
        self.read_shown(cx);
        self.read_status(cx);
        cx.notify();
    }

    /// The window shows another machine: none of this folder's files are shown (they aren't that machine's).
    pub fn unavailable(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.root = PathBuf::new();
        (self.tree, self.marks) = (Tree::default(), Marks::default());
        self.rows.clear();
        self.selected = None;
        self.reading.clear();
        self.again.clear();
        (self._watch, self._status) = (None, None);
        self.error = Some("Files aren't available for another machine.".into());
        cx.notify();
    }

    /// The folder changed on disk: every shown folder and the marks are read again; what is open, selected and
    /// scrolled stays. Folders not shown are forgotten, to be read when opened.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let shown = self.tree.shown_dirs();
        self.tree.loaded.retain(|dir, _| shown.contains(dir));
        for dir in shown {
            self.read(dir, cx);
        }
        self.read_status(cx);
    }

    /// Reads the shown folders not listed yet.
    fn read_shown(&mut self, cx: &mut Context<Self>) {
        for dir in self.tree.to_read() {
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
        let read = cx.background_spawn({
            let dir = dir.clone();
            async move { skyelab_core::files::list_dir(&root, &dir, MAX_ENTRIES) }
        });
        cx.spawn(async move |this, cx| {
            let listing = read.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.reading.remove(&dir);
                match listing {
                    Ok(listing) => {
                        let same = this.tree.loaded.get(&dir) == Some(&listing);
                        this.tree.loaded.insert(dir.clone(), listing);
                        if dir.is_empty() {
                            this.error = None;
                        }
                        // Nothing changed here (a refresh of an untouched folder): no rebuild, no redraw.
                        if same && !this.again.contains(&dir) {
                            return;
                        }
                    }
                    // Gone (or no longer a real folder): it closes; the root says why.
                    Err(e) => {
                        this.tree.loaded.remove(&dir);
                        let inner = format!("{dir}/");
                        this.tree
                            .open
                            .retain(|o| o != &dir && !o.starts_with(&inner));
                        if dir.is_empty() {
                            this.error = Some(format!("{e:#}").into());
                        }
                    }
                }
                this.rows = this.tree.rows();
                if this.again.remove(&dir) {
                    this.read(dir, cx);
                }
                this.read_shown(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn read_status(&mut self, cx: &mut Context<Self>) {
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
        if !self.tree.open.remove(path) {
            self.tree.open.insert(path.to_owned());
        }
        self.rows = self.tree.rows();
        self.read_shown(cx);
        cx.notify();
    }

    /// What a click (or Enter) on row `path` does: a folder toggles, a file or link opens in the preview.
    pub fn activate(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(row) = self.rows.iter().find(|r| r.path == path).cloned() else {
            return;
        };
        self.selected = Some(row.path.clone());
        match row.kind {
            RowKind::Dir { .. } => self.toggle(&row.path, cx),
            RowKind::File | RowKind::Link => {
                cx.emit(OpenFile {
                    root: self.root.clone(),
                    path: PathBuf::from(&row.path),
                });
                cx.notify();
            }
            RowKind::More(_) => {}
        }
    }

    fn selected_ix(&self) -> Option<usize> {
        let sel = self.selected.as_ref()?;
        self.rows.iter().position(|r| &r.path == sel)
    }

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get(ix) {
            self.selected = Some(row.path.clone());
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    /// Moves by `step` rows, skipping note rows; from no selection, to the first row.
    fn step(&mut self, step: isize, cx: &mut Context<Self>) {
        let mut ix = match self.selected_ix() {
            None => 0,
            Some(ix) => ix
                .saturating_add_signed(step)
                .min(self.rows.len().saturating_sub(1)),
        };
        while self
            .rows
            .get(ix)
            .is_some_and(|r| matches!(r.kind, RowKind::More(_)))
        {
            match ix.checked_add_signed(step) {
                Some(next) if next < self.rows.len() => ix = next,
                _ => return,
            }
        }
        self.select(ix, cx);
    }

    fn expand(&mut self, _: &Expand, _: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.selected_ix() else { return };
        match self.rows[ix].kind {
            RowKind::Dir { open: false } => {
                let path = self.rows[ix].path.clone();
                self.toggle(&path, cx);
            }
            RowKind::Dir { open: true } => {
                let depth = self.rows[ix].depth;
                if self
                    .rows
                    .get(ix + 1)
                    .is_some_and(|r| r.depth > depth && !matches!(r.kind, RowKind::More(_)))
                {
                    self.select(ix + 1, cx);
                }
            }
            _ => {}
        }
    }

    fn collapse(&mut self, _: &Collapse, _: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.selected_ix() else { return };
        let path = self.rows[ix].path.clone();
        if self.rows[ix].kind == (RowKind::Dir { open: true }) {
            self.toggle(&path, cx);
            return;
        }
        let parent = tree_model::parent(&path);
        if let Some(p) = self
            .rows
            .iter()
            .position(|r| r.path == parent && !matches!(r.kind, RowKind::More(_)))
        {
            self.select(p, cx);
        }
    }

    fn on_key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let m = k.modifiers;
        if m.control || m.alt || m.platform || m.function {
            return;
        }
        let Some(ch) = k.key_char.as_deref().filter(|c| {
            let mut cs = c.chars();
            cs.next()
                .is_some_and(|c| !c.is_whitespace() && !c.is_control())
                && cs.next().is_none()
        }) else {
            return;
        };
        let now = cx.background_executor().now();
        let fresh = self
            .typed_at
            .is_none_or(|at| now.saturating_duration_since(at) > TYPE_PAUSE);
        if fresh {
            self.typed.clear();
        }
        self.typed.push_str(ch);
        self.typed_at = Some(now);
        cx.stop_propagation();
        if self.rows.is_empty() {
            return;
        }
        // A longer prefix may still match the selected row; a new one looks past it.
        let start = match self.selected_ix() {
            Some(ix) if fresh => ix + 1,
            Some(ix) => ix,
            None => 0,
        };
        if let Some(ix) = tree_model::find(&self.rows, start % self.rows.len(), &self.typed) {
            self.select(ix, cx);
        }
    }
}

impl EventEmitter<OpenFile> for FileTreePanel {}

impl BasePanel for FileTreePanel {
    fn panel_name(&self) -> &'static str {
        "FileTree"
    }
    fn zoomable(&self, _: &App) -> bool {
        false
    }
}

impl Panel for FileTreePanel {
    fn tab_name(&self, _: &App) -> Option<SharedString> {
        Some("Files".into())
    }
    fn title(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::workspace::tab_context_menu::tab_title(
            cx.entity_id().into(),
            Some("Files".into()),
            "Files",
        )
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

impl Render for FileTreePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("FileTreePanel");
        let theme = cx.theme();
        let note = match (
            &self.error,
            self.rows.is_empty(),
            self.tree.loaded.is_empty(),
        ) {
            (Some(e), _, _) => Some(e.clone()),
            (None, true, true) => Some("Loading files…".into()),
            (None, true, false) => Some("This folder is empty.".into()),
            _ => None,
        };
        v_flex()
            .id("file-tree")
            .test_support()
            .role(gpui::accesskit::Role::List)
            .aria_label("Files")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrev, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(Self::expand))
            .on_action(cx.listener(Self::collapse))
            .on_action(cx.listener(|this, _: &Activate, _, cx| {
                if let Some(path) = this.selected.clone() {
                    this.activate(&path, cx);
                }
            }))
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .bg(theme.background)
            .map(|el| match note {
                Some(note) => el.child(
                    div()
                        .p_4()
                        .text_size(ui::META)
                        .text_color(if self.error.is_some() {
                            theme.danger
                        } else {
                            theme.muted_foreground
                        })
                        .child(note),
                ),
                None => el.child(
                    uniform_list(
                        "file-tree-rows",
                        self.rows.len(),
                        cx.processor(|this, range, _, cx| this.render_rows(range, cx)),
                    )
                    .track_scroll(&self.scroll)
                    .flex_1()
                    .min_h_0()
                    .px_1()
                    .py_1(),
                ),
            })
    }
}
