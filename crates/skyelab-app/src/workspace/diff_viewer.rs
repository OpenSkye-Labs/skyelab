//! A whole change to read before allowing it (an approval's View all): the approval card's rows, every line of them,
//! only those in view built. Text selects across rows and copies as code alone; the keyboard, the wheel and the
//! scrollbar reach every line.

use super::changes_model::LineKind;
use super::diff_view::{self, Line, ROW_H};
use super::diff_viewer_select::{
    Code, Geometry, Layer, OVERDRAW, expand_tabs, key, lines_between, selected_on, source_byte,
};
use crate::ui::syntax::{self, Spans};
use crate::ui::{ActiveTheme as _, v_flex};
use crate::ui::{Scrollbar, selection};
use gpui::{
    AnyElement, App, ClipboardItem, Context, FocusHandle, Focusable, HighlightStyle, IntoElement,
    KeyBinding, ListAlignment, ListOffset, ListState, Pixels, Render, SharedString, StyledText,
    Task, Window, accesskit, combine_highlights, div, list, prelude::*, px,
};
use std::{cell::RefCell, rc::Rc};

gpui::actions!(
    skye_diff,
    [
        ScrollUp,
        ScrollDown,
        PageUp,
        PageDown,
        First,
        Last,
        SelectAll,
        CopySelection
    ]
);

const KEY_CONTEXT: &str = "SkyeDiff";
/// Longer lines (counted as written, tabs as one byte) stay plain, as in gpui-component's viewer: syntect's regexes
/// slow down sharply on minified lines.
const MAX_PARSED_LINE: usize = 1_000;

pub(super) fn bind_keys(cx: &mut App) {
    let ctx = Some(KEY_CONTEXT);
    let (all, copy) = if cfg!(target_os = "macos") {
        ("cmd-a", "cmd-c")
    } else {
        ("ctrl-a", "ctrl-c")
    };
    cx.bind_keys([
        KeyBinding::new("up", ScrollUp, ctx),
        KeyBinding::new("down", ScrollDown, ctx),
        KeyBinding::new("pageup", PageUp, ctx),
        KeyBinding::new("pagedown", PageDown, ctx),
        KeyBinding::new("home", First, ctx),
        KeyBinding::new("end", Last, ctx),
        KeyBinding::new(all, SelectAll, ctx),
        KeyBinding::new(copy, CopySelection, ctx),
    ]);
}

struct Row {
    number: Option<u32>,
    kind: LineKind,
    source: SharedString,
    /// `source` with its tabs expanded.
    drawn: SharedString,
}

pub(super) struct DiffViewer {
    path: SharedString,
    rows: Rc<Vec<Row>>,
    /// The rows a MultiEdit's later edits start at.
    breaks: Rc<Vec<usize>>,
    spans: Rc<Vec<Spans>>,
    gutter: Pixels,
    list: ListState,
    focus: FocusHandle,
    keyed: selection::Keyed,
    /// gpui-base's selection instead of ours, for the parity test.
    #[cfg(test)]
    reference: Option<Rc<super::diff_viewer_reference::Reference>>,
    geometry: Rc<RefCell<Geometry>>,
    _colors: Task<()>,
}

#[cfg(test)]
thread_local! {
    static BYTES_PARSED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many bytes of code viewers have handed to the syntax parser on this thread (gpui tests run background jobs on
/// the test's own thread).
#[cfg(test)]
pub(super) fn bytes_parsed() -> usize {
    BYTES_PARSED.with(|n| n.get())
}

/// Each edit's spans, parsed on its own: a comment one edit leaves open doesn't color the next.
/// `lines`: each line's kind, its drawn text and its length as written.
fn colors(
    lines: &[(LineKind, SharedString, usize)],
    breaks: &[usize],
    language: &str,
) -> Vec<Spans> {
    let ends = breaks.iter().copied().chain([lines.len()]);
    let mut start = 0;
    let mut out = Vec::with_capacity(lines.len());
    for end in ends {
        let edit = lines[start..end].iter().map(|(kind, text, written)| {
            let parsed = if *written > MAX_PARSED_LINE { "" } else { text };
            (*kind, parsed)
        });
        #[cfg(test)]
        BYTES_PARSED.with(|n| n.set(n.get() + edit.clone().map(|l| l.1.len()).sum::<usize>()));
        out.extend(diff_view::spans(edit, language));
        start = end;
    }
    out
}

/// The code between two keys, as written (tabs, no numbers or signs), from every row, drawn or not.
fn text_between(rows: &[Row], keys: (u64, u64)) -> String {
    let parts: Vec<&str> = lines_between(keys)
        .filter_map(|ix| {
            let row = rows.get(ix)?;
            let drawn = selected_on(ix, row.drawn.len(), keys)?;
            let source = source_byte(&row.source, drawn.start)..source_byte(&row.source, drawn.end);
            row.source.get(source)
        })
        .collect();
    parts.join("\n")
}

/// The key at the end of the last row.
fn last_key(rows: &[Row]) -> Option<u64> {
    let last = rows.len().checked_sub(1)?;
    Some(key(last, rows[last].drawn.len()))
}

impl DiffViewer {
    /// `breaks`: ascending indexes into `lines` where a MultiEdit's later edits start.
    pub(super) fn new(
        path: &str,
        lines: Vec<Line>,
        breaks: Vec<usize>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::build(path, lines, breaks, false, cx)
    }

    /// The viewer on gpui-base's selection, as before 8g-2: the parity test's reference.
    #[cfg(test)]
    pub(super) fn reference_engine(
        path: &str,
        lines: Vec<Line>,
        breaks: Vec<usize>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::build(path, lines, breaks, true, cx)
    }

    fn build(
        path: &str,
        lines: Vec<Line>,
        breaks: Vec<usize>,
        reference: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let rows: Rc<Vec<Row>> = Rc::new(
            lines
                .into_iter()
                .map(|(old, new, kind, text)| Row {
                    number: new.or(old),
                    kind,
                    drawn: expand_tabs(&text).into(),
                    source: text.into(),
                })
                .collect(),
        );
        let widest = rows.iter().filter_map(|r| r.number).max().unwrap_or(1);
        let focus = cx.focus_handle().tab_stop(true);
        let geometry = Rc::new(RefCell::new(Geometry::default()));
        let (resolve, copied) = (geometry.clone(), rows.clone());
        let keyed = selection::Keyed {
            resolve: Rc::new(move |at| resolve.borrow().key_at_window(at)),
            copy: Rc::new(move |keys, _| text_between(&copied, keys)),
        };
        #[cfg(test)]
        let reference = reference.then(|| {
            let last = last_key(&rows);
            super::diff_viewer_reference::Reference::new(
                geometry.clone(),
                keyed.clone(),
                last,
                focus.clone(),
                cx,
            )
        });
        #[cfg(not(test))]
        let _ = reference;
        let parse: Vec<_> = rows
            .iter()
            .map(|r| (r.kind, r.drawn.clone(), r.source.len()))
            .collect();
        let language = syntax::language(std::path::Path::new(path));
        let edits = breaks.clone();
        let parsed = cx.background_spawn(async move { colors(&parse, &edits, &language) });
        let colors = cx.spawn(async move |this, cx| {
            let spans = parsed.await;
            let _ = this.update(cx, |this, cx| {
                this.spans = Rc::new(spans);
                cx.notify();
            });
        });
        Self {
            path: path.to_owned().into(),
            spans: Rc::new(vec![Spans::new(); rows.len()]),
            gutter: diff_view::gutter_width(widest),
            list: ListState::new(rows.len(), ListAlignment::Top, OVERDRAW),
            rows,
            breaks: Rc::new(breaks),
            focus,
            keyed,
            #[cfg(test)]
            reference,
            geometry,
            _colors: colors,
        }
    }

    fn scroll(&self, by: Pixels, cx: &mut Context<Self>) {
        self.list.scroll_by(by);
        cx.notify();
    }

    /// A page less two rows, so the last row fully in view (under one that may be cut) stays in view.
    fn page(&self) -> Pixels {
        (self.list.viewport_bounds().size.height - px(2. * ROW_H)).max(px(ROW_H))
    }

    /// The selection's two keys in reading order.
    fn keys(&self, window: &Window, cx: &App) -> Option<(u64, u64)> {
        #[cfg(test)]
        if let Some(reference) = &self.reference {
            return reference.keys(cx);
        }
        selection::keys_of(self.geometry.borrow().item.as_ref()?, window, cx)
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(test)]
        if let Some(reference) = &self.reference {
            reference.select_all(window, cx);
            return cx.notify();
        }
        let item = self.geometry.borrow().item.clone();
        if let Some((item, last)) = item.zip(last_key(&self.rows)) {
            selection::select_keys(&item, (0, last), window, cx);
        }
        cx.notify();
    }

    /// Our own, as the window root's copy trims the text and with it a first line's indent.
    fn copy(&mut self, _: &CopySelection, window: &mut Window, cx: &mut Context<Self>) {
        let text = self
            .keys(window, cx)
            .map(|keys| (self.keyed.copy)(keys, cx))
            .unwrap_or_default();
        if text.is_empty() {
            cx.propagate();
        } else {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }
}

impl Focusable for DiffViewer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for DiffViewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = Frame {
            rows: self.rows.clone(),
            breaks: self.breaks.clone(),
            spans: self.spans.clone(),
            selected: self.keys(window, cx),
            gutter: self.gutter,
            geometry: self.geometry.clone(),
        };
        let drawn_rows = list(self.list.clone(), move |ix, _, cx| frame.row(ix, cx)).size_full();
        let theme = cx.theme();
        div()
            .id("diff-viewer")
            .relative()
            .size_full()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .font_family(theme.mono_font_family.clone())
            .text_size(theme.mono_font_size)
            .role(accesskit::Role::Document)
            .aria_label(format!("Diff for {}", self.path))
            .map(gpui_base::TestSupportExt::test_support)
            .track_focus(&self.focus)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(|this, _: &ScrollUp, _, cx| this.scroll(px(-2. * ROW_H), cx)))
            .on_action(cx.listener(|this, _: &ScrollDown, _, cx| this.scroll(px(2. * ROW_H), cx)))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| {
                this.geometry.borrow_mut().pending_up += this.page();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| this.scroll(this.page(), cx)))
            .on_action(cx.listener(|this, _: &First, _, cx| {
                this.geometry.borrow_mut().pending_up = px(0.);
                this.list.scroll_to(ListOffset::default());
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Last, _, cx| {
                this.geometry.borrow_mut().pending_up = px(0.);
                this.list.scroll_to_end();
                cx.notify();
            }))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::copy))
            .child(Layer {
                child: drawn_rows.into_any_element(),
                list: self.list.clone(),
                row_height: px(ROW_H),
                keyed: self.keyed.clone(),
                #[cfg(test)]
                reference: self.reference.clone(),
                geometry: self.geometry.clone(),
                view: cx.entity_id(),
                hitbox: None,
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(Scrollbar::vertical(&self.list).viewport_from_layout()),
            )
    }
}

/// What one frame's rows are built from.
struct Frame {
    rows: Rc<Vec<Row>>,
    breaks: Rc<Vec<usize>>,
    spans: Rc<Vec<Spans>>,
    selected: Option<(u64, u64)>,
    gutter: Pixels,
    geometry: Rc<RefCell<Geometry>>,
}

impl Frame {
    fn row(&self, ix: usize, cx: &App) -> AnyElement {
        #[cfg(test)]
        diff_view::VIEWER_ROWS_BUILT.with(|n| n.set(n.get() + 1));
        let theme = cx.theme();
        let row = &self.rows[ix];
        let syntax: Vec<_> = diff_view::syntax_runs(&self.spans[ix], theme).collect();
        #[cfg(test)]
        self.geometry.borrow_mut().colored.insert(ix, syntax.len());
        let selected = self
            .selected
            .and_then(|keys| selected_on(ix, row.drawn.len(), keys))
            .map(|range| {
                let style = HighlightStyle {
                    background_color: Some(theme.selection),
                    ..Default::default()
                };
                (range, style)
            });
        let code = Code {
            line: ix,
            text: row.drawn.clone(),
            styled: StyledText::new(row.drawn.clone())
                .with_highlights(combine_highlights(syntax, selected)),
            geometry: self.geometry.clone(),
        };
        let number = row.number.unwrap_or_default();
        let what = match row.kind {
            LineKind::Context => format!("Line {number}"),
            LineKind::Added => format!("Added line {number}"),
            LineKind::Removed => format!("Removed line {number}"),
        };
        v_flex()
            .w_full()
            .when(self.breaks.binary_search(&ix).is_ok(), |d| {
                d.child(
                    diff_view::break_line(theme)
                        .debug_selector(move || format!("diff-viewer-break-{ix}")),
                )
            })
            .child(
                diff_view::row_frame(row.number, row.kind, self.gutter, theme)
                    .id(("diff-viewer-row", ix))
                    .role(accesskit::Role::Label)
                    .aria_label(row.source.clone())
                    .aria_description(what)
                    .map(gpui_base::TestSupportExt::test_support)
                    .child(
                        div()
                            .debug_selector(move || format!("diff-viewer-code-{ix}"))
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .min_h(px(ROW_H))
                            .text_color(theme.foreground)
                            .whitespace_normal()
                            .child(
                                div()
                                    .debug_selector(move || format!("diff-viewer-text-{ix}"))
                                    .min_w_0()
                                    .child(code),
                            ),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
impl DiffViewer {
    pub(super) fn list(&self) -> &ListState {
        &self.list
    }

    pub(super) fn drawn_text(&self, ix: usize) -> String {
        self.rows[ix].drawn.to_string()
    }

    pub(super) fn span_names(&self, ix: usize) -> Vec<&'static str> {
        self.spans[ix].iter().map(|s| s.1).collect()
    }

    /// How many syntax-colored runs each line was last drawn with.
    pub(super) fn painted_syntax_runs(&self) -> Vec<usize> {
        self.geometry.borrow().colored.values().copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parse_limit_counts_the_line_itself_up_to_1000_bytes() {
        let line = |n: usize, tabs: usize| {
            let text = "\t".repeat(tabs) + &"x".repeat(n - tabs);
            (LineKind::Added, SharedString::from(expand_tabs(&text)), n)
        };
        let before = bytes_parsed();
        // 1,000 bytes with 100 tabs draws as 1,300: still parsed. 1,001 bytes: not.
        colors(&[line(1_000, 100), line(1_001, 0)], &[], "rs");
        assert_eq!(bytes_parsed() - before, 1_300);
    }
}
