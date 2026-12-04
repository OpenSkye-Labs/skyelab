//! The Files tab's layout, as T3's Files surface: the tree alone, or a file opened from it on the left and the tree
//! as a column on the right, a divider between them that resizes the column by drag or by Left/Right, Home/End.

use super::super::preview::{ClosePreview, OpenInEditor, PreviewPanel, ToggleFileTree};
use super::{Activate, CONTEXT, FileTreePanel, ROW, SelectNext, SelectPrev};
use crate::ui::A11yScrollArea as _;
use crate::ui::{self, ActiveTheme as _, TestSupportExt as _, v_flex};
use gpui::{
    AppContext as _, Context, DragMoveEvent, Focusable as _, IntoElement, Pixels, Render, Window,
    div, prelude::*, px, uniform_list,
};

/// T3's 40% share of the tools panel's 560 px default, so the file is the wider pane (#122).
pub(super) const DEFAULT_W: Pixels = px(224.);
const MIN_W: Pixels = px(160.);
/// The file keeps this much before the tree shrinks below the width it was given (T3's `FILE_CONTENT_MIN_WIDTH`).
const PREVIEW_MIN_W: Pixels = px(256.);
/// The divider's own width.
const DIVIDER_W: Pixels = px(5.);
/// An open file gets this much before the tree shows beside it unasked: about 70 columns of code (#122).
const PREVIEW_ROOM: Pixels = px(480.);
const MAX_W: Pixels = px(560.);
/// The keyboard's step (T3's).
const KEY_STEP: Pixels = px(16.);

/// The divider being dragged.
#[derive(Clone)]
struct ExplorerDrag;

/// What follows the mouse while the divider is dragged: nothing (the column itself moves).
struct NoPreview;

impl Render for NoPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl FileTreePanel {
    /// Whether the tree shows: always without an open file; beside one, as the user chose, else when the tab is wide
    /// enough for both (T3 lets its explorer be hidden while a file is open).
    pub(in crate::workspace) fn shows_tree(&self) -> bool {
        self.preview.is_none()
            || self
                .tree_shown
                .unwrap_or(self.panel_w.get() >= MIN_W + DIVIDER_W + PREVIEW_ROOM)
    }

    pub(in crate::workspace) fn set_tree_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.tree_shown = Some(shown);
        cx.notify();
    }

    /// Records the tab's width as drawn; a width that changes whether the tree fits redraws the tab once.
    fn measure(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (cell, view, chosen) = (self.panel_w.clone(), cx.entity_id(), self.tree_shown);
        let fits = |w: Pixels| w >= MIN_W + DIVIDER_W + PREVIEW_ROOM;
        gpui::canvas(
            move |bounds, _, cx| {
                let old = cell.replace(bounds.size.width);
                if chosen.is_none() && fits(old) != fits(bounds.size.width) {
                    cx.defer(move |cx| cx.notify(view));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    fn set_width(&mut self, w: Pixels, cx: &mut Context<Self>) {
        let w = w.clamp(MIN_W, MAX_W);
        if w != self.explorer_w {
            self.explorer_w = w;
            cx.notify();
        }
    }

    /// Shows a file opened from the tree beside it (the preview is made here: it needs the window).
    fn show_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.pending_open.take() else {
            return;
        };
        let root = self.root.clone();
        let preview = match &self.preview {
            Some(p) => p.clone(),
            None => {
                let p = cx.new(|cx| {
                    let mut p = PreviewPanel::new(window, cx);
                    p.in_files_tab = true;
                    p
                });
                self._preview = vec![
                    cx.subscribe(&p, |this, _, _: &ToggleFileTree, cx| {
                        let shown = this.shows_tree();
                        this.set_tree_shown(!shown, cx);
                    }),
                    cx.subscribe(&p, |this, _, _: &ClosePreview, cx| {
                        (this.preview, this._preview) = (None, Vec::new());
                        cx.notify();
                    }),
                    cx.subscribe(&p, |_, _, e: &OpenInEditor, cx| {
                        cx.emit(OpenInEditor {
                            root: e.root.clone(),
                            path: e.path.clone(),
                        })
                    }),
                ];
                self.preview = Some(p.clone());
                p
            }
        };
        match self.remote.clone() {
            Some((env, at)) => preview.update(cx, |p, cx| {
                p.show_remote(&env, at, path.to_string_lossy().into_owned(), window, cx)
            }),
            None => preview.update(cx, |p, cx| p.show(root, path, None, window, cx)),
        }
    }

    /// The tab's Close while the preview beside the tree holds edits: asks Save / Discard / Cancel first.
    fn close_panel(
        &mut self,
        a: &crate::ui::dock::ClosePanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match &self.preview {
            Some(p) if p.read(cx).unsaved() => p.update(cx, |p, cx| p.close_panel(a, window, cx)),
            _ => cx.propagate(),
        }
    }

    fn divider(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let focused = self.divider_focus.is_focused(window);
        div()
            .id("file-tree-divider")
            .test_support()
            .role(gpui::accesskit::Role::Splitter)
            .aria_label("Resize file explorer")
            .track_focus(&self.divider_focus)
            .flex_none()
            .w(DIVIDER_W)
            .h_full()
            .flex()
            .justify_center()
            .cursor_col_resize()
            .child(
                div()
                    .w(px(1.))
                    .h_full()
                    .bg(if focused { theme.ring } else { theme.border }),
            )
            .on_click(cx.listener(|this, _, window, cx| window.focus(&this.divider_focus, cx)))
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                if k.modifiers.modified() {
                    return;
                }
                // The column is on the right: Left widens it, as in T3.
                let w = match k.key.as_str() {
                    "left" => this.explorer_w + KEY_STEP,
                    "right" => this.explorer_w - KEY_STEP,
                    "home" => MIN_W,
                    "end" => MAX_W,
                    _ => return,
                };
                cx.stop_propagation();
                this.set_width(w, cx);
            }))
            .on_drag(ExplorerDrag, |_, _, _, cx| cx.new(|_| NoPreview))
    }

    /// A reveal's glide: from where the list is to the row, over `motion::SETTLE` (at once under Reduce Motion, or
    /// when the list has never been drawn and has no height to aim with).
    fn step_glide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(g) = self.glide.as_mut() else {
            return;
        };
        let handle = self.scroll.0.borrow().base_handle.clone();
        let view = handle.bounds().size.height;
        if cx.reduce_motion() || view <= px(0.) {
            self.scroll
                .scroll_to_item(g.to, gpui::ScrollStrategy::Center);
            self.glide = None;
            return;
        }
        let content = ROW * self.rows.len() as f32 + px(8.);
        let floor = -(content - view).max(px(0.));
        let target = (-(ROW * g.to as f32 + px(4.) - (view - ROW) / 2.)).clamp(floor, px(0.));
        let now = cx.background_executor().now();
        let at = handle.offset();
        let (from, start) = *g.from.get_or_insert((at.y.into(), now));
        let t = (now.saturating_duration_since(start).as_secs_f32()
            / ui::motion::SETTLE.as_secs_f32())
        .min(1.);
        let target: f32 = target.into();
        let y = from + (target - from) * ui::motion::spring_ease(t);
        handle.set_offset(gpui::point(at.x, px(y)));
        if t < 1. {
            window.request_animation_frame();
        } else {
            self.glide = None;
        }
    }
}

impl Render for FileTreePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("FileTreePanel");
        self.show_pending(window, cx);
        let shows = self.shows_tree();
        // A hidden tree can't keep the keyboard: the open file takes it.
        if let Some(p) = self
            .preview
            .clone()
            .filter(|_| !shows && self.focus.is_focused(window))
        {
            window.focus(&p.focus_handle(cx), cx);
        }
        if let Some(p) = self
            .preview
            .clone()
            .filter(|p| p.read(cx).tree_shown != shows)
        {
            p.update(cx, |p, cx| {
                p.tree_shown = shows;
                cx.notify();
            });
        }
        self.step_glide(window, cx);
        let now = cx.background_executor().now();
        self.appeared
            .retain(|_, at| now.saturating_duration_since(*at) < ui::motion::FADE_FAST * 3);
        let header = self.render_header(window, cx);
        let theme = cx.theme();
        let filtering = !self.filter.query.is_empty();
        let note = match (
            &self.error,
            self.rows.is_empty(),
            self.tree.loaded.is_empty(),
        ) {
            (Some(e), _, _) => Some(e.clone()),
            (None, true, _) if filtering && self.filter.tree.is_some() => {
                Some("No matching files.".into())
            }
            (None, true, true) => Some("Loading files…".into()),
            (None, true, false) if !filtering => Some("This folder is empty.".into()),
            _ => None,
        };
        let body = v_flex()
            .id("file-tree")
            .a11y_uniform_list_area()
            .test_support()
            .role(gpui::accesskit::Role::Tree)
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
            .on_action(cx.listener(Self::open_selected_menu))
            .on_key_down(cx.listener(Self::on_key))
            .flex_1()
            .min_h_0()
            .map(|el| match note {
                Some(note) => el.child(
                    div()
                        .id("file-tree-note")
                        .test_support()
                        .role(gpui::accesskit::Role::Status)
                        .aria_label(note.clone())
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
            .children(self.render_menu());
        let column = v_flex()
            .debug_selector(|| "file-tree-column".into())
            .h_full()
            .min_w_0()
            .map(|el| match self.preview.is_some() {
                // Its width as given, but it gives way first (to its floor) on a panel too narrow for that and the
                // file's `PREVIEW_MIN_W` (#122).
                true => el
                    .flex_basis(self.explorer_w)
                    .flex_shrink(100.)
                    .min_w(MIN_W),
                false => el.flex_1(),
            })
            .child(header)
            .child(body);
        gpui::div()
            .id("file-tree-tab")
            .on_action(cx.listener(Self::close_panel))
            .on_drag_move::<ExplorerDrag>(cx.listener(
                |this, e: &DragMoveEvent<ExplorerDrag>, _, cx| {
                    // A drag stops where the file would get less than its minimum (T3 clamps the same); the layout
                    // shrinks a wider width set by key.
                    let most = e.bounds.size.width - PREVIEW_MIN_W - DIVIDER_W;
                    this.set_width((e.bounds.right() - e.event.position.x).min(most), cx);
                },
            ))
            .flex()
            .relative()
            .size_full()
            .bg(theme.background)
            .child(self.measure(cx))
            .when_some(self.preview.clone(), |el, p| {
                el.child(
                    div()
                        .debug_selector(|| "file-preview-pane".into())
                        .flex_basis(PREVIEW_MIN_W)
                        .flex_grow(1.)
                        .flex_shrink(1.)
                        .min_w_0()
                        .overflow_hidden()
                        .h_full()
                        .child(p),
                )
                .when(shows, |el| el.child(self.divider(window, cx)))
            })
            .when(shows, |el| el.child(column))
    }
}
