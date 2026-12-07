//! The text input's keys: each is an action bound in the `SkyeTextInput` context.

use super::text_edit::Intent;
use super::text_input::{TextInput, TextInputEvent};
use gpui::{
    App, ClipboardItem, Context, Div, InteractiveElement as _, KeyBinding, Stateful, Window,
    actions, prelude::*,
};
use std::ops::Range;

actions!(
    text_input,
    [
        Backspace,
        Delete,
        DeleteWordLeft,
        DeleteWordRight,
        DeleteSpacesOrWordRight,
        DeleteToStart,
        DeleteToEnd,
        Left,
        Right,
        WordLeft,
        WordRight,
        Home,
        End,
        SelectLeft,
        SelectRight,
        SelectWordLeft,
        SelectWordRight,
        SelectHome,
        SelectEnd,
        SelectAll,
        Copy,
        Cut,
        Paste,
        Undo,
        Redo,
        Enter,
        SecondaryEnter,
        ShiftEnter,
        Escape,
        ShowCharacterPalette,
    ]
);

pub const KEY_CONTEXT: &str = "SkyeTextInput";
/// A text area's element context, and the predicate its own keys bind in.
pub(super) const AREA_KEY_CONTEXT: &str = "SkyeTextInput multi_line";
pub const AREA_CONTEXT: &str = "SkyeTextInput && multi_line";

pub(super) fn bind_keys(cx: &mut App) {
    let mac = cfg!(target_os = "macos");
    cx.bind_keys(bindings(mac));
    cx.bind_keys(super::text_area_keys::bindings(mac));
    cx.bind_keys(super::md_keys::bindings());
    cx.bind_keys(super::code_keys::bindings(mac));
    cx.bind_keys(super::code_cursors::bindings());
}

/// The keys on macOS (`mac`) or elsewhere; a parameter so tests load both on any host.
pub fn bindings(mac: bool) -> Vec<KeyBinding> {
    macro_rules! keys {
        ($($key:literal => $action:expr),* $(,)?) => {
            vec![$(KeyBinding::new($key, $action, Some(KEY_CONTEXT))),*]
        };
    }
    let mut keys = keys![
        "backspace" => Backspace,
        "shift-backspace" => Backspace,
        "delete" => Delete,
        "shift-delete" => Delete,
        "enter" => Enter,
        "shift-enter" => ShiftEnter,
        "escape" => Escape,
        "left" => Left,
        "right" => Right,
        "shift-left" => SelectLeft,
        "shift-right" => SelectRight,
        "home" => Home,
        "end" => End,
        "shift-home" => SelectHome,
        "shift-end" => SelectEnd,
    ];
    keys.extend(if mac {
        keys![
            "ctrl-backspace" => Backspace,
            "cmd-backspace" => DeleteToStart,
            "cmd-delete" => DeleteToEnd,
            "alt-backspace" => DeleteWordLeft,
            "alt-delete" => DeleteWordRight,
            "cmd-enter" => SecondaryEnter,
            "alt-left" => WordLeft,
            "alt-right" => WordRight,
            "alt-shift-left" => SelectWordLeft,
            "alt-shift-right" => SelectWordRight,
            "cmd-left" => Home,
            "cmd-right" => End,
            "cmd-up" => Home,
            "cmd-down" => End,
            "ctrl-a" => Home,
            "ctrl-e" => End,
            "cmd-shift-left" => SelectHome,
            "cmd-shift-right" => SelectEnd,
            "cmd-shift-up" => SelectHome,
            "cmd-shift-down" => SelectEnd,
            "ctrl-shift-a" => SelectHome,
            "ctrl-shift-e" => SelectEnd,
            "cmd-a" => SelectAll,
            "cmd-c" => Copy,
            "cmd-x" => Cut,
            "cmd-v" => Paste,
            "cmd-z" => Undo,
            "cmd-shift-z" => Redo,
            "ctrl-cmd-space" => ShowCharacterPalette,
        ]
    } else {
        keys![
            "ctrl-backspace" => DeleteWordLeft,
            "ctrl-delete" => DeleteSpacesOrWordRight,
            "ctrl-enter" => SecondaryEnter,
            "ctrl-left" => WordLeft,
            "ctrl-right" => WordRight,
            "ctrl-shift-left" => SelectWordLeft,
            "ctrl-shift-right" => SelectWordRight,
            "ctrl-home" => Home,
            "ctrl-end" => End,
            "ctrl-shift-home" => SelectHome,
            "ctrl-shift-end" => SelectEnd,
            "ctrl-a" => SelectAll,
            "ctrl-c" => Copy,
            "ctrl-x" => Cut,
            "ctrl-v" => Paste,
            "ctrl-z" => Undo,
            "ctrl-y" => Redo,
            "ctrl-shift-z" => Redo,
        ]
    });
    // the old kit also selects by word with Alt-Shift on Linux (`input/base/state.rs:275-278`).
    if !mac && cfg!(target_os = "linux") {
        keys.extend(keys![
            "alt-shift-left" => SelectWordLeft,
            "alt-shift-right" => SelectWordRight,
        ]);
    }
    keys
}

impl TextInput {
    fn delete(
        &mut self,
        intent: Intent,
        reach: impl Fn(&Self, usize) -> Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.buffer.has_extras() {
            return self.delete_all(intent, reach, window, cx);
        }
        let selected = self.buffer.range();
        if selected.is_empty() {
            let range = reach(self, self.buffer.head());
            self.edit(range, "", intent, window, cx);
        } else {
            self.edit(selected, "", Intent::Atomic, window, cx);
        }
    }

    pub(super) fn go(
        &mut self,
        to: usize,
        select: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if select {
            self.buffer.select_to(to);
        } else {
            self.buffer.move_to(to);
        }
        self.moved(window, cx);
    }

    fn selected_text(&self) -> Option<&str> {
        Some(&self.buffer.text()[self.buffer.range()]).filter(|t| !t.is_empty())
    }

    pub(super) fn has_selection(&self) -> bool {
        self.selected_text().is_some()
    }

    fn enter(&mut self, secondary: bool, shift: bool, window: &mut Window, cx: &mut Context<Self>) {
        // A read-only code editor leaves Enter to the view around it, as the old kit's did.
        if self.is_code() && !self.is_editable() {
            cx.propagate();
            return cx.emit(TextInputEvent::PressEnter { secondary, shift });
        }
        if self.area.is_some() {
            if self.buffer.marked().is_some() {
                // The input method's Enter confirms the composition; it sends nothing.
                return self.end_composition(window, cx);
            }
            if !secondary && self.md_enter(shift, window, cx) {
                return;
            }
            let Some(area) = self.area.as_mut() else {
                return;
            };
            if !secondary && (shift || !area.submit_on_enter) {
                self.edit(self.buffer.range(), "\n", Intent::Typing, window, cx);
                // A line break closes the typing run it ends, as the old kit's text areas did.
                self.buffer.end_step();
                return cx.emit(TextInputEvent::PressEnter { secondary, shift });
            }
            area.swallow_newline = true;
        }
        self.buffer.end_step();
        // A dialog's confirm, a picker's choice: whoever binds Enter outside the field still gets it.
        cx.propagate();
        cx.emit(TextInputEvent::PressEnter { secondary, shift });
    }
}

/// `editable`: the user may change the text; `enabled`: not disabled (a read-only field still reports Enter).
pub(super) fn on_actions(
    el: Stateful<Div>,
    editable: bool,
    enabled: bool,
    cx: &mut Context<TextInput>,
) -> Stateful<Div> {
    el.when(enabled, |el| {
        el.on_action(cx.listener(|this, _: &Enter, w, cx| this.enter(false, false, w, cx)))
            .on_action(
                cx.listener(|this, _: &SecondaryEnter, w, cx| this.enter(true, false, w, cx)),
            )
            .on_action(cx.listener(|this, _: &ShiftEnter, w, cx| this.enter(false, true, w, cx)))
            .on_action(cx.listener(|this, _: &Escape, window, cx| {
                // Extra cursors go first and keep the key, as the old kit's (only while editable there).
                if this.is_editable() && this.drop_extras(cx) {
                    return;
                }
                if this.buffer.marked().is_some() {
                    this.end_composition(window, cx);
                }
                cx.propagate();
            }))
    })
    .when(editable, |el| {
        el.on_action(cx.listener(|this, _: &Backspace, window, cx| {
            if this.buffer.range() == (0..0) && !this.buffer.has_extras() {
                return cx.propagate();
            }
            if this.delete_pair(window, cx) {
                return;
            }
            let reach = |t: &TextInput, at| t.prev_char(at)..at;
            this.delete(Intent::Backspace, reach, window, cx);
        }))
        .on_action(cx.listener(|this, _: &Delete, window, cx| {
            let reach = |t: &TextInput, at| at..t.next_char(at);
            this.delete(Intent::DeleteForward, reach, window, cx);
        }))
        .on_action(cx.listener(|this, _: &DeleteWordLeft, window, cx| {
            let reach = |t: &TextInput, at| t.buffer.prev_word(at)..at;
            this.delete(Intent::Atomic, reach, window, cx);
        }))
        .on_action(cx.listener(|this, _: &DeleteWordRight, window, cx| {
            let reach = |t: &TextInput, at| at..t.buffer.next_word(at);
            this.delete(Intent::Atomic, reach, window, cx);
        }))
        .on_action(
            cx.listener(|this, _: &DeleteSpacesOrWordRight, window, cx| {
                let reach = |t: &TextInput, at| match t.buffer.spaces_end(at) {
                    spaces if spaces > at => at..spaces,
                    _ => at..t.buffer.next_word(at),
                };
                this.delete(Intent::Atomic, reach, window, cx);
            }),
        )
        .on_action(cx.listener(|this, _: &DeleteToStart, window, cx| {
            // In a text area the line's start; at it, the line break before it (the old kit's rule).
            let reach = |t: &TextInput, at| match t.line_start(at) {
                start if start == at => t.buffer.prev_grapheme(at)..at,
                start => start..at,
            };
            this.delete(Intent::Atomic, reach, window, cx);
        }))
        .on_action(cx.listener(|this, _: &DeleteToEnd, window, cx| {
            let reach = |t: &TextInput, at| match t.line_end(at) {
                end if end == at => at..t.buffer.next_grapheme(at),
                end => at..end,
            };
            this.delete(Intent::Atomic, reach, window, cx);
        }))
        .on_action(cx.listener(|this, _: &Cut, window, cx| {
            if this.buffer.has_extras() {
                return this.cut_all(window, cx);
            }
            if let Some(text) = this.selected_text() {
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
                this.edit(this.buffer.range(), "", Intent::Atomic, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &Paste, window, cx| {
            let Some(item) = cx.read_from_clipboard() else {
                return;
            };
            if let Some(text) = item.text()
                && !text.is_empty()
            {
                if this.buffer.has_extras() {
                    return this.paste_all(&text, window, cx);
                }
                this.edit(this.buffer.range(), &text, Intent::Atomic, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &Undo, window, cx| {
            let changed = this.buffer.undo();
            this.edited(changed, window, cx);
        }))
        .on_action(cx.listener(|this, _: &Redo, window, cx| {
            let changed = this.buffer.redo();
            this.edited(changed, window, cx);
        }))
        .on_action(|_: &ShowCharacterPalette, window, _| window.show_character_palette())
    })
    .on_action(cx.listener(|this, _: &Left, window, cx| {
        this.over_all(window, cx, |this, window, cx| {
            let range = this.buffer.range();
            match range {
                Range { start: 0, end: 0 } => cx.propagate(),
                r if r.is_empty() => this.go(this.prev_char(r.start), false, window, cx),
                r => this.go(r.start, false, window, cx),
            }
        })
    }))
    .on_action(cx.listener(|this, _: &Right, window, cx| {
        this.over_all(window, cx, |this, window, cx| {
            let range = this.buffer.range();
            if range.start == this.buffer.text().len() {
                cx.propagate();
            } else if range.is_empty() {
                this.go(this.next_char(range.end), false, window, cx);
            } else {
                this.go(range.end, false, window, cx);
            }
        })
    }))
    .on_action(cx.listener(|this, _: &WordLeft, window, cx| {
        this.over_all(window, cx, |this, window, cx| {
            this.go(this.buffer.prev_word(this.buffer.head()), false, window, cx);
        })
    }))
    .on_action(cx.listener(|this, _: &WordRight, window, cx| {
        this.over_all(window, cx, |this, window, cx| {
            this.go(this.buffer.next_word(this.buffer.head()), false, window, cx);
        })
    }))
    .on_action(cx.listener(|this, _: &Home, window, cx| {
        this.over_all(window, cx, |this, window, cx| {
            this.go(this.home_target(this.buffer.head()), false, window, cx);
        })
    }))
    .on_action(cx.listener(|this, _: &End, window, cx| {
        this.over_all(window, cx, |this, window, cx| {
            this.go_end(false, window, cx)
        })
    }))
    .on_action(cx.listener(|this, _: &SelectLeft, window, cx| {
        this.over_all(window, cx, |this, window, cx| {
            this.go(this.prev_char(this.buffer.head()), true, window, cx);
        })
    }))
    .on_action(cx.listener(|this, _: &SelectRight, window, cx| {
        this.over_all(window, cx, |this, window, cx| {
            this.go(this.next_char(this.buffer.head()), true, window, cx);
        })
    }))
    .on_action(cx.listener(|this, _: &SelectWordLeft, window, cx| {
        this.over_all(window, cx, |this, window, cx| {
            this.go(this.buffer.prev_word(this.buffer.head()), true, window, cx);
        })
    }))
    .on_action(cx.listener(|this, _: &SelectWordRight, window, cx| {
        this.over_all(window, cx, |this, window, cx| {
            this.go(this.buffer.next_word(this.buffer.head()), true, window, cx);
        })
    }))
    .on_action(cx.listener(|this, _: &SelectHome, window, cx| {
        this.over_all(window, cx, |this, window, cx| {
            this.go(this.home_target(this.buffer.head()), true, window, cx);
        })
    }))
    .on_action(cx.listener(|this, _: &SelectEnd, window, cx| {
        this.over_all(window, cx, |this, window, cx| this.go_end(true, window, cx))
    }))
    .on_action(cx.listener(|this, _: &SelectAll, window, cx| this.select_all(window, cx)))
    .on_action(
        cx.listener(|this, _: &Copy, _, cx| match this.selected_text() {
            _ if this.buffer.has_extras() => this.copy_all(cx),
            Some(text) => cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned())),
            // The window's own text selection (the timeline) copies instead.
            None => cx.propagate(),
        }),
    )
}
