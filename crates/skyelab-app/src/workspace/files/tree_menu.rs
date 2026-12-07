//! A Files row's right-click menu (also Shift+F10 on the selected row), and a row dragged into the composer. The menu
//! is the tree's own `PopupMenu`, drawn by the tree: one inside a list row paints nothing (docs/gpui/overlays.md).

use super::super::tree_model::RowKind;
use super::{FileTreePanel, OpenRowMenu, ROW};
use crate::ui::{self, ActiveTheme as _, PopupMenu, PopupMenuItem};
use gpui::{
    AppContext as _, ClipboardItem, Context, DismissEvent, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Point, Render, Styled as _, Window, div, px,
};
use std::path::{Path, PathBuf};

/// Add to prompt: mention `path` (relative to the tree's folder) in the shown thread's composer.
pub(in crate::workspace) struct MentionFile {
    pub root: PathBuf,
    pub path: String,
}

/// A Files row being dragged: the composer takes it as a mention.
#[derive(Clone)]
pub(in crate::workspace) struct DraggedFile {
    pub root: PathBuf,
    pub path: String,
}

/// What follows the pointer while a row is dragged: its name.
pub(in crate::workspace) struct DragChip(pub(in crate::workspace) String);

impl Render for DragChip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px_2()
            .py_0p5()
            .rounded(ui::RADIUS_MD)
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .text_size(ui::META)
            .child(self.0.clone())
    }
}

const REVEAL: &str = if cfg!(target_os = "macos") {
    "Reveal in Finder"
} else if cfg!(windows) {
    "Reveal in File Explorer"
} else {
    "Reveal in file manager"
};

#[cfg(test)]
thread_local! {
    static REVEALED: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What Reveal asked the file manager to show since the last call (the test platform has no file manager: its
/// `reveal_path` panics). Taking them keeps a repeated test run (`ITERATIONS`) on this thread from seeing the last.
#[cfg(test)]
pub(in crate::workspace) fn revealed_in_file_manager() -> Vec<PathBuf> {
    REVEALED.with(|r| std::mem::take(&mut *r.borrow_mut()))
}

fn reveal_in_file_manager(path: &Path, _cx: &gpui::App) {
    #[cfg(test)]
    REVEALED.with(|r| r.borrow_mut().push(path.to_path_buf()));
    #[cfg(not(test))]
    _cx.reveal_path(path);
}

impl FileTreePanel {
    /// `rel` (`/`-separated) under the tree's folder, with the platform's separators.
    pub(super) fn full_path(&self, rel: &str) -> PathBuf {
        rel.split('/')
            .filter(|c| !c.is_empty())
            .fold(self.root.clone(), |at, c| at.join(c))
    }

    /// Opens row `path`'s menu at `at` (a window point).
    pub(super) fn open_row_menu(
        &mut self,
        path: &str,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.rows.iter().find(|r| r.path == path).cloned() else {
            return;
        };
        if matches!(row.kind, RowKind::More(_)) {
            return;
        }
        self.selected = Some(row.path.clone());
        let file = matches!(row.kind, RowKind::File | RowKind::Link);
        let (tree, rel, full) = (cx.entity().downgrade(), row.path, self.full_path(path));
        let (mention_ok, here) = (self.mention_ok, self.remote.is_none());
        let menu = PopupMenu::build(window, cx, move |mut menu, _, _| {
            if file {
                let (tree, rel) = (tree.clone(), rel.clone());
                menu = menu.item(PopupMenuItem::new("Open in preview").on_click(
                    move |_, _, cx| {
                        let _ = tree.update(cx, |t, cx| t.activate(&rel, cx));
                    },
                ));
            }
            let text = full.to_string_lossy().into_owned();
            let (rel2, full2) = (rel.clone(), full.clone());
            let (tree2, rel3) = (tree.clone(), rel.clone());
            menu.item(PopupMenuItem::new("Copy path").on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
            }))
            .item(
                PopupMenuItem::new("Copy relative path").on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(rel2.clone()))
                }),
            )
            .item(
                PopupMenuItem::new(REVEAL)
                    .disabled(!here)
                    .on_click(move |_, _, cx| reveal_in_file_manager(&full2, cx)),
            )
            .item(
                PopupMenuItem::new("Add to prompt")
                    .disabled(!mention_ok)
                    .on_click(move |_, _, cx| {
                        let _ = tree2.update(cx, |t, cx| {
                            cx.emit(MentionFile {
                                root: t.root.clone(),
                                path: rel3.clone(),
                            })
                        });
                    }),
            )
        });
        menu.focus_handle(cx).focus(window, cx);
        cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            this.menu = None;
            cx.notify();
        })
        .detach(); // lives as long as the menu, which the next open or a dismiss drops
        self.menu = Some((at, menu));
        cx.notify();
    }

    /// Shift+F10: the selected row's menu, under the row.
    pub(super) fn open_selected_menu(
        &mut self,
        _: &OpenRowMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.selected_ix() else { return };
        let path = self.rows[ix].path.clone();
        // Under the row: the list's top, its scroll and the row's place (rows are all ROW high, after 4 px padding).
        let list = self.scroll.0.borrow().base_handle.clone();
        let top = list.bounds().origin + gpui::point(px(24.), list.offset().y + px(4.));
        let at = top + gpui::point(px(0.), ROW * (ix + 1) as f32);
        self.open_row_menu(&path, at, window, cx);
    }

    /// The open menu, above everything at the point it opened.
    pub(super) fn render_menu(&self) -> Option<impl IntoElement + use<>> {
        let (at, menu) = self.menu.as_ref()?;
        Some(
            gpui::deferred(
                gpui::anchored()
                    .position(*at)
                    .snap_to_window_with_margin(px(8.))
                    .child(div().occlude().child(menu.clone())),
            )
            .with_priority(1),
        )
    }
}

/// The text a dropped or added file puts in a composer whose thread works in `cwd`: `@path ` relative to `cwd`, or
/// the absolute path when the file is outside it.
pub(in crate::workspace) fn mention_text(cwd: &Path, root: &Path, rel: &str) -> String {
    let full = rel
        .split('/')
        .filter(|c| !c.is_empty())
        .fold(root.to_path_buf(), |at, c| at.join(c));
    let shown = match full.strip_prefix(cwd) {
        Ok(inside) => inside
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/"),
        Err(_) => full.to_string_lossy().replace('\\', "/"),
    };
    format!("@{shown} ")
}

/// What follows the pointer while a row is dragged: the file's name.
pub(super) fn drag_chip(d: &DraggedFile, cx: &mut gpui::App) -> gpui::Entity<DragChip> {
    let name = d.path.rsplit('/').next().unwrap_or(&d.path).to_owned();
    cx.new(|_| DragChip(name))
}
