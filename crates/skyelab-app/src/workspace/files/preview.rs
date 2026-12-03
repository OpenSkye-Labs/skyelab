//! The Preview tab: one file of the thread's folder. Text shows in our code editor (`ui::CodeEditor`: line numbers,
//! syntax colors, folding) at the asked line, read-only until Edit is on (`preview_edit`); images draw as images;
//! binary and huge files get a note.
//! mod+F finds in the text with the thread's find bar; the editor's own matcher counts and highlights the matches.

use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::dock::{BasePanel, Panel};
use crate::ui::{h_flex, v_flex};
use crate::workspace::thread_find::{
    CloseFind, Find, FindInThread, FindNext, FindPrevious, find_bar, open_bar,
};
use anyhow::Context as _;
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, ObjectFit,
    SharedString, Task, Window, div, img, prelude::*,
};
use skyelab_core::files::Preview;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "preview_edit.rs"]
mod edit;
pub(in crate::workspace) use edit::{SAVE_KEY, SaveFile};

#[cfg(all(test, unix))] // the workspace fixture runs the fake agent, a shell script
#[path = "../preview_edit_test.rs"]
mod edit_test;
#[cfg(all(test, unix))] // the workspace fixture runs the fake agent, a shell script
#[path = "../preview_find_test.rs"]
mod find_test;
#[cfg(all(test, unix))] // the workspace fixture runs the fake agent, a shell script
#[path = "../preview_follow_test.rs"]
mod follow_test;
#[cfg(test)]
#[path = "../preview_image_cache_test.rs"]
mod image_cache_test;
#[cfg(test)]
#[path = "../preview_image_test.rs"]
mod image_test;
#[cfg(all(test, unix))] // the workspace fixture runs the fake agent, a shell script
#[path = "../preview_swap_test.rs"]
mod swap_test;
#[cfg(all(test, unix))]
#[path = "../preview_switch_race_test.rs"]
mod switch_race_test;

/// The key context of a focused preview: mod+F there opens its find bar.
pub(in crate::workspace) const PREVIEW_CONTEXT: &str = "FilePreview";

/// The preview's header asked to open its file in the user's editor.
pub(in crate::workspace) struct OpenInEditor {
    pub root: PathBuf,
    pub path: PathBuf,
}

/// A preview shown inside the Files tab was closed (its edits saved or dropped first).
pub(in crate::workspace) struct ClosePreview;

/// The Files tab preview's Show/Hide file tree (T3's "Hide file explorer", #122).
pub(in crate::workspace) struct ToggleFileTree;

enum Body {
    Loading,
    Text,
    /// Its bytes as read: GPUI keys an image by its content, so an edited file draws anew (a path is cached for good).
    Image(Arc<gpui::Image>),
    Note(SharedString),
}

pub(in crate::workspace) struct PreviewPanel {
    focus: FocusHandle,
    pub(in crate::workspace) root: PathBuf,
    /// As asked: relative to `root`, or absolute.
    pub(in crate::workspace) path: PathBuf,
    body: Body,
    pub(in crate::workspace) editor: Entity<ui::TextInput>,
    /// The find bar, while open. `matches` holds each match's byte offset; the editor keeps the current one.
    find: Find,
    edit: edit::Edit,
    /// The window it was last shown in: the folder watch, which has none, reloads the editor there.
    window: Option<gpui::AnyWindowHandle>,
    /// Shown inside the Files tab: its header gets a Close preview button, and a loaded file leaves the focus on the tree.
    pub(in crate::workspace) in_files_tab: bool,
    /// In the Files tab: whether the tree shows beside it (its toggle's state).
    pub(in crate::workspace) tree_shown: bool,
    _load: Option<Task<()>>,
}

impl PreviewPanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // It has no search panel of its own: mod+F goes on to the thread's find bar.
        let editor = cx.new(|cx| ui::TextInput::new(window, cx).code_editor());
        let mut edit = edit::Edit::default();
        edit.sub = Some(cx.subscribe(&editor, |this, _, e, cx| this.editor_event(e, cx)));
        Self {
            focus: cx.focus_handle(),
            root: PathBuf::new(),
            path: PathBuf::new(),
            body: Body::Loading,
            editor,
            find: Find::default(),
            edit,
            window: None,
            in_files_tab: false,
            tree_shown: true,
            _load: None,
        }
    }

    /// Shows `path` of `root`, scrolled to `line` (1-based) when it is text. A newer call drops the older read.
    /// Unsaved edits of the file shown are asked about first (Save / Discard / Cancel).
    pub fn show(
        &mut self,
        root: PathBuf,
        path: PathBuf,
        line: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.edit.dirty {
            return self.leave(
                Box::new(move |this, window, cx| this.show(root, path, line, window, cx)),
                window,
                cx,
            );
        }
        // GPUI keeps every decoded image until told: the one this replaces goes.
        if let Body::Image(old) = std::mem::replace(&mut self.body, Body::Loading) {
            old.remove_asset(cx);
        }
        if self.root != root || self.edit.watch.is_none() {
            self.edit.watch = super::super::folder_watch::watch(&root, cx, Self::disk_changed);
        }
        if self.path != path {
            self.edit.on = false; // another file opens read-only
        }
        // A disk check of the file shown before must not land in this one.
        (self.edit.base, self.edit.checking) = (None, None);
        self.window = Some(window.window_handle());
        self.root = root.clone();
        self.path = path.clone();
        self.end_find(cx);
        let read = cx.background_spawn(async move {
            let preview = skyelab_core::files::read_preview(&root, &path)?;
            let image = match &preview {
                Preview::Image(full) => Some(image(full)?),
                _ => None,
            };
            anyhow::Ok((preview, image))
        });
        self._load = Some(cx.spawn_in(window, async move |this, cx| {
            let read = read.await;
            let _ = this.update_in(cx, |this, window, cx| this.loaded(read, line, window, cx));
        }));
        cx.notify();
    }

    fn loaded(
        &mut self,
        read: anyhow::Result<(Preview, Option<Arc<gpui::Image>>)>,
        line: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.body = match read {
            Ok((_, Some(image))) => Body::Image(image),
            Ok((Preview::Text(text), _)) => {
                let lang = crate::ui::syntax::language(&self.path);
                self.editor.update(cx, |e, cx| {
                    e.set_language(&lang, cx);
                    e.set_value(&text, window, cx);
                    match line {
                        Some(l) => e.jump_to_line(l.saturating_sub(1) as usize, window, cx),
                        None => e.set_cursor_line(0, window, cx),
                    }
                });
                // Beside the tree, the tree keeps the keys: arrows go on browsing files.
                if !self.in_files_tab {
                    self.editor.update(cx, |e, cx| e.focus(window, cx));
                }
                self.text_loaded(text);
                Body::Text
            }
            Ok((Preview::Binary | Preview::Image(_), _)) => {
                Body::Note("This is a binary file, so it has no text preview.".into())
            }
            Ok((Preview::TooLarge(n), _)) => Body::Note(
                format!(
                    "This file is too large to preview ({:.1} MB).",
                    n as f64 / 1e6
                )
                .into(),
            ),
            Err(e) => Body::Note(format!("{e:#}").into()),
        };
        cx.notify();
    }

    /// The note shown instead of the file (a refusal, a binary file), if any.
    #[cfg(all(test, unix))] // read only by tree_ws_test, which runs the fake agent
    pub(in crate::workspace) fn note(&self) -> Option<&str> {
        match &self.body {
            Body::Note(text) => Some(text),
            _ => None,
        }
    }

    /// mod+F: the find bar over the text (none for an image or a note), its query selected.
    fn find_in_file(&mut self, _: &FindInThread, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.body, Body::Text) {
            return;
        }
        open_bar(
            &mut self.find,
            "Find in file",
            window,
            cx,
            Self::find_changed,
            Self::find_step,
        );
    }

    /// A new query: the editor counts and highlights it, and shows the match nearest the view.
    fn find_changed(&mut self, cx: &mut Context<Self>) {
        let Some(input) = &self.find.input else {
            return;
        };
        let query = input.read(cx).value().to_string();
        if query == self.find.query {
            return; // Enter reports a change too, with the same text: it keeps the place
        }
        self.editor
            .update(cx, |e, cx| e.set_search(query.trim(), cx));
        self.find.query = query;
        self.sync_find(cx);
    }

    /// The next (or previous) match, wrapping around.
    fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.find.input.is_none() {
            return; // no bar, no search to step through
        }
        self.editor.update(cx, |e, cx| e.search_step(forward, cx));
        self.sync_find(cx);
    }

    /// The bar's count from the editor's matcher.
    fn sync_find(&mut self, cx: &mut Context<Self>) {
        let e = self.editor.read(cx);
        self.find.matches = e.search_matches().iter().map(|r| r.start).collect();
        self.find.active = e.search_current().unwrap_or(0);
        cx.notify();
    }

    /// Closes the bar and the editor's highlights.
    fn end_find(&mut self, cx: &mut Context<Self>) {
        if self.find.input.take().is_some() {
            self.find = Find::default();
            self.editor.update(cx, |e, cx| e.clear_search(cx));
        }
    }

    fn close_find(&mut self, _: &CloseFind, window: &mut Window, cx: &mut Context<Self>) {
        self.end_find(cx);
        self.editor.update(cx, |e, cx| e.focus(window, cx));
        cx.notify();
    }

    fn find_next(&mut self, _: &FindNext, _: &mut Window, cx: &mut Context<Self>) {
        self.find_step(true, cx);
    }

    fn find_previous(&mut self, _: &FindPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.find_step(false, cx);
    }

    /// The name, with a dot while edits are unsaved.
    fn title_text(&self) -> SharedString {
        match self.edit.dirty {
            true => format!("{} •", self.name()).into(),
            false => self.name(),
        }
    }

    pub(in crate::workspace) fn name(&self) -> SharedString {
        self.path.file_name().map_or_else(
            || "Preview".into(),
            |n| n.to_string_lossy().into_owned().into(),
        )
    }
}

/// The image file `full` (already checked by `read_preview`: inside the folder, at most its size cap), read once. Its
/// format comes from its bytes, as GPUI's path loader did, and is one of `read_preview`'s rasters: never SVG (it can
/// load files from its hrefs).
pub(in crate::workspace) fn image(full: &Path) -> anyhow::Result<Arc<gpui::Image>> {
    // The cap again: the file may have grown since it was checked.
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(
            std::fs::File::open(full).context("Can't read this file.")?,
            skyelab_core::files::MAX_IMAGE_BYTES + 1,
        ),
        &mut bytes,
    )
    .context("Can't read this file.")?;
    if bytes.len() as u64 > skyelab_core::files::MAX_IMAGE_BYTES {
        anyhow::bail!("This file is too large to preview.");
    }
    use gpui::ImageFormat as F;
    let format = match bytes.as_slice() {
        [0x89, b'P', b'N', b'G', ..] => F::Png,
        [0xFF, 0xD8, 0xFF, ..] => F::Jpeg,
        [b'G', b'I', b'F', b'8', ..] => F::Gif,
        b if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") => F::Webp,
        [b'B', b'M', ..] => F::Bmp,
        _ => anyhow::bail!("This file isn't an image this preview draws."),
    };
    use crate::ui::image_limits::Refused;
    crate::ui::image_limits::image(format, bytes).map_err(|refused| match refused {
        Refused::TooLarge(_) => anyhow::anyhow!("This image is too large to preview."),
        Refused::Unreadable => anyhow::anyhow!("This file isn't an image this preview draws."),
    })
}
impl EventEmitter<OpenInEditor> for PreviewPanel {}
impl EventEmitter<ClosePreview> for PreviewPanel {}
impl EventEmitter<ToggleFileTree> for PreviewPanel {}

impl PreviewPanel {
    /// Closes a preview shown inside the Files tab, asking first about unsaved edits (Cancel keeps it).
    pub(in crate::workspace) fn close_in_place(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave(Box::new(|_, _, cx| cx.emit(ClosePreview)), window, cx);
    }
}

impl BasePanel for PreviewPanel {
    fn panel_name(&self) -> &'static str {
        "FilePreview"
    }
    /// Not while edits are unsaved: no ×, and the tab's Close asks first (`close_panel`).
    fn closable(&self, _: &App) -> bool {
        !self.edit.dirty
    }
    fn on_removed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.path.as_os_str().is_empty() {
            let (root, path) = (self.root.clone(), self.path.clone());
            crate::workspace::reopen::remember(
                window,
                crate::workspace::reopen::Closed::Preview { root, path },
                cx,
            );
        }
    }
}

impl Panel for PreviewPanel {
    fn tab_name(&self, _: &App) -> Option<SharedString> {
        Some(self.title_text())
    }
    fn title(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::workspace::tab_context_menu::tab_title(cx.entity_id().into(), self.title_text())
    }
}

impl Focusable for PreviewPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for PreviewPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("PreviewPanel");
        let find = find_bar(
            &self.find,
            cx,
            |this, forward, cx| this.find_step(forward, cx),
            |this, window, cx| this.close_find(&CloseFind, window, cx),
        );
        let theme = cx.theme();
        let shown = self.path.strip_prefix(&self.root).unwrap_or(&self.path);
        let dir = shown
            .parent()
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default();
        let header = h_flex()
            .h(ui::ROW_H)
            .flex_none()
            .px_3()
            .gap_2()
            .border_b_1()
            .border_color(theme.border)
            .text_size(ui::META)
            // The name gives way before the buttons, so the ✕ never runs under the tree's divider (#122).
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(self.title_text()),
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_color(theme.muted_foreground)
                    .child(dir),
            )
            .when(self.can_edit(), |row| {
                row.child(
                    Button::new("preview-edit")
                        .ghost()
                        .xsmall()
                        .icon(SkyeIcon::PenLine)
                        .selected(self.edit.on)
                        .tooltip(if self.edit.on { "Stop editing" } else { "Edit" })
                        .on_click(cx.listener(|this, _, window, cx| this.toggle_edit(window, cx))),
                )
            })
            .child(
                Button::new("preview-open-editor")
                    .ghost()
                    .xsmall()
                    .icon(SkyeIcon::ExternalLink)
                    .tooltip("Open in editor")
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.emit(OpenInEditor {
                            root: this.root.clone(),
                            path: this.path.clone(),
                        })
                    })),
            )
            .when(self.in_files_tab, |row| {
                let shown = self.tree_shown;
                row.child(
                    Button::new("preview-tree-toggle")
                        .ghost()
                        .xsmall()
                        .icon(SkyeIcon::PanelRight)
                        .selected(shown)
                        .tooltip(if shown {
                            "Hide file tree"
                        } else {
                            "Show file tree"
                        })
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ToggleFileTree))),
                )
                .child(
                    Button::new("preview-close")
                        .ghost()
                        .xsmall()
                        .icon(SkyeIcon::Close)
                        .tooltip("Close preview")
                        .on_click(
                            cx.listener(|this, _, window, cx| this.close_in_place(window, cx)),
                        ),
                )
            });
        let note = |text: SharedString| {
            div()
                .p_4()
                .text_size(ui::BODY)
                .text_color(theme.muted_foreground)
                .child(text)
        };
        let body = match &self.body {
            Body::Loading => note("Loading…".into()).into_any_element(),
            Body::Note(text) => note(text.clone()).into_any_element(),
            Body::Image(image) => {
                let (shown, name) = (image.clone(), self.name());
                div()
                    .id("preview-image")
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(format!("Open image {name}"))
                    .size_full()
                    .p_4()
                    .cursor_pointer()
                    .child(
                        img(image.clone())
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    )
                    .on_click(move |_, window, cx| {
                        crate::workspace::image_viewer::open(
                            shown.clone(),
                            name.clone(),
                            window,
                            cx,
                        )
                    })
                    .into_any_element()
            }
            Body::Text => ui::CodeEditor::new(&self.editor)
                .read_only(!self.edit.on)
                .accessibility_label(self.name())
                .into_any_element(),
        };
        v_flex()
            .id("file-preview")
            .key_context(PREVIEW_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::find_in_file))
            .on_action(cx.listener(Self::find_next))
            .on_action(cx.listener(Self::find_previous))
            .on_action(cx.listener(Self::close_find))
            .on_action(cx.listener(Self::save_file))
            .on_action(cx.listener(Self::escape))
            .on_action(cx.listener(Self::close_panel))
            .size_full()
            .bg(theme.background)
            .child(header)
            .children(self.banner(cx))
            .children(find)
            .child(div().flex_1().min_h_0().child(body))
    }
}
