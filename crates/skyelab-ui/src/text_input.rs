//! SkyeLab's single-line text editing: the [`TextInput`] entity holds the text, the selection and the undo history,
//! takes keys (`text_input_keys`), the mouse (`text_input_mouse`) and the platform's input method
//! (`text_input_handler`), and draws itself (`text_input_element`). [`super::TextField`] puts the chrome around it.

use super::text_area::Area;
use super::text_area_element::TextAreaElement;
use super::text_edit::{
    Buffer, Intent, MAX_CODE_INSERT, clip_to, fit, fit_lines, line_breaks, one_line,
};
use super::text_input_blink::Blink;
use super::text_input_element::{Layout, TextElement};
use super::{PopupMenu, Size, text_input_a11y, text_input_keys};
use crate::TestSupportExt as _;
use gpui::{
    AccessibleAction, App, Bounds, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, Point, Render,
    Role, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Subscription,
    Window, accesskit, div, prelude::*, px,
};
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextInputEvent {
    /// The user (or an accessibility client) edited the text; never sent for [`TextInput::set_value`].
    Change,
    /// `secondary` is ⌘ on macOS, Ctrl elsewhere.
    PressEnter {
        secondary: bool,
        shift: bool,
    },
    Focus,
    Blur,
}

/// What the element around the input ([`super::TextField`]) says about it, written each frame.
#[derive(Default)]
pub(super) struct Frame {
    pub label: Option<SharedString>,
    pub accessibility_id: Option<SharedString>,
    pub disabled: bool,
    /// Drawn inside a field's own fill and border ([`super::TextField`]'s field chrome), which its disabled ink sits on.
    pub framed: bool,
    pub read_only: bool,
    pub size: Size,
    pub paste_hook: Option<super::text_input_tokens::PasteHook>,
    pub token_renderer: Option<super::text_tokens::TokenRenderer>,
}

pub(super) struct Menu {
    pub at: Point<Pixels>,
    pub menu: Entity<PopupMenu>,
    pub _dismiss: Subscription,
}

pub struct TextInput {
    pub(super) buffer: Buffer,
    pub(super) focus: FocusHandle,
    pub(super) placeholder: SharedString,
    pub(super) frame: Frame,
    pub(super) blink: Blink,
    pub(super) layout: Option<Layout>,
    pub(super) scroll_x: Pixels,
    /// The (anchor, head) the view last followed, so a wheel scroll isn't pulled back; `None` to follow again.
    pub(super) revealed: Option<(usize, usize)>,
    /// The caret place the platform last heard, for the input method's window.
    pub(super) ime_anchor: Option<Bounds<Pixels>>,
    /// The text before the composition in progress began.
    pub(super) composing_from: Option<String>,
    pub(super) selecting: bool,
    /// The word a double click took: dragging on selects by words from it.
    pub(super) word: Option<Range<usize>>,
    pub(super) menu: Option<Menu>,
    /// The focus went to our own menu, which is not a blur.
    pub(super) blur_held: bool,
    /// Set for a multi-line input ([`Self::auto_grow`]).
    pub(super) area: Option<Area>,
    /// Set for a code editor ([`Self::code_editor`]).
    pub(super) code: Option<Box<super::code_editor::Code>>,
    /// Made in the window the input is drawn in ([`Self::rebind`] makes them again in another).
    pub(super) focus_hooks: [Subscription; 2],
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextInput {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let hooks = Self::focus_hooks(&focus, window, cx);
        Self {
            buffer: Buffer::default(),
            focus,
            placeholder: SharedString::default(),
            frame: Frame::default(),
            blink: Blink::default(),
            layout: None,
            scroll_x: px(0.),
            revealed: None,
            ime_anchor: None,
            composing_from: None,
            selecting: false,
            word: None,
            menu: None,
            blur_held: false,
            area: None,
            code: None,
            focus_hooks: hooks,
        }
    }

    /// The focus and blur subscriptions, made in `window`.
    pub(super) fn focus_hooks(
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [Subscription; 2] {
        let on_focus = cx.on_focus(focus, window, |this, _, cx| {
            this.start_blink(cx);
            if !std::mem::take(&mut this.blur_held) {
                cx.emit(TextInputEvent::Focus);
            }
        });
        let on_blur = cx.on_blur(focus, window, |this, window, cx| {
            this.selecting = false;
            this.end_composition(window, cx);
            this.stop_blink(cx);
            if this.menu.is_some() {
                this.blur_held = true;
            } else {
                cx.emit(TextInputEvent::Blur);
            }
            cx.notify();
        });
        [on_focus, on_blur]
    }

    /// Makes it a text area: line breaks, wrapping, between `min` and `max` rows tall, then scrolling.
    pub fn auto_grow(mut self, min: usize, max: usize) -> Self {
        self.area = Some(Area::new(min, max));
        self
    }

    /// A text area's plain Enter submits (emits `PressEnter`, adds no line); Shift-Enter still adds one.
    pub fn submit_on_enter(mut self, submit: bool) -> Self {
        self.set_submit(submit);
        self
    }

    pub fn set_submit_on_enter(&mut self, submit: bool, _: &mut Context<Self>) {
        self.set_submit(submit);
    }

    fn set_submit(&mut self, submit: bool) {
        debug_assert!(
            self.area.is_some(),
            "submit_on_enter is for text areas: call auto_grow first"
        );
        if let Some(area) = self.area.as_mut() {
            area.submit_on_enter = submit;
        }
    }

    pub(super) fn is_multi_line(&self) -> bool {
        self.area.is_some()
    }

    /// A text area's (min, max) rows.
    #[cfg(any(test, feature = "test-support"))]
    pub fn rows(&self) -> (usize, usize) {
        self.area
            .as_ref()
            .map_or((1, 1), |a| (a.min_rows, a.max_rows))
    }

    /// The size its `TextField` drew it at.
    #[cfg(any(test, feature = "test-support"))]
    pub fn drawn_size(&self) -> Size {
        self.frame.size
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The text it starts with, the caret before it.
    pub fn default_value(mut self, value: impl AsRef<str>) -> Self {
        self.buffer.set_text(&self.held(value.as_ref()));
        self.buffer.move_to(0);
        self
    }

    /// `value` as this input holds it: one line, or line breaks as `\n`.
    fn held<'a>(&self, value: &'a str) -> std::borrow::Cow<'a, str> {
        match self.area {
            // Code keeps its line breaks as they are: a saved file must not change where it wasn't edited.
            Some(_) if self.is_code() => value.into(),
            Some(_) => line_breaks(value),
            None => one_line(value),
        }
    }

    pub fn value(&self) -> SharedString {
        self.buffer.text().to_owned().into()
    }

    /// Replaces the text: no [`TextInputEvent::Change`], the undo history starts over, the caret goes to the end and
    /// the view to the start.
    pub fn set_value(
        &mut self,
        value: impl AsRef<str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.buffer.set_text(&self.held(value.as_ref()));
        self.scroll_x = px(0.);
        // Another text: an earlier jump's place and highlight belong to the old one.
        if let Some(code) = self.code.as_mut() {
            (code.jump, code.flash) = (None, None);
        }
        if let Some(area) = self.area.as_mut() {
            area.scroll.set_y(px(0.));
            (area.goal_x, area.goal_column) = (None, None);
            (area.line_end, area.swallow_newline) = (false, false);
        }
        self.revealed = Some((self.buffer.anchor(), self.buffer.head()));
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    #[cfg(all(any(test, feature = "test-support"), unix))]
    pub fn placeholder_text(&self) -> SharedString {
        self.placeholder.clone()
    }

    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    pub(super) fn is_disabled(&self) -> bool {
        self.frame.disabled
    }

    /// The user (or the platform, or an accessibility client) may change the text.
    pub(super) fn is_editable(&self) -> bool {
        !self.frame.disabled && !self.frame.read_only
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }

    pub fn select_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let len = self.buffer.text().len();
        // The code editor keeps a backward selection backward, as the old kit's `set_selection` keeps its direction.
        match self.is_code() && self.buffer.head() < self.buffer.anchor() {
            true => self.buffer.select(len, 0),
            false => self.buffer.select(0, len),
        }
        self.moved(window, cx);
        // The view stays where it is, as in every text field.
        self.revealed = Some((self.buffer.anchor(), self.buffer.head()));
    }

    /// Its right-click menu is open.
    pub fn menu_open(&self) -> bool {
        self.menu.is_some()
    }

    /// In bytes.
    pub fn selected_range(&self) -> Range<usize> {
        self.buffer.range()
    }

    /// The moving end of the selection, in bytes.
    pub fn cursor(&self) -> usize {
        self.buffer.head()
    }

    /// Where the text shows, in the last frame.
    #[cfg(any(test, feature = "test-support"))]
    pub fn text_bounds(&self) -> Option<Bounds<Pixels>> {
        match &self.area {
            Some(area) => area.lines.as_ref().map(|l| l.bounds),
            None => self.layout.as_ref().map(|l| l.bounds),
        }
    }

    /// Where `range` was drawn in the last frame.
    #[cfg(test)]
    pub fn range_bounds(&self, range: Range<usize>) -> Option<Bounds<Pixels>> {
        if let Some(area) = &self.area {
            let lines = area.lines.as_ref()?;
            return (lines.version == self.buffer.version()).then(|| lines.range_bounds(&range));
        }
        let layout = self.layout.as_ref()?;
        (layout.text == self.buffer.text()).then(|| layout.range_bounds(&range))
    }

    /// The caret's place in the last frame, if it had one.
    #[cfg(any(test, feature = "test-support"))]
    pub fn caret_bounds(&self) -> Option<Bounds<Pixels>> {
        if let Some(area) = &self.area {
            return area.lines.as_ref()?.caret;
        }
        self.layout.as_ref()?.caret
    }

    /// Whether the blink is in its shown phase.
    #[cfg(test)]
    pub fn caret_visible(&self) -> bool {
        self.blink.visible
    }

    /// An accessibility client's `SetValue`: an edit, so it can be undone and emits `Change`.
    pub fn accessibility_set_value(
        &mut self,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_editable() {
            self.edit(
                0..self.buffer.text().len(),
                value,
                Intent::Atomic,
                window,
                cx,
            );
        }
    }

    /// The text and the caret may have changed: the caret shows, the view follows it and the platform hears of it.
    pub(super) fn moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(area) = self.area.as_mut() {
            (area.goal_x, area.goal_column) = (None, None);
            (area.line_end, area.swallow_newline) = (false, false);
        }
        self.pause_blink(cx);
        self.revealed = None;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    pub(super) fn edited(&mut self, changed: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.composing_from = None;
        if changed {
            window.notify_text_input_changed(&self.focus);
            cx.emit(TextInputEvent::Change);
        }
        self.moved(window, cx);
    }

    /// A composition's marked steps send no `Change`; its end sends one if the text differs from before it began.
    pub(super) fn end_composition(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.buffer.unmark();
        match self.composing_from.take() {
            Some(from) => self.edited(from != self.buffer.text(), window, cx),
            None => self.moved(window, cx),
        }
    }

    pub(super) fn edit(
        &mut self,
        range: Range<usize>,
        new: &str,
        intent: Intent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_editable() {
            return;
        }
        let new = if self.is_code() {
            clip_to(new, MAX_CODE_INSERT).into()
        } else if self.is_multi_line() {
            fit_lines(new)
        } else {
            fit(new)
        };
        let changed = self.buffer.replace(range, &new, intent);
        self.edited(changed, window, cx);
    }

    /// The element, before test support wraps it.
    pub(super) fn element(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        self.sync_code(cx);
        #[cfg(test)]
        {
            let pointer = self.pointer(window);
            if let Some(code) = self.code.as_mut() {
                code.pointer = pointer;
            }
        }
        let disabled = self.is_disabled();
        let exposed = window.is_a11y_active() || cfg!(any(test, feature = "test-support"));
        let runs = window
            .is_a11y_active()
            .then(|| text_input_a11y::runs_of(self, window.scale_factor()));
        let placeholder = Some(self.placeholder.clone()).filter(|p| !p.is_empty());
        let label = self.frame.label.clone().or_else(|| placeholder.clone());
        let multi = self.is_multi_line();
        let el = div()
            .id("text-input")
            // Keys meant for our open menu must not edit the text behind it.
            .when(self.menu.is_none(), |d| {
                d.key_context(if self.is_code() {
                    super::code_keys::KEY_CONTEXT
                } else if self.is_markdown() {
                    super::md_keys::KEY_CONTEXT
                } else if multi {
                    text_input_keys::AREA_KEY_CONTEXT
                } else {
                    text_input_keys::KEY_CONTEXT
                })
            })
            .role(if multi {
                Role::MultilineTextInput
            } else {
                Role::TextInput
            })
            .when_some(label, |d, label| d.aria_label(label))
            .when_some(placeholder, |d, p| d.aria_placeholder(p))
            // AXShowMenu opens the Cut/Copy/Paste menu a right press opens (`skyelab_ax_sys`, #168).
            .accessibility_id(match self.frame.accessibility_id.as_deref() {
                Some(id) => format!("{}{id}", super::MENU_ID_PREFIX),
                // Unique per field, so a client can tell two fields apart.
                None => format!("{}text-input-{}", super::MENU_ID_PREFIX, cx.entity_id()),
            })
            .when(exposed, |d| d.aria_value(self.value()))
            .when_some(runs, |d, runs| {
                d.a11y_synthetic_children(move |builder| runs.push(builder))
            })
            .when(!disabled, |d| {
                let focus = cx.entity();
                d.on_a11y_action(AccessibleAction::Focus, move |_, window, cx| {
                    focus.update(cx, |this, cx| this.focus(window, cx));
                })
                .cursor(self.pointer(window))
            })
            .when(self.is_code() && !disabled, |d| {
                d.on_modifiers_changed(cx.listener(|_, _, _, cx| cx.notify()))
            })
            .when(self.is_editable(), |d| {
                let set = cx.entity();
                d.on_a11y_action(AccessibleAction::SetValue, move |data, window, cx| {
                    if let Some(accesskit::ActionData::Value(value)) = data {
                        set.update(cx, |this, cx| {
                            this.accessibility_set_value(value, window, cx);
                        });
                    }
                })
            })
            .flex()
            .flex_1()
            .map(|d| match multi {
                true if self.is_code() => d.relative().size_full(),
                true => {
                    let (x, y) = area_padding(self.frame.size);
                    d.relative().h_full().px(x).py(y)
                }
                false => d.min_h_full().items_center(),
            })
            .overflow_x_hidden()
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::mouse_down))
            .on_scroll(cx.listener(Self::wheel));
        // The paste hook runs before the input's own Paste, outside its update, so it may edit the field.
        let el = match self.frame.paste_hook.clone().filter(|_| self.is_editable()) {
            Some(hook) => el.capture_action(move |_: &text_input_keys::Paste, window, cx| {
                if let Some(item) = cx.read_from_clipboard()
                    && hook(&item, window, cx)
                {
                    cx.stop_propagation();
                }
            }),
            None => el,
        };
        let el = text_input_keys::on_actions(el, self.is_editable(), !disabled, cx);
        let el = match &self.area {
            Some(area) if self.code.is_some() => super::code_cursors::on_actions(
                super::code_keys::on_actions(super::text_area_keys::on_actions(el, cx), cx),
                cx,
            )
            .child(super::code_element::CodeElement::new(cx.entity()))
            .when(area.scroll.overflows(), |d| {
                d.child(super::Scrollbar::vertical(&area.scroll))
            }),
            Some(area) => super::text_area_keys::on_actions(el, cx)
                .when(self.is_markdown(), |el| super::md_keys::on_actions(el, cx))
                .child(TextAreaElement::new(cx.entity()))
                .when(area.scroll.overflows(), |d| {
                    d.child(super::Scrollbar::vertical(&area.scroll))
                }),
            None => el.child(TextElement::new(cx.entity())),
        };
        el.children(self.render_menu())
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.focus.clone().tab_stop(!self.is_disabled());
        let focused = focus.is_focused(window);
        // The input is the stop and names it (keyboard.md); its field's wrapper reveals it.
        super::focus_scroll::name_focused(
            focused,
            self.element(window, cx).test_support().track_focus(&focus),
        )
    }
}

/// A text area's (sides, top and bottom) padding inside its frame, per size, as the old kit's textarea had.
pub(super) fn area_padding(size: Size) -> (Pixels, Pixels) {
    match size {
        Size::Xs => (px(4.), px(0.)),
        Size::Sm => (px(8.), px(2.)),
        Size::Md => (px(10.), px(8.)),
    }
}
