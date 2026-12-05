//! The thread folder's files: the mod+P picker, the Search tab and the Preview tab, and file links in replies.
//! Everything reads only inside the folder (`skyelab_core::files`); a workspace showing another machine opens none.

mod file_icons;
#[cfg(test)]
mod file_icons_test;
mod links;
#[cfg(test)]
mod links_angle_test;
#[cfg(test)]
mod links_exist_test;
#[cfg(test)]
mod links_test;
mod picker;
#[cfg(test)]
mod picker_escape_test;
#[cfg(test)]
mod picker_look_test;
#[cfg(test)]
mod picker_test;
mod preview;
#[cfg(all(test, unix))] // uses tree_split_test's rig (the fake agent is a shell script)
mod preview_back_test;
mod remote;
#[cfg(test)]
mod remote_test;
mod search;
mod tree;
#[cfg(test)]
mod tree_a11y_test;
#[cfg(test)]
mod tree_drag_test;
#[cfg(test)]
mod tree_expand_again_test;
#[cfg(test)]
mod tree_expand_test;
#[cfg(all(test, unix))]
mod tree_filter_gone_test;
#[cfg(test)]
mod tree_filter_test;
#[cfg(test)]
mod tree_header_a11y_test;
#[cfg(all(test, unix))]
mod tree_hidden_focus_test;
#[cfg(test)]
mod tree_menu_place_test;
#[cfg(test)]
mod tree_menu_test;
mod tree_model;
#[cfg(test)]
mod tree_model_test;
#[cfg(test)]
mod tree_motion_test;
#[cfg(all(test, unix))]
mod tree_narrow_test;
#[cfg(all(test, unix))] // the workspace rig runs the fake agent, a shell script
mod tree_reveal_test;
#[cfg(all(test, unix))]
mod tree_split_quit_test;
#[cfg(all(test, unix))]
mod tree_split_test;
#[cfg(test)]
mod tree_view_test;
#[cfg(all(test, unix))] // the workspace rig runs the fake agent, a shell script
mod tree_ws_test;

pub(super) use links::{lexically_inside, link_line, linkify, plain_file};
pub(super) use tree::DraggedFile;
pub(super) use tree::mention_text;

pub(super) fn bind_keys(cx: &mut gpui::App) {
    picker::bind_keys(cx);
    tree::bind_keys(cx);
}
pub(super) use preview::PREVIEW_CONTEXT;

use super::Workspace;
use gpui::{AppContext as _, Context, Focusable as _, Subscription, WeakEntity, Window, actions};
use preview::OpenInEditor;
pub(super) use preview::PreviewPanel;
#[cfg(test)]
pub(super) use preview::image as preview_image;
use search::{PreviewAt, SearchPanel};
use std::path::PathBuf;
use std::rc::Rc;
use tree::{FileTreePanel, MentionFile};

actions!(skyelab, [OpenFilePicker, SearchFiles, OpenFileTree]);

/// The window's one Search tab, Files tab and Preview tab, while open.
#[derive(Default)]
pub(super) struct FileTabs {
    search: Option<WeakEntity<SearchPanel>>,
    pub(super) tree: Option<WeakEntity<FileTreePanel>>,
    _tree: Vec<Subscription>,
    pub(super) preview: Option<WeakEntity<PreviewPanel>>,
    _search: Option<Subscription>,
    _preview: Option<Subscription>,
}

impl Workspace {
    #[cfg(all(test, unix))] // only the side-chat tests that drive fake-claude.sh read it
    pub(super) fn preview_tab(&self) -> Option<gpui::Entity<PreviewPanel>> {
        self.files.preview.as_ref()?.upgrade()
    }

    /// Where files come from: the shown thread's folder (its worktree, if it has one), else the project's. `None`
    /// while the page shows another machine's thread: its files aren't here.
    pub(super) fn files_root(&self, cx: &gpui::App) -> Option<PathBuf> {
        if self.shows_remote_thread() {
            return None;
        }
        match self.current_thread() {
            Some(v) => Some(v.read(cx).cwd.clone()),
            None => self.project.as_ref().map(|p| p.path.clone()),
        }
    }

    fn open_file_picker(
        &mut self,
        _: &OpenFilePicker,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.files_root(cx) else {
            return;
        };
        let ws = cx.entity().downgrade();
        let at = root.clone();
        let on_pick: picker::OnPick = Rc::new(move |path, editor, window, cx| {
            let at = at.clone();
            let _ = ws.update(cx, |ws, cx| {
                if editor {
                    ws.open_file_in_editor(&at, &path, window, cx)
                } else {
                    ws.open_preview(at, path, None, window, cx)
                }
            });
        });
        let prev = window.focused(cx).unwrap_or(self.focus.clone());
        picker::open(root, prev, on_pick, window, cx);
    }

    fn search_files(&mut self, _: &SearchFiles, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.files_root(cx) else {
            return;
        };
        let tab = match self.files.search.as_ref().and_then(|t| t.upgrade()) {
            Some(tab) => {
                tab.update(cx, |t, cx| t.set_root(root, cx));
                self.show_right_panel(tab.entity_id().into(), window, cx);
                tab
            }
            None => {
                let tab = cx.new(|cx| SearchPanel::new(root, window, cx));
                let sub = cx.subscribe_in(&tab, window, |ws, _, e: &PreviewAt, window, cx| {
                    ws.open_preview(e.root.clone(), e.path.clone(), Some(e.line), window, cx)
                });
                self.files._search = Some(sub);
                self.add_right_panel(tab.clone(), window, cx);
                self.files.search = Some(tab.downgrade());
                tab
            }
        };
        tab.update(cx, |t, cx| t.focus_input(window, cx));
    }

    fn open_file_tree(&mut self, _: &OpenFileTree, window: &mut Window, cx: &mut Context<Self>) {
        // Another machine's thread: its files are listed there (`files_follow_thread`), none of this disk's.
        let remote = self
            .files_root(cx)
            .is_none()
            .then(|| self.remote_files(cx))
            .flatten();
        let Some(root) = self
            .files_root(cx)
            .or(remote.as_ref().map(|_| PathBuf::new()))
        else {
            return;
        };
        match self.files.tree.as_ref().and_then(|t| t.upgrade()) {
            Some(tab) => {
                if remote.is_none() {
                    tab.update(cx, |t, cx| t.set_root(root, cx));
                }
                self.show_right_panel(tab.entity_id().into(), window, cx);
                tab.update(cx, |t, cx| window.focus(&t.focus_handle(cx), cx));
            }
            None => {
                let tab = cx.new(|cx| FileTreePanel::new(root, window, cx));
                // A file opened from the tree shows beside it, in the same tab; Open in editor and Add to prompt
                // come up to the window.
                self.files._tree = vec![
                    cx.subscribe_in(&tab, window, |ws, _, e: &OpenInEditor, window, cx| {
                        ws.open_file_in_editor(&e.root, &e.path, window, cx)
                    }),
                    cx.subscribe_in(&tab, window, |ws, _, e: &MentionFile, window, cx| {
                        ws.mention_file(&e.root, &e.path, window, cx)
                    }),
                ];
                self.add_right_panel(tab.clone(), window, cx);
                self.files.tree = Some(tab.downgrade());
                tab.update(cx, |t, cx| window.focus(&t.focus_handle(cx), cx));
            }
        }
        self.files_follow_thread(cx);
        // The file the Preview tab shows is revealed in the tree, as one opened later is.
        let shown = self.files.preview.as_ref().and_then(|p| p.upgrade());
        if let Some(p) = shown {
            let (root, path) = p.read_with(cx, |p, _| (p.root.clone(), p.path.clone()));
            self.reveal_in_tree(&root, &path, cx);
        }
    }

    /// Selects and scrolls to `path` (of `root`, relative or absolute) in the open Files tab, when it is that tab's
    /// folder's.
    fn reveal_in_tree(
        &mut self,
        root: &std::path::Path,
        path: &std::path::Path,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.files.tree.as_ref().and_then(|t| t.upgrade()) else {
            return;
        };
        let full = root.join(path);
        let rel = tab.read_with(cx, |t, _| {
            let inside = full.strip_prefix(&t.root).ok()?;
            let parts: Vec<String> = inside
                .components()
                .map(|c| match c {
                    std::path::Component::Normal(n) => n.to_str().map(str::to_owned),
                    _ => None,
                })
                .collect::<Option<_>>()?;
            (!parts.is_empty()).then(|| parts.join("/"))
        });
        if let Some(rel) = rel {
            tab.update(cx, |t, cx| t.reveal(&rel, cx));
        }
    }

    /// Add to prompt: `@path ` at the caret of the shown thread's composer.
    fn mention_file(
        &mut self,
        root: &std::path::Path,
        rel: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(thread) = self.current_thread() else {
            return;
        };
        thread.update(cx, |t, cx| {
            let text = mention_text(&t.cwd, root, rel);
            t.insert_mention(&text, window, cx);
        });
    }

    /// The open Files tab follows the thread on screen (its folder, or its worktree).
    pub(super) fn files_follow_thread(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.files.tree.as_ref().and_then(|t| t.upgrade()) else {
            return;
        };
        let thread = self.current_thread().is_some();
        tab.update(cx, |t, cx| t.set_mention_ok(thread, cx));
        match (self.files_root(cx), self.remote_files(cx)) {
            (Some(root), _) => tab.update(cx, |t, cx| t.set_root(root, cx)),
            (None, Some((env, at))) => tab.update(cx, |t, cx| t.set_remote(env, at, cx)),
            (None, None) if self.shows_remote_thread() => tab.update(cx, |t, cx| t.unavailable(cx)),
            (None, None) => {}
        }
    }

    /// The window's previews: the Preview tab's and the one beside the Files tree (the quit guard asks about both).
    pub(super) fn previews(&self, cx: &gpui::App) -> Vec<gpui::Entity<PreviewPanel>> {
        let tab = self.files.preview.as_ref().and_then(|p| p.upgrade());
        let tree = self.files.tree.as_ref().and_then(|t| t.upgrade());
        tab.into_iter()
            .chain(tree.and_then(|t| t.read(cx).preview.clone()))
            .collect()
    }

    /// Shows `path` (relative to `root`, or absolute) in the Preview tab at `line`; the read refuses anything
    /// outside `root`.
    pub(super) fn open_preview(
        &mut self,
        root: PathBuf,
        path: PathBuf,
        line: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.show_preview_tab(window, cx);
        tab.update(cx, |t, cx| {
            t.show(root.clone(), path.clone(), line, window, cx)
        });
        self.reveal_in_tree(&root, &path, cx);
    }

    /// The Preview tab, shown: the open one, else a new one.
    fn show_preview_tab(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Entity<PreviewPanel> {
        match self.files.preview.as_ref().and_then(|t| t.upgrade()) {
            Some(tab) => {
                self.show_right_panel(tab.entity_id().into(), window, cx);
                tab
            }
            None => {
                let tab = cx.new(|cx| PreviewPanel::new(window, cx));
                let sub = cx.subscribe_in(&tab, window, |ws, _, e: &OpenInEditor, window, cx| {
                    ws.open_file_in_editor(&e.root, &e.path, window, cx)
                });
                self.files._preview = Some(sub);
                self.add_right_panel(tab.clone(), window, cx);
                self.files.preview = Some(tab.downgrade());
                tab
            }
        }
    }

    /// Opens a file of `root` in the user's editor, only when it resolves inside `root`.
    fn open_file_in_editor(
        &mut self,
        root: &std::path::Path,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(file) = skyelab_core::files::inside(root, path) {
            self.open_dir_in_editor(file, None, window, cx);
        }
    }

    pub(super) fn file_actions(
        &self,
        el: gpui::Stateful<gpui::Div>,
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        use gpui::InteractiveElement as _;
        el.on_action(cx.listener(Self::open_file_picker))
            .on_action(cx.listener(Self::search_files))
            .on_action(cx.listener(Self::open_file_tree))
    }
}
