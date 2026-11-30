//! What every approval box that can cut its content off shares (the diff, the command, the JSON): it measures how many
//! of its rows end below its 160 px edge after each layout, marks a cut with a fade, and says "N more lines not shown"
//! with View all right above the answers, so nothing is allowed unseen without a sign.

use super::super::changes_model::LineKind;
use super::super::diff_viewer::DiffViewer;
use super::super::thread_items::ItemsView;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::TestSupportExt as _;
use crate::ui::h_flex;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, Focusable as _, Hsla, IntoElement, Pixels,
    SharedString, Window, div, prelude::*, px,
};
use std::cell::Cell;
use std::rc::Rc;

use super::DETAIL_MAX_H;

/// A line of a diff the View all dialog draws.
pub(super) type Line = (Option<u32>, Option<u32>, LineKind, String);

/// The most characters a command or JSON box builds of one line; a longer line counts as not shown.
const LINE_CHARS: usize = 2000;

/// How many of the box's laid-out rows end below its bottom edge, counted from its top row (so scrolling doesn't
/// change it). A zero-height child (the scroll area's recorder) is no row.
fn rows_below(rows: &[Bounds<Pixels>]) -> usize {
    let rows = || rows.iter().filter(|b| b.size.height > px(0.));
    let Some(top) = rows().map(|b| b.top()).reduce(|a, b| a.min(b)) else {
        return 0;
    };
    let edge = top + px(DETAIL_MAX_H + 0.5);
    rows().filter(|b| b.bottom() > edge).count()
}

/// What the card says above its answers when it holds only a part (empty when it holds all of it).
pub(super) fn not_shown_text(lines: usize) -> String {
    match lines {
        0 => String::new(),
        1 => "1 more line not shown".into(),
        n => format!("{} more lines not shown", thousands(n)),
    }
}

/// `2000` as `2,000`.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// One box's measurement: how many rows ended below its edge at the last layout (`below`). Every layout measures
/// again and redraws when the count changed (the first one, a resize, a wider font), so the card never says less
/// than it hides.
pub(super) struct Cut {
    cell: Rc<Cell<Option<usize>>>,
    view: gpui::EntityId,
    pub(super) below: usize,
}

/// The measurement named `key` (an ask can come round again under the same id, so the key carries its input).
pub(super) fn cut<V: 'static>(key: &str, window: &mut Window, cx: &mut Context<V>) -> Cut {
    let cell = window
        .use_keyed_state(
            SharedString::from(format!("approval-cut-{key}")),
            cx,
            |_, _| Rc::new(Cell::new(None::<usize>)),
        )
        .read(cx)
        .clone();
    Cut {
        below: cell.get().unwrap_or(0),
        cell,
        view: window.current_view(),
    }
}

impl Cut {
    /// `rows` (the box's scrolling element, before its id, one child per row) measured after each layout.
    pub(super) fn measure(&self, rows: Div) -> Div {
        let (cell, view) = (self.cell.clone(), self.view);
        rows.on_children_prepainted(move |rows, window, _| {
            let n = rows_below(&rows);
            if cell.get() != Some(n) {
                cell.set(Some(n));
                // Outside the draw: a notify or refresh sent from prepaint is dropped.
                window.on_next_frame(move |_, cx| cx.notify(view));
            }
        })
    }

    /// T3's fade at a cut, over the bottom of the box's frame (`relative`), drawn on `bg`: the box holds more than it
    /// shows. `None` while nothing is cut.
    pub(super) fn fade(&self, selector: &'static str, bg: Hsla) -> Option<Div> {
        (self.below > 0).then(|| {
            div()
                .debug_selector(move || selector.into())
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(px(28.))
                .bg(gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(bg.opacity(0.), 0.),
                    gpui::linear_color_stop(bg, 1.),
                ))
        })
    }
}

/// "N more lines not shown" (a Label, so a screen reader reads it too) with View all, for box `part` of ask `id`
/// (a card can cut two boxes, and their ids must differ); `None` when
/// nothing is hidden. The rest is one click away, never an allow on lines the card gives no sign of.
pub(super) fn not_shown<V: ItemsView>(
    id: &str,
    part: &str,
    hidden: usize,
    view_all: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> Option<AnyElement> {
    if hidden == 0 {
        return None;
    }
    let said = not_shown_text(hidden);
    let theme = cx.theme();
    Some(
        h_flex()
            .gap_2()
            .text_size(ui::META)
            .text_color(theme.muted_foreground)
            .child(
                div()
                    .id(SharedString::from(format!(
                        "approval-not-shown-{part}-{id}"
                    )))
                    .debug_selector(|| "approval-not-shown".into())
                    .test_support()
                    .role(gpui::accesskit::Role::Label)
                    .aria_label(said.clone())
                    .child(said),
            )
            .child(
                Button::new(SharedString::from(format!("approval-view-all-{part}-{id}")))
                    .debug_selector(|| "approval-view-all".into())
                    .ghost()
                    .xsmall()
                    .label("View all")
                    .on_click(cx.listener(view_all)),
            )
            .into_any_element(),
    )
}

/// What an approval text box built of its text: how many lines (`built`), how many it left out (`unbuilt`), and
/// which built ones it cut short (`short`).
pub(super) struct TextCut {
    built: usize,
    unbuilt: usize,
    short: Vec<usize>,
}

impl TextCut {
    /// How many lines the card doesn't show whole when `below` built rows end past the box's edge: those, the
    /// unbuilt ones and the short ones above them (the rows past the edge are the last ones, so a short line among
    /// them is counted once).
    pub(super) fn hidden(&self, below: usize) -> usize {
        let edge = self.built.saturating_sub(below);
        below + self.unbuilt + self.short.iter().filter(|&&ix| ix < edge).count()
    }
}

/// Text in an approval box as T3 draws it (mono, lines kept, wrapped, never clipped at the edge): its first
/// `PREVIEW_LINES` lines of up to 2,000 characters each, one child per line. `kind` names the rows' debug selectors
/// (`approval-<kind>-line-<n>`).
pub(super) fn text_rows(text: &str, kind: &'static str) -> (Vec<AnyElement>, TextCut) {
    let mut lines = text.split('\n');
    let mut short = Vec::new();
    let rows: Vec<AnyElement> = lines
        .by_ref()
        .take(super::PREVIEW_LINES)
        .enumerate()
        .map(|(ix, line)| {
            let line = match line.char_indices().nth(LINE_CHARS) {
                Some((at, _)) => {
                    short.push(ix);
                    format!("{}…", &line[..at])
                }
                None => line.to_owned(),
            };
            // An empty line still takes a row, as it does in the text.
            let line = if line.is_empty() { " ".into() } else { line };
            div()
                .debug_selector(move || format!("approval-{kind}-line-{ix}"))
                .child(line)
                .into_any_element()
        })
        .collect();
    let cut = TextCut {
        built: rows.len(),
        // Counted, not collected: a 1 MB input never lists its lines.
        unbuilt: lines.count(),
        short,
    };
    (rows, cut)
}

/// `text` as plain numbered lines for the View all dialog.
pub(super) fn numbered(text: &str) -> Vec<Line> {
    (1..)
        .zip(text.split('\n'))
        .map(|(n, l)| (Some(n), Some(n), LineKind::Context, l.to_owned()))
        .collect()
}

/// The whole text or change in a dialog titled `title`, so a 2,000-line Write or a long command is all there to read
/// before it is allowed. The viewer has the focus, so the keyboard reads it at once.
pub(super) fn view_all(
    title: String,
    lines: Vec<Line>,
    breaks: Vec<usize>,
    window: &mut Window,
    cx: &mut App,
) {
    let viewer = cx.new(|cx| DiffViewer::new(&title, lines, breaks, cx));
    let focus = viewer.focus_handle(cx);
    let height = window.viewport_size().height * 0.7;
    crate::ui::open_dialog(window, cx, move |dialog, _, _| {
        dialog.w(px(960.)).title(title.clone()).child(
            div()
                .debug_selector(|| "approval-view-all-dialog".into())
                .w_full()
                .h(height)
                .child(viewer.clone()),
        )
    });
    window.focus(&focus, cx);
}
