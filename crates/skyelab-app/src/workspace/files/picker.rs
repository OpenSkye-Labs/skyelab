//! The file picker (mod+P): a palette-style fuzzy finder over the thread's folder (T3's ProjectFilePicker). Enter
//! previews the file; mod+Enter opens it in the user's editor.

use crate::palette::score;
use crate::ui;
use crate::ui::ActiveTheme as _;
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, IntoElement, KeyBinding,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Task, Window, actions,
    div, prelude::*,
};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use ui::{CommandItem, CommandList, CommandListState};

actions!(skyelab, [OpenPickedInEditor]);

/// How many files the list shows (T3's limit).
pub(in crate::workspace) const MAX_ROWS: usize = 200;
/// How many files a folder lists at most; past this the picker only finds the first ones.
const MAX_FILES: usize = 100_000;
const CONTEXT: &str = "FilePicker";

pub(in crate::workspace) fn bind_keys(cx: &mut App) {
    let key = if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    };
    cx.bind_keys([
        KeyBinding::new(key, OpenPickedInEditor, Some(CONTEXT)),
        KeyBinding::new(
            super::preview::SAVE_KEY,
            super::preview::SaveFile,
            Some(super::preview::PREVIEW_CONTEXT),
        ),
    ]);
}

/// Runs a pick: the path (relative to the root) and whether it goes to the editor.
pub(in crate::workspace) type OnPick = Rc<dyn Fn(PathBuf, bool, &mut Window, &mut App)>;

pub(in crate::workspace) struct FilePicker {
    state: Entity<CommandListState>,
    field: Entity<ui::TextInput>,
    /// Until the folder's files are listed.
    loading: bool,
    pub(in crate::workspace) files: Arc<Vec<String>>,
    /// Indexes into `files`, as listed.
    pub(in crate::workspace) shown: Vec<usize>,
    prev: FocusHandle,
    on_pick: OnPick,
    /// The one heading over the rows: the folder's name (T3 heads them with the project's).
    title: SharedString,
    _rank: Option<Task<()>>,
    _field: Subscription,
}

/// The folder's files as the picker and the Files filter list them: what git tracks or would add, at most
/// `MAX_FILES`. Blocking: call it off the UI thread.
pub(in crate::workspace) fn list_files(root: &std::path::Path) -> Vec<String> {
    // A folder git doesn't know (or no git) is walked instead, still skipping ignored files.
    skyelab_git::project_files(root)
        .map(|mut f| {
            f.truncate(MAX_FILES);
            f
        })
        .unwrap_or_else(|_| skyelab_core::files::walk(root, MAX_FILES))
}

/// Indexes of the files `query` fuzzy-matches, best first, at most `limit`. The file name counts more than its folder.
pub(in crate::workspace) fn rank_files(query: &str, files: &[String], limit: usize) -> Vec<usize> {
    let query = query.trim().trim_start_matches(['@', '.', '/']);
    if query.is_empty() {
        // Dotfiles and files under dot folders last: they are seldom what you open.
        let hidden = |i: &usize| files[*i].split('/').any(|c| c.starts_with('.'));
        let (dots, rest): (Vec<usize>, Vec<usize>) = (0..files.len()).partition(hidden);
        return rest.into_iter().chain(dots).take(limit).collect();
    }
    let mut scored: Vec<(i32, usize)> = files
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let name = f.rsplit('/').next().unwrap_or(f);
            let by_name = score(query, name).map(|s| s + 20);
            by_name.max(score(query, f)).map(|s| (s, i))
        })
        .collect();
    // Ties keep the shorter path first.
    scored.sort_by_key(|&(s, i)| (std::cmp::Reverse(s), files[i].len(), i));
    scored.into_iter().take(limit).map(|(_, i)| i).collect()
}

/// Lists `root`'s files off the UI thread and opens the picker over them.
pub(in crate::workspace) fn open(
    root: PathBuf,
    prev: FocusHandle,
    on_pick: OnPick,
    window: &mut Window,
    cx: &mut App,
) -> Entity<FilePicker> {
    let title = SharedString::from(root.file_name().map_or_else(
        || root.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    ));
    let state = cx.new(|_| CommandListState::new());
    let field = cx.new(|cx| ui::TextInput::new(window, cx).placeholder("Search files"));
    let picker = cx.new(|cx| {
        let sub = cx.subscribe_in(
            &field,
            window,
            |p: &mut FilePicker, field, e: &ui::TextInputEvent, _, cx| {
                if matches!(e, ui::TextInputEvent::Change) {
                    let query = field.read(cx).value().to_string();
                    p.rank(query, cx);
                    p.state.update(cx, |s, cx| s.select_first(cx));
                }
            },
        );
        FilePicker {
            state,
            field: field.clone(),
            loading: true,
            files: Arc::default(),
            shown: Vec::new(),
            prev,
            on_pick,
            title,
            _rank: None,
            _field: sub,
        }
    });
    let list = cx.background_spawn(async move { list_files(&root) });
    let weak = picker.downgrade();
    window
        .spawn(cx, async move |cx| {
            let files = list.await;
            let _ = weak.update_in(cx, |p, _, cx| {
                p.files = Arc::new(files);
                p.loading = false;
                let query = p.field.read(cx).value().to_string();
                p.rank(query, cx);
            });
        })
        .detach();
    // T3's file picker is its palette: the same card, field, rows and footer.
    crate::palette::open_card(picker.clone().into(), "Open file", window, cx);
    field.update(cx, |f, cx| f.focus(window, cx));
    picker
}

impl FilePicker {
    /// Ranks the files for `query` off the UI thread; a newer query drops the older ranking.
    fn rank(&mut self, query: String, cx: &mut Context<Self>) {
        let files = self.files.clone();
        let ranked = cx.background_spawn(async move { rank_files(&query, &files, MAX_ROWS) });
        self._rank = Some(cx.spawn(async move |p, cx| {
            let shown = ranked.await;
            let _ = p.update(cx, |p, cx| {
                p.shown = shown;
                cx.notify();
            });
        }));
    }

    /// Picks row `row` (of what's listed): closes the dialog, puts focus back, then runs the pick.
    pub(in crate::workspace) fn pick(
        &mut self,
        row: usize,
        editor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.shown.get(row).and_then(|&i| self.files.get(i)) else {
            return;
        };
        let (path, on_pick, prev) = (PathBuf::from(path), self.on_pick.clone(), self.prev.clone());
        crate::ui::close_dialog(window, cx);
        window.focus(&prev, cx);
        on_pick(path, editor, window, cx);
    }

    fn pick_in_editor(
        &mut self,
        _: &OpenPickedInEditor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(ix) = self.state.read(cx).selected() {
            self.pick(ix.row, true, window, cx);
        }
    }
}

/// T3's file row: the type icon the Files tree shows, the name (the letters `query` matched in bold) over its path.
fn row(path: &str, query: &str) -> ui::CommandRow {
    let name = path.rsplit('/').next().unwrap_or(path);
    let query = query.trim().trim_start_matches(['@', '.', '/']);
    ui::CommandRow::new(super::file_icons::file_icon(name), name.to_owned())
        .strong(crate::palette::match_ranges(query, name, None))
        .subtitle(Some(SharedString::from(path.to_owned())))
}

impl Render for FilePicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("FilePicker");
        let query = self.field.read(cx).value().to_string();
        let items = self
            .shown
            .iter()
            .filter_map(|&i| self.files.get(i))
            .map(|path| {
                let (path, query) = (path.clone(), query.clone());
                CommandItem::new(path.clone()).child(move |_, _| row(&path, &query))
            });
        let this = cx.entity().downgrade();
        div()
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::pick_in_editor))
            .child(
                CommandList::new(&self.state)
                    .accessibility_label("Files")
                    .bg(gpui::transparent_black())
                    .max_h(crate::palette::list_max_h(false))
                    .header(
                        crate::palette::search_field(&self.field, "Search files", self.loading, cx)
                            .into_any_element(),
                    )
                    .loading(self.loading)
                    .group(
                        ui::CommandGroup::new()
                            .label(self.title.clone())
                            .items(items),
                    )
                    // The palette's key hints, so both pickers look alike.
                    .footer(crate::palette::footer(false, false, cx).into_any_element())
                    .empty(
                        div()
                            .py_10()
                            .w_full()
                            .text_center()
                            .text_size(ui::BODY)
                            .text_color(cx.theme().muted_foreground)
                            .child("No matching files.")
                            .into_any_element(),
                    )
                    .on_confirm(move |ix, window, cx| {
                        _ = this.update(cx, |p, cx| p.pick(ix.row, false, window, cx));
                    }),
            )
    }
}
