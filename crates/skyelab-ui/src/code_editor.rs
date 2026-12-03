//! SkyeLab's code editor: a [`TextInput`] in code mode ([`TextInput::code_editor`]) drawn by [`CodeEditor`]. It keeps
//! the text as typed (CRLF too), wraps rows softly, draws a gutter of line numbers, syntax colors, indent guides and
//! find matches, and builds only the rows around the view (`code_element`, `code_layout`), so a 2 MiB file stays
//! fast. Its own keys are in `code_keys`.

use super::ActiveTheme as _;
use super::ScrollbarHandle as _;
use super::code_layout::LineMap;
use super::code_syntax::Syntax;
use super::text_area::Area;
use super::{Size, TextInput};
use gpui::{
    App, Context, Entity, Font, IntoElement, ParentElement as _, Pixels, Point, RenderOnce,
    ScrollDelta, ScrollEvent, SharedString, Styled as _, TouchPhase, Window, div, px, relative,
};
use std::ops::Range;

/// How long a line opened from a link stays highlighted.
const LINE_FLASH: std::time::Duration = std::time::Duration::from_millis(1500);

/// What code mode adds to a text input.
#[derive(Default)]
pub(super) struct Code {
    pub map: LineMap,
    pub syntax: Syntax,
    pub folds: super::code_fold::Folds,
    pub search: Search,
    /// The font and size the line map's widths were measured in, and its ASCII advances.
    pub font: Option<(Font, Pixels)>,
    pub ascii: Option<super::code_element::Ascii>,
    /// The lines the last frame built, the rows Up and Down reach by x (those in view and one more), and the first
    /// byte in view.
    pub drawn: Range<usize>,
    pub visible: Range<usize>,
    pub view_start: usize,
    /// A place to bring into view on the next frame (a find step).
    pub reveal: Option<usize>,
    /// A place to show a third of the way down on the next frame (a link's line, #251).
    pub jump: Option<usize>,
    /// The line [`TextInput::jump_to_line`] highlights, until its task clears it.
    pub flash: Option<(usize, gpui::Task<()>)>,
    pub overscroll: super::overscroll::Overscroll,
    /// Where an Alt press started a column block: its offset and the columns past its line's end.
    pub column: Option<(usize, usize)>,
    /// The pointer the last frame chose.
    #[cfg(test)]
    pub pointer: gpui::CursorStyle,
    /// Each selection's painted fill box in the last frame.
    #[cfg(test)]
    pub fills: Vec<gpui::Bounds<gpui::Pixels>>,
    /// The flashed line's band and color in the last frame.
    #[cfg(test)]
    pub flash_band: Option<(gpui::Bounds<gpui::Pixels>, gpui::Hsla)>,
}

/// The find matches: ASCII case folded, as the old kit's matcher.
#[derive(Default)]
pub(super) struct Search {
    active: bool,
    query: String,
    matches: Vec<Range<usize>>,
    pub current: usize,
    version: Option<u64>,
}

impl Search {
    pub fn matches(&self) -> &[Range<usize>] {
        if self.active { &self.matches } else { &[] }
    }

    /// Finds the query again when the text changed; the current match goes back to the first, as theirs.
    // shortcut: ASCII case folding only, as the old kit's matcher (the thread's find folds all of Unicode); fold
    // Unicode here if non-ASCII code needs it.
    fn sync(&mut self, text: &str, version: u64) {
        if !self.active || self.version == Some(version) {
            return;
        }
        self.version = Some(version);
        self.current = 0;
        self.matches.clear();
        if self.query.is_empty() {
            return;
        }
        let (hay, needle) = (text.to_ascii_lowercase(), self.query.to_ascii_lowercase());
        self.matches = hay
            .match_indices(&needle)
            .map(|(i, m)| i..i + m.len())
            .collect();
    }
}

impl TextInput {
    /// Makes it a code editor: draw it with [`CodeEditor`].
    pub fn code_editor(mut self) -> Self {
        self.area = Some(Area::new(1, usize::MAX));
        self.code = Some(Box::default());
        self
    }

    pub(super) fn is_code(&self) -> bool {
        self.code.is_some()
    }

    /// The language to color, as `ui::syntax::language` names it (`rs`, `py`); empty for none.
    pub fn set_language(&mut self, language: &str, cx: &mut Context<Self>) {
        if let Some(code) = self.code.as_mut() {
            code.syntax.set_language(language);
            cx.notify();
        }
    }

    /// The caret's line, from 0.
    pub fn cursor_line(&self) -> usize {
        let head = self.buffer.head();
        self.buffer.text().as_bytes()[..head]
            .iter()
            .filter(|&&b| b == b'\n')
            .count()
    }

    /// The text as it is, without a copy.
    pub fn text(&self) -> &str {
        self.buffer.text()
    }

    /// The caret's line and its column in characters, from 0.
    pub fn cursor_position(&self) -> (usize, usize) {
        let (text, head) = (self.buffer.text(), self.buffer.head());
        let start = text[..head].rfind('\n').map_or(0, |i| i + 1);
        (self.cursor_line(), text[start..head].chars().count())
    }

    /// The caret to `column` characters into `line` (both from 0, held to the line's end and the last line), brought
    /// into view.
    pub fn set_cursor_position(
        &mut self,
        line: usize,
        column: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.offset_at(line, column);
        self.buffer.move_to(at);
        self.moved(window, cx);
    }

    /// The byte offset `column` characters into `line`, both held to the text.
    fn offset_at(&self, line: usize, column: usize) -> usize {
        let text = self.buffer.text();
        let start = super::code_layout::nth_line_start(text, line)
            .unwrap_or_else(|| text.rfind('\n').map_or(0, |i| i + 1));
        let line_text = super::code_layout::line_at(text, start);
        start
            + line_text
                .char_indices()
                .nth(column)
                .map_or(line_text.len(), |(i, _)| i)
    }

    /// Replaces the text as [`TextInput::set_value`] does, for a file that changed on disk with nothing edited here:
    /// the caret keeps its line and column (held to the new text) and the view stays where it was.
    pub fn reload_value(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (line, column) = self.cursor_position();
        let y = self.area.as_ref().map(|a| a.scroll.y());
        self.set_value(value, window, cx);
        let at = self.offset_at(line, column);
        self.buffer.move_to(at);
        if let (Some(area), Some(y)) = (self.area.as_ref(), y) {
            area.scroll.set_y(y);
        }
        self.revealed = Some((self.buffer.anchor(), self.buffer.head()));
    }

    /// The caret to the start of `line` (from 0, held to the last), brought into view.
    pub fn set_cursor_line(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.set_cursor_position(line, 0, window, cx);
    }

    /// The caret to the start of `line` (from 0, held to the last), shown about a third of the way down, as an
    /// editor opens a link's line, and highlighted for [`LINE_FLASH`] (#251).
    pub fn jump_to_line(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        // Open a fold hiding the line, or the highlight lands on its header.
        let text = self.buffer.text();
        let line_of = |b: usize| text[..b.min(text.len())].matches('\n').count();
        if let Some(code) = self.code.as_mut() {
            code.folds
                .folded
                .retain(|f| !(line_of(f.start) < line && line <= line_of(f.end)));
        }
        self.set_cursor_line(line, window, cx);
        let (at, line) = (self.buffer.head(), self.cursor_line());
        let clear = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LINE_FLASH).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(code) = this.code.as_mut() {
                    code.flash = None;
                }
                cx.notify();
            });
        });
        if let Some(code) = self.code.as_mut() {
            (code.jump, code.flash) = (Some(at), Some((line, clear)));
        }
        cx.notify();
    }

    /// The flashed line's band and color as the last frame drew it.
    #[cfg(test)]
    pub(super) fn flash_band(&self) -> Option<(gpui::Bounds<gpui::Pixels>, gpui::Hsla)> {
        self.code.as_ref()?.flash_band
    }

    /// The line [`Self::jump_to_line`] highlights now, if any.
    pub fn flashed_line(&self) -> Option<usize> {
        self.code.as_ref()?.flash.as_ref().map(|(line, _)| *line)
    }

    /// Finds `query` and highlights every match; the current one is the first that ends in view or after it.
    pub fn set_search(&mut self, query: &str, cx: &mut Context<Self>) {
        let version = self.buffer.version();
        let Some(code) = self.code.as_mut() else {
            return;
        };
        let s = &mut code.search;
        let changed = !s.active || s.query != query;
        (s.active, s.query, s.version) = (true, query.to_owned(), None);
        s.sync(self.buffer.text(), version);
        if changed {
            let start = code.view_start;
            let s = &mut code.search;
            s.current = (s.matches.iter().position(|m| m.end >= start))
                .unwrap_or(s.matches.len().saturating_sub(1));
        }
        code.reveal = code
            .search
            .matches
            .get(code.search.current)
            .map(|m| m.start);
        cx.notify();
    }

    /// The next (or previous) match becomes current, wrapping around, and comes into view.
    pub fn search_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let version = self.buffer.version();
        let Some(code) = self.code.as_mut() else {
            return;
        };
        let s = &mut code.search;
        s.sync(self.buffer.text(), version);
        let n = s.matches.len();
        if n == 0 {
            return;
        }
        s.current = match forward {
            true if s.current + 1 < n => s.current + 1,
            true => 0,
            false if s.current == 0 => n - 1,
            false => s.current - 1,
        };
        let m = &s.matches[s.current];
        code.reveal = Some(if forward { m.end } else { m.start });
        cx.notify();
    }

    pub fn search_matches(&self) -> &[Range<usize>] {
        self.code.as_ref().map_or(&[], |c| c.search.matches())
    }

    pub fn search_current(&self) -> Option<usize> {
        let code = self.code.as_ref()?;
        (!code.search.matches().is_empty()).then_some(code.search.current)
    }

    pub fn clear_search(&mut self, cx: &mut Context<Self>) {
        if let Some(code) = self.code.as_mut() {
            code.search = Search::default();
            cx.notify();
        }
    }

    /// The wheel over a code editor, as the old kit's `on_scroll_wheel`: a trackpad past an end stretches the text
    /// (drawn, the scroll stays held), a wheel only scrolls, and text with room to scroll keeps the event.
    pub(super) fn code_wheel(
        &mut self,
        event: &ScrollEvent,
        delta: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let (Some(area), Some(code)) = (self.area.as_ref(), self.code.as_mut()) else {
            return;
        };
        let scroll = area.scroll.clone();
        let (now, extent) = (
            cx.background_executor().now(),
            scroll.viewport_bounds().size.height,
        );
        let (before, overflows) = (scroll.y(), scroll.overflows());
        let precise = matches!(event.delta, ScrollDelta::Pixels(_));
        let mut changed = false;
        // A stretch only where the old kit's bounces (macOS, `ScrollBounce::enabled_by_default`).
        let still = !super::scroll_bounce::BOUNCES || cx.reduce_motion();
        if !precise || still || !overflows {
            changed = code.overscroll.offset() != 0.;
            code.overscroll.reset();
        }
        if precise && !still && delta.y.abs() >= delta.x.abs() && overflows {
            changed |= code.overscroll.packet(
                f32::from(delta.y),
                event.touch_phase,
                f32::from(extent),
                now,
                |dy| {
                    let at = scroll.y();
                    scroll.set_y(at - px(dy));
                    f32::from(at - scroll.y())
                },
            );
        } else {
            code.overscroll.touch_phase(event.touch_phase, now);
            if matches!(event.touch_phase, TouchPhase::Ended | TouchPhase::Cancelled)
                && code.overscroll.offset() != 0.
            {
                code.overscroll
                    .packet(0., event.touch_phase, f32::from(extent), now, |_| 0.);
                changed = true;
            }
            scroll.set_y(before - delta.y);
        }
        if scroll.y() != before || overflows {
            cx.stop_propagation();
        }
        if changed || scroll.y() != before {
            cx.notify();
        }
    }

    /// The row `offset` is on in a code editor's whole line map (the later row at a soft wrap).
    pub(super) fn code_row(&self, offset: usize) -> Option<usize> {
        Some(self.code.as_ref()?.map.row_of(offset))
    }

    /// The start of the line row `row` is on.
    pub(super) fn code_row_line_start(&self, row: usize) -> Option<usize> {
        let map = &self.code.as_ref()?.map;
        Some(map.line_start(map.line_of_row(row).0))
    }

    /// The start of the line row `row` is on, when that row was outside the last frame's view.
    pub(super) fn code_row_off_view(&self, row: usize) -> Option<usize> {
        let visible = &self.code.as_ref()?.visible;
        (!visible.contains(&row))
            .then(|| self.code_row_line_start(row))
            .flatten()
    }

    /// Before each frame: the colors and the matches follow the text.
    pub(super) fn sync_code(&mut self, cx: &mut Context<Self>) {
        let Some(mut code) = self.code.take() else {
            return;
        };
        code.syntax.sync(&self.buffer, cx);
        code.folds.sync(
            &self.buffer,
            &code.syntax.candidates,
            code.syntax.generation,
        );
        code.search.sync(self.buffer.text(), self.buffer.version());
        self.code = Some(code);
    }

    /// A point above the rows in view lands on the first one's line start, below them on the last one's line end,
    /// as in the old kit's `resolve_mouse_position` (its laid-out lines are those in view and one more).
    pub(super) fn code_hit_outside(
        &self,
        lines: &super::text_area::Lines,
        at: gpui::Point<Pixels>,
    ) -> Option<(usize, bool)> {
        let code = self.code.as_ref()?;
        let rows = code.visible.start..code.visible.end.min(code.map.total_rows());
        if rows.is_empty() || self.buffer.text().is_empty() {
            return None;
        }
        if at.y < lines.top(rows.start) {
            let line = code.map.line_of_row(rows.start).0;
            return Some((code.map.line_start(line), false));
        }
        if at.y >= lines.top(rows.end) {
            let line = code.map.line_of_row(rows.end - 1).0;
            let start = code.map.line_start(line);
            let end = start + super::code_layout::line_at(self.buffer.text(), start).len();
            return Some((end, false));
        }
        None
    }

    /// One character back from `at`; in a code editor, out of a fold to the end of its first line, as the old kit's
    /// `previous_boundary` steps.
    pub(super) fn prev_char(&self, at: usize) -> usize {
        let to = self.buffer.prev_grapheme(at);
        self.out_of_fold(to, true)
    }

    /// One character on from `at`; in a code editor, out of a fold to the start of its last line.
    pub(super) fn next_char(&self, at: usize) -> usize {
        let to = self.buffer.next_grapheme(at);
        self.out_of_fold(to, false)
    }

    fn out_of_fold(&self, at: usize, back: bool) -> usize {
        let Some(code) = self.code.as_ref().filter(|_| self.code_hidden(at)) else {
            return at;
        };
        let map = &code.map;
        let line = map.line_of(at);
        let fold = code.folds.folded.iter().find(|f| {
            let (s, e) = (map.line_of(f.start), map.line_of(f.end));
            s < line && line < e
        });
        match fold {
            Some(f) if back => {
                f.start + super::code_layout::line_at(self.buffer.text(), f.start).len()
            }
            Some(f) => map.line_start(map.line_of(f.end)),
            None => at,
        }
    }

    /// Whether byte `offset` is on a line a fold hides; never between an edit and the next frame, whose line map
    /// is of the text before it.
    pub(super) fn code_hidden(&self, offset: usize) -> bool {
        self.code.as_ref().is_some_and(|c| {
            c.map.is_current(&self.buffer) && c.map.is_hidden(c.map.line_of(offset))
        })
    }

    /// The fold that starts on `line` (from 0), if the text offers one there.
    fn fold_at(&self, line: usize) -> Option<super::code_fold::Fold> {
        let code = self.code.as_ref()?;
        let start = super::code_layout::nth_line_start(self.buffer.text(), line)?;
        code.syntax
            .candidates
            .iter()
            .find(|f| f.start == start)
            .copied()
    }

    /// Folds or unfolds the block that starts on `line` (from 0); nothing when none starts there.
    pub fn toggle_fold(&mut self, line: usize, cx: &mut Context<Self>) {
        self.sync_code(cx);
        let Some(fold) = self.fold_at(line) else {
            return;
        };
        if let Some(code) = self.code.as_mut() {
            code.folds.toggle(fold);
            cx.notify();
        }
    }

    /// The lines the last frame built.
    #[cfg(test)]
    pub fn drawn_lines(&self) -> Range<usize> {
        self.code.as_ref().map_or(0..0, |c| c.drawn.clone())
    }

    /// The highlight names line `line` is drawn with, by byte range of the line.
    #[cfg(any(test, feature = "test-support"))]
    pub fn painted_spans(&self, line: usize) -> Vec<(Range<usize>, &'static str)> {
        let text = self.buffer.text();
        let start = super::code_layout::nth_line_start(text, line).unwrap_or(text.len());
        let end = start + super::code_layout::line_at(text, start).len();
        self.code
            .as_ref()
            .map_or_else(Vec::new, |c| c.syntax.spans_in(start..end))
    }
}

/// Draws a code-mode [`TextInput`]: the theme's code font and size, rows 1.5 times its size, filling its parent.
#[derive(IntoElement)]
pub struct CodeEditor {
    state: Entity<TextInput>,
    read_only: bool,
    label: Option<SharedString>,
}

impl CodeEditor {
    pub fn new(state: &Entity<TextInput>) -> Self {
        Self {
            state: state.clone(),
            read_only: false,
            label: None,
        }
    }

    /// Refuses the user's, the platform's and accessibility edits; the caret, selection and copy stay.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl RenderOnce for CodeEditor {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        debug_assert!(
            self.state.read(cx).is_code(),
            "CodeEditor draws a code_editor() input"
        );
        self.state.update(cx, |state, _| {
            state.frame.label = self.label;
            state.frame.read_only = self.read_only;
            state.frame.size = Size::Md;
        });
        let theme = cx.theme();
        div()
            .size_full()
            .font_family(theme.mono_font_family.clone())
            .text_size(theme.mono_font_size)
            .line_height(relative(1.5))
            .text_color(theme.foreground)
            .child(self.state)
    }
}
