//! The text input under the pointer: click, drag, double and triple click, the wheel, and the right-click menu.

use super::menu::POPUP_PRIORITY;
use super::text_input::{Menu, TextInput, TextInputEvent};
use super::text_input_keys::{Copy, Cut, Paste, SelectAll};
use super::{PopupMenu, PopupMenuItem};
use gpui::{
    App, Context, DismissEvent, Focusable as _, Global, IntoElement, MouseButton, MouseDownEvent,
    Pixels, Point, ScrollEvent, WeakEntity, Window, anchored, deferred, div, prelude::*, px,
};

/// The field menu opened last. It hangs outside the card or picker its field sits in.
struct OpenMenu(WeakEntity<PopupMenu>);
impl Global for OpenMenu {}

/// Whether `at` is on a field's open right-click menu: not a press outside the surface that holds the field.
pub fn on_field_menu(at: Point<Pixels>, cx: &App) -> bool {
    cx.try_global::<OpenMenu>()
        .and_then(|open| open.0.upgrade())
        .is_some_and(|menu| menu.read(cx).chain_contains(at, cx))
}

impl TextInput {
    /// The offset under `at`, and whether it is the end of a soft-wrapped row (where the caret then stays).
    fn hit(&self, at: Point<Pixels>) -> (usize, bool) {
        if let Some(area) = &self.area {
            return match area
                .lines
                .as_ref()
                .filter(|l| l.version == self.buffer.version())
            {
                Some(lines) => {
                    if let Some(hit) = self.code_hit_outside(lines, at) {
                        return hit;
                    }
                    let (offset, line_end) = lines.offset_at(at);
                    (self.buffer.snap(offset), line_end)
                }
                None => (self.buffer.head(), false),
            };
        }
        (self.layout_offset_at(at), false)
    }

    fn layout_offset_at(&self, at: Point<Pixels>) -> usize {
        let Some(layout) = self.layout.as_ref() else {
            return 0;
        };
        if layout.text != self.buffer.text() {
            return self.buffer.head();
        }
        self.buffer.snap(layout.offset_at(at.x))
    }

    pub(super) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window, cx);
        // The window's own text selection (the timeline's) must not start a drag from here.
        gpui_base::GlobalState::suppress_text_selection(cx);
        let (at, line_end) = self.hit(event.position);
        if event.button == MouseButton::Right {
            if !self.buffer.range().contains(&at) {
                self.buffer.move_to(at);
            }
            self.moved(window, cx);
            // GPUI focuses the pressed element after this, which would take the focus back from the menu.
            window.prevent_default();
            return self.open_menu(event.position, window, cx);
        }
        self.start_blink(cx);
        self.selecting = true;
        self.word = None;
        if self.cursor_press(event, at, window, cx) {
            return self.keep_line_end(line_end);
        }
        let chip = (!event.modifiers.shift && event.click_count < 3)
            .then(|| self.area.as_ref()?.lines.as_ref()?.token_at(event.position))
            .flatten();
        if let Some(chip) = chip {
            // A press on a token selects it whole, as gpui-base's did.
            self.buffer.select(chip.start, chip.end);
            self.word = Some(chip);
            return self.moved(window, cx);
        }
        match event.click_count {
            3.. => {
                let (start, end) = (self.line_start(at), self.line_end(at));
                self.buffer.select(start, end);
            }
            2 => {
                let word = self.buffer.word_at(at);
                self.buffer.select(word.start, word.end);
                self.word = Some(word);
            }
            // Shift extends the primary and keeps a code editor's other cursors, unmerged, as gpui-base's.
            _ if event.modifiers.shift => self.select_to_keeping_extras(at),
            _ => self.buffer.move_to(at),
        }
        self.moved(window, cx);
        self.keep_line_end(line_end && event.click_count < 2);
    }

    fn select_to_keeping_extras(&mut self, at: usize) {
        let extras = self.buffer.take_extras();
        self.buffer.select_to(at);
        self.buffer.set_extras(extras);
    }

    pub(super) fn keep_line_end(&mut self, line_end: bool) {
        if let Some(area) = self.area.as_mut() {
            area.line_end = line_end;
        }
    }

    /// The pointer moved with the button down, anywhere in the window.
    pub(super) fn drag_to(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let point = at;
        let (at, line_end) = self.hit(at);
        if self.column_drag(point, at) {
            return self.moved(window, cx);
        }
        match self.word.clone() {
            Some(word) if at < word.start => {
                self.buffer.select(word.end, self.buffer.word_at(at).start);
            }
            Some(word) => {
                let to = self.buffer.word_at(at).end.max(word.end);
                self.buffer
                    .select(word.start, if at <= word.end { word.end } else { to });
            }
            None => self.select_to_keeping_extras(at),
        }
        self.moved(window, cx);
        self.keep_line_end(line_end && self.word.is_none());
    }

    pub(super) fn wheel(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A code editor's rows aren't the window's line height: a wheel line is one of its rows.
        let code_rows = (self.is_code())
            .then(|| self.area.as_ref()?.lines.as_ref().map(|l| l.line_height))
            .flatten();
        let delta = event
            .delta
            .pixel_delta(code_rows.unwrap_or_else(|| window.line_height()));
        if let Some(area) = &self.area {
            // A scroll that moves nothing here is the page's.
            if area.scroll.set_y(area.scroll.y() - delta.y) {
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        let Some(layout) = self.layout.as_ref() else {
            return;
        };
        let x = layout.clamp_scroll(self.scroll_x + delta.x);
        // A scroll that moves nothing here is the page's.
        if x != self.scroll_x {
            self.scroll_x = x;
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn open_menu(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.focus.clone();
        let (selected, editable) = (self.has_selection(), self.is_editable());
        let clipboard = cx.read_from_clipboard();
        // A paste hook may take what isn't text (an image, files).
        let can_paste = editable
            && clipboard.is_some_and(|c| match &self.frame.paste_hook {
                Some(_) => !c.entries().is_empty(),
                None => c.text().is_some_and(|t| !t.is_empty()),
            });
        let menu = PopupMenu::build(window, cx, move |menu, _, _| {
            let item = |label: &'static str, action: Box<dyn gpui::Action>, on: bool| {
                PopupMenuItem::new(label).action(action).disabled(!on)
            };
            menu.action_context(focus)
                .item(item("Cut", Box::new(Cut), selected && editable))
                .item(item("Copy", Box::new(Copy), selected))
                .item(item("Paste", Box::new(Paste), can_paste))
                .separator()
                .item(item("Select All", Box::new(SelectAll), true))
        });
        menu.focus_handle(cx).focus(window, cx);
        cx.set_global(OpenMenu(menu.downgrade()));
        let _dismiss = cx.subscribe_in(&menu, window, |this, _, _: &DismissEvent, window, cx| {
            this.menu = None;
            cx.notify();
            // The focus went on to something else: the blur held while the menu was open happened after all.
            cx.defer_in(window, |this, window, cx| {
                if !this.focus.is_focused(window) && std::mem::take(&mut this.blur_held) {
                    cx.emit(TextInputEvent::Blur);
                }
            });
        });
        self.menu = Some(Menu { at, menu, _dismiss });
        cx.notify();
    }

    pub(super) fn render_menu(&self) -> Option<impl IntoElement + use<>> {
        let Menu { at, menu, .. } = self.menu.as_ref()?;
        Some(
            deferred(
                anchored()
                    .position(*at)
                    .snap_to_window_with_margin(px(8.))
                    .child(div().occlude().child(menu.clone())),
            )
            .with_priority(POPUP_PRIORITY),
        )
    }
}
