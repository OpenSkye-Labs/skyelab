//! The files a finished turn changed, under its reply (T3's changed-files card in `TimelineAssistantRows`): read from
//! the turn's checkpoint diff, never from a new walk of the tree. Turn divider k is checkpoint turn k, which holds
//! only while the thread has as many dividers as checkpointed turns. A crash or rerun that took a checkpoint
//! without a divider, or a turn that took none (the folder wasn't a repo yet), turns the rows off rather than list
//! another turn's files.

#[path = "minimap.rs"]
pub(super) mod minimap;

use super::thread::ThreadView;
use super::thread_items::ItemsView;
use super::thread_model::Item;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{AnyElement, Context, FontWeight, SharedString, Task, div, prelude::*, px};
use std::collections::HashMap;
use std::path::PathBuf;

/// One changed file of a turn.
#[derive(Debug, Clone, PartialEq)]
pub struct FileStat {
    /// Absolute: the Changes tab reveals it by its place under the repo root.
    pub path: PathBuf,
    /// Repo-root relative, as shown.
    pub rel: String,
    pub added: usize,
    pub removed: usize,
    /// Shown instead of "+0 −0" for a file with no lines counted: "binary", "too large to show", "new file" (empty),
    /// or, in a shared turn, `shared_turns::ALSO_EDITED`.
    pub note: Option<&'static str>,
}

/// A thread view's timeline state beyond its items: turn files, the find bar, a dismissed failure banner, the
/// minimap's hovered tick.
#[derive(Default)]
pub struct Timeline {
    pub files: TurnFiles,
    pub find: super::thread_find::Find,
    /// The failed row whose banner the user closed.
    pub dismissed_failure: Option<usize>,
    /// The minimap tick under the pointer, by prompt number.
    pub minimap_hover: Option<usize>,
    /// A minimap jump on its way (`smooth_scroll.rs`); replaced by the next one.
    pub scroll: Option<gpui::Task<()>>,
    /// The open right-click context menu for a timeline message (`timeline_menu.rs`).
    pub menu: super::timeline_menu::TimelineMenu,
    /// Row keys of new rows that have drawn: their text faded in on that first draw, and a row drawn again (scrolled
    /// back into view, its element state gone) shows at once.
    pub drawn: std::cell::RefCell<std::collections::HashSet<u64>>,
    /// Shift-Tab from the composer into rows not drawn (`timeline_entry`).
    pub entry: super::timeline_view::entry::Entry,
}

#[derive(Default)]
pub struct TurnFiles {
    /// By checkpoint turn. A shared turn (`shared_turns`) holds only its own files.
    pub by_turn: HashMap<u32, Vec<FileStat>>,
    /// A shared turn's changed files left out of `by_turn`, by checkpoint turn.
    pub hidden: HashMap<u32, usize>,
    /// How many checkpointed turns the thread had at the last load.
    pub turns: usize,
    /// Diffs read, by (from tree, to tree): a pair's diff never changes, so each is read once.
    cache: HashMap<(String, String), Vec<FileStat>>,
    /// How many dividers the thread had when that load landed. A divider newer than it may still wait for its
    /// checkpoint; one counted then without a checkpoint never gets one.
    pub dividers_at_load: usize,
    _task: Option<Task<()>>,
}

/// The checkpoint turn of the divider at row `done`, if the dividers and checkpoints line up: as many of each, or
/// one newer divider whose checkpoint is still being taken (the load before it matched).
pub fn turn_of(items: &[Item], done: usize, turns: usize, dividers_at_load: usize) -> Option<u32> {
    if !matches!(items.get(done)?, Item::Done { .. }) {
        return None;
    }
    let count = |rows: &[Item]| {
        rows.iter()
            .filter(|i| matches!(i, Item::Done { .. }))
            .count()
    };
    let dividers = count(items);
    let pending = dividers == turns + 1 && dividers_at_load == turns;
    (dividers == turns || pending).then(|| count(&items[..=done]) as u32)
}

struct Loaded {
    turns: usize,
    by_turn: HashMap<u32, Vec<FileStat>>,
    hidden: HashMap<u32, usize>,
    cache: HashMap<(String, String), Vec<FileStat>>,
}

/// Each checkpointed turn's files; a shared turn's only its own (`own` and `dividers` from the thread's items).
/// Blocking (git): run off the UI thread.
fn load(
    cwd: &std::path::Path,
    key: &str,
    own: &[Vec<String>],
    dividers: usize,
    mut cache: HashMap<(String, String), Vec<FileStat>>,
) -> Option<Loaded> {
    let checkpoints = skyelab_git::checkpoints(cwd, key).ok()?;
    let bases = skyelab_git::turn_bases(cwd, key).unwrap_or_default();
    let root = skyelab_git::repo_root(cwd).ok()?;
    let tree = |turn: u32| {
        checkpoints
            .iter()
            .find(|c| c.turn == turn)
            .map(|c| c.tree.clone())
    };
    let turns = super::changes_model::turns(&checkpoints);
    let shared =
        super::thread_checkpoints::shared_turns::load(cwd, key, cwd, own, dividers == turns.len());
    let mut by_turn = HashMap::new();
    let mut hidden = HashMap::new();
    for &n in &turns {
        let from =
            super::changes_model::turn_start(&checkpoints, &bases, n).map(|c| c.tree.clone());
        let (Some(from), Some(to)) = (from, tree(n)) else {
            continue;
        };
        let pair = (from, to);
        if !cache.contains_key(&pair) {
            let Ok(diffs) = skyelab_git::diff_trees(cwd, &pair.0, &pair.1) else {
                continue;
            };
            cache.insert(pair.clone(), stats(&root, diffs));
        }
        let files = cache[&pair].clone();
        let files = match shared.get(&n) {
            Some(s) => {
                let (files, left) = super::thread_checkpoints::shared_turns::filter(files, s);
                hidden.insert(n, left);
                files
            }
            None => files,
        };
        by_turn.insert(n, files);
    }
    Some(Loaded {
        turns: turns.len(),
        by_turn,
        hidden,
        cache,
    })
}

pub(super) fn stats(root: &std::path::Path, diffs: Vec<skyelab_git::FileDiff>) -> Vec<FileStat> {
    diffs
        .into_iter()
        .filter_map(|d| {
            let rel = d.new_path.clone().or(d.old_path.clone())?;
            let lines = d.hunks.iter().flat_map(|h| &h.lines);
            let count = |f: fn(&skyelab_git::Line) -> bool| lines.clone().filter(|l| f(l)).count();
            let added = count(|l| matches!(l, skyelab_git::Line::Added(_)));
            let removed = count(|l| matches!(l, skyelab_git::Line::Removed(_)));
            let note = if d.binary {
                Some("binary")
            } else if d.too_large.is_some() {
                Some("too large to show") // its lines were dropped, so none were counted
            } else if added + removed == 0 && d.kind == skyelab_git::ChangeKind::Added {
                Some("new file")
            } else {
                None
            };
            Some(FileStat {
                path: root.join(&rel),
                rel: rel.display().to_string(),
                added,
                removed,
                note,
            })
        })
        .collect()
}

impl ThreadView {
    /// Reads the turns' files again (after a turn's checkpoint, or when the thread opens). A newer load replaces
    /// an older one.
    pub(super) fn load_turn_files(&mut self, cx: &mut Context<Self>) {
        let Some(t) = &self.thread else { return };
        let Some(key) = super::thread_checkpoints::turn_key(t) else {
            return;
        };
        let cwd = t.cwd.clone();
        let cache = self.timeline.files.cache.clone();
        let own = super::thread_checkpoints::shared_turns::own_paths(&self.items);
        let dividers = own.len() - 1;
        let task = cx.background_spawn(async move { load(&cwd, &key, &own, dividers, cache) });
        self.timeline.files._task = Some(cx.spawn(async move |this, cx| {
            let Some(l) = task.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                let f = &mut this.timeline.files;
                (f.turns, f.by_turn, f.hidden, f.cache) = (l.turns, l.by_turn, l.hidden, l.cache);
                f.dividers_at_load = this
                    .items
                    .iter()
                    .filter(|i| matches!(i, Item::Done { .. }))
                    .count();
                // The dividers grow a row: measure them again.
                for ix in 0..this.items.len() {
                    if matches!(this.items[ix], Item::Done { .. }) {
                        this.lists.splice(ix..ix + 1, 1, cx);
                    }
                }
                cx.notify();
            });
        }));
    }
}

/// "+a −r", or the note when nothing was counted ("new file", "binary"); nothing when neither says anything.
fn stat_label(
    added: usize,
    removed: usize,
    note: Option<&'static str>,
    cx: &gpui::App,
) -> Option<gpui::AnyElement> {
    let theme = cx.theme();
    if added + removed == 0 {
        return note.map(|n| {
            div()
                .flex_shrink_0()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(n)
                .into_any_element()
        });
    }
    let stat = h_flex()
        .gap_1()
        .flex_shrink_0()
        .font_family(theme.mono_font_family.clone())
        .text_size(ui::META)
        .child(
            div()
                .text_color(ui::count_ink(theme, added as u64, theme.success))
                .child(format!("+{added}")),
        )
        .child(
            div()
                .text_color(ui::count_ink(theme, removed as u64, theme.danger))
                .child(format!("−{removed}")),
        );
    Some(stat.into_any_element())
}

/// The card under turn divider `done`: "N changed files +a −r" and Open turn N diff; opened, one row per file.
pub(super) fn render<V: ItemsView>(
    this: &V,
    done: usize,
    cx: &mut Context<V>,
) -> Option<AnyElement> {
    let (turn, files) = this.turn_files(done)?;
    let hidden = this.turn_hidden(turn);
    let note = (hidden > 0).then(|| {
        div()
            .debug_selector(|| "turn-files-hidden".into())
            .px_3()
            .py_1p5()
            .text_size(ui::META)
            .text_color(cx.theme().muted_foreground)
            .child(super::thread_checkpoints::shared_turns::hidden_line(hidden))
    });
    if files.is_empty() {
        let note = note?;
        return Some(
            v_flex()
                .mt_2()
                .rounded(ui::RADIUS)
                .bg(cx.theme().secondary)
                .child(note)
                .into_any_element(),
        );
    }
    let row = this.items().key(done);
    let key = super::timeline_fold::files_key(this.items(), done);
    let open = this.is_expanded(&key);
    let (added, removed) = files
        .iter()
        .fold((0, 0), |(a, r), f| (a + f.added, r + f.removed));
    let count = match files.len() {
        1 => "1 changed file".to_owned(),
        n => format!("{n} changed files"),
    };
    let first = files[0].path.clone();
    let theme = cx.theme();
    let toggle = key.clone();
    let header = h_flex()
        .id(SharedString::from(key))
        .role(gpui::accesskit::Role::Button)
        .aria_label(count.clone())
        .aria_expanded(open)
        .debug_selector(|| "turn-files".into())
        .gap_3()
        .px_3()
        .py_1p5()
        .cursor_pointer()
        .text_size(ui::META)
        .font_weight(FontWeight::MEDIUM)
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_tool(&toggle, cx)))
        .child(
            Icon::new(if open {
                SkyeIcon::ChevronDown
            } else {
                SkyeIcon::ChevronRight
            })
            .size_3()
            .text_color(theme.muted_foreground),
        )
        .child(count)
        // One file says what it is; several with nothing counted say nothing.
        .children(stat_label(
            added,
            removed,
            (files.len() == 1).then(|| files[0].note).flatten(),
            cx,
        ))
        .child(div().flex_1())
        .child(
            Button::new(SharedString::from(format!("open-turn-diff-{done}")))
                .ghost()
                .xsmall()
                .label(format!("Open turn {turn} diff"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.open_turn_file(turn, &first, cx)
                })),
        );
    let theme = cx.theme();
    let rows = files.iter().enumerate().map(|(i, f)| {
        let path = f.path.clone();
        h_flex()
            .id(SharedString::from(format!("turn-file-{row}-{i}")))
            .role(gpui::accesskit::Role::Button)
            .aria_label(f.rel.clone())
            .debug_selector(|| "turn-file".into())
            .h(px(28.))
            .gap_2()
            .px_2()
            .rounded(ui::RADIUS_MD)
            .cursor_pointer()
            .hover(|s| s.bg(theme.accent))
            .on_click(cx.listener(move |this, _, _, cx| this.open_turn_file(turn, &path, cx)))
            .child(
                Icon::new(SkyeIcon::File)
                    .size_3p5()
                    .text_color(theme.muted_foreground),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(theme.mono_font_family.clone())
                    .text_size(ui::META)
                    .child(f.rel.clone()),
            )
            .children(stat_label(f.added, f.removed, f.note, cx))
    });
    let rows: Vec<_> = rows.collect();
    let theme = cx.theme();
    Some(
        v_flex()
            .mt_2()
            .rounded(ui::RADIUS)
            .bg(theme.secondary)
            .child(header)
            .when(open, |el| el.child(v_flex().px_1().pb_1().children(rows)))
            .children(note)
            .into_any_element(),
    )
}
