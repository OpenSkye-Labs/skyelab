//! Own UI kit, stage 6d-2b: the steps the extra-cursor parity tests run: the shared code editor steps, plus mouse
//! presses and drags with modifiers (Alt-click, column drags) at a (line, column) that may lie past the line's end,
//! and a whole input method composition.

use super::code_editor_harness::{Field, Host, bounds_of, value};
use super::code_editor_steps::{Step, line_start, run_step};
use gpui::{
    Entity, EntityInputHandler as _, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, VisualTestContext, point, px,
};

#[derive(Clone, Debug)]
pub(super) enum Act {
    Step(Step),
    /// A press (and release) at (line, column) with `mods` (`alt`, `alt-shift`, `shift`, `ctrl-alt`, ``), clicked
    /// `count` times, the right button when `right` (it opens a menu: make it a table's last step); with `to`, a drag there before the release, the modifiers held.
    Press {
        mods: &'static str,
        at: (usize, usize),
        to: Option<(usize, usize)>,
        count: usize,
        right: bool,
    },
    /// The input method marks `.0` at the selection, then commits `.1`.
    Compose(&'static str, &'static str),
    /// The platform replaces a UTF-16 range with text (an insert that names its range, not the selection's).
    Insert(std::ops::Range<usize>, &'static str),
}

pub(super) fn keys(k: impl Into<String>) -> Act {
    Act::Step(Step::Keys(k.into()))
}

pub(super) fn step(s: Step) -> Act {
    Act::Step(s)
}

pub(super) fn click(mods: &'static str, line: usize, col: usize) -> Act {
    Act::Press {
        mods,
        at: (line, col),
        to: None,
        count: 1,
        right: false,
    }
}

pub(super) fn drag(mods: &'static str, from: (usize, usize), to: (usize, usize)) -> Act {
    Act::Press {
        mods,
        at: from,
        to: Some(to),
        count: 1,
        right: false,
    }
}

/// This OS's add-cursor keys, as gpui-base binds them (`input/base/state.rs:242-252`).
pub(super) fn add_above() -> Act {
    keys(add_key("up"))
}

pub(super) fn add_below() -> Act {
    keys(add_key("down"))
}

/// A caret at (line, column) by keys, then `below` more added under it.
pub(super) fn carets(line: usize, col: usize, below: usize) -> Vec<Act> {
    let mut v = vec![step(Step::Line(line))];
    v.extend((0..col).map(|_| keys("right")));
    v.extend((0..below).map(|_| add_below()));
    v
}

pub(super) fn add_key(dir: &str) -> String {
    let (up, down) = super::code_cursors::add_cursor_keys();
    (if dir == "up" { up } else { down }).to_owned()
}

fn modifiers(mods: &str) -> Modifiers {
    Modifiers {
        alt: mods.contains("alt"),
        shift: mods.contains("shift"),
        control: mods.contains("ctrl"),
        platform: mods.contains("cmd"),
        function: false,
    }
}

/// The window point 1 px into the character at (line, column), or `column - len` character widths past the line's
/// end when the column lies beyond it.
fn at(
    view: &Entity<Host>,
    vcx: &mut VisualTestContext,
    (line, col): (usize, usize),
) -> Point<Pixels> {
    let text = value(view, vcx);
    let start = line_start(&text, line);
    let len = text[start..].find('\n').unwrap_or(text.len() - start);
    let u16 = |b: usize| text[..b].encode_utf16().count();
    let byte = start + col.min(len);
    if col < len {
        let b = bounds_of(view, vcx, u16(byte)..u16(byte) + 1).expect("the character is drawn");
        return point(b.left() + px(1.), b.center().y);
    }
    let end = bounds_of(view, vcx, u16(byte)..u16(byte)).expect("the line end is drawn");
    let width = bounds_of(view, vcx, 0..1).map_or(px(8.), |b| b.size.width);
    point(
        end.left() + width * (col - len) as f32 + px(1.),
        end.center().y,
    )
}

pub(super) fn run_act(view: &Entity<Host>, vcx: &mut VisualTestContext, act: &Act) {
    match act {
        Act::Step(s) => return run_step(view, vcx, s),
        Act::Press {
            mods,
            at: from,
            to,
            count,
            right,
        } => {
            let modifiers = modifiers(mods);
            let button = if *right {
                MouseButton::Right
            } else {
                MouseButton::Left
            };
            let a = at(view, vcx, *from);
            let b = to.map(|t| at(view, vcx, t));
            vcx.simulate_event(MouseMoveEvent {
                position: a,
                pressed_button: None,
                modifiers,
            });
            for n in 1..=*count {
                vcx.simulate_event(MouseDownEvent {
                    button,
                    position: a,
                    modifiers,
                    click_count: n,
                    first_mouse: false,
                });
                if n < *count {
                    vcx.simulate_event(MouseUpEvent {
                        button,
                        position: a,
                        modifiers,
                        click_count: n,
                    });
                }
            }
            if let Some(b) = b {
                vcx.simulate_event(MouseMoveEvent {
                    position: b,
                    pressed_button: Some(button),
                    modifiers,
                });
            }
            vcx.simulate_event(MouseUpEvent {
                button,
                position: b.unwrap_or(a),
                modifiers,
                click_count: *count,
            });
        }
        Act::Insert(range, text) => {
            let field = view.read_with(vcx, |h, _| h.field.clone_handle());
            vcx.update(|window, cx| match &field {
                Field::Ours(i) => i.update(cx, |i, cx| {
                    i.replace_text_in_range(Some(range.clone()), text, window, cx)
                }),
                Field::Theirs(s) => s.update(cx, |s, cx| {
                    s.replace_text_in_range(Some(range.clone()), text, window, cx)
                }),
            });
        }
        Act::Compose(mark, commit) => {
            let field = view.read_with(vcx, |h, _| h.field.clone_handle());
            vcx.update(|window, cx| match &field {
                Field::Ours(i) => i.update(cx, |i, cx| {
                    i.replace_and_mark_text_in_range(None, mark, None, window, cx)
                }),
                Field::Theirs(s) => s.update(cx, |s, cx| {
                    s.replace_and_mark_text_in_range(None, mark, None, window, cx)
                }),
            });
            vcx.run_until_parked();
            vcx.update(|window, cx| match &field {
                Field::Ours(i) => i.update(cx, |i, cx| {
                    i.replace_text_in_range(None, commit, window, cx)
                }),
                Field::Theirs(s) => s.update(cx, |s, cx| {
                    s.replace_text_in_range(None, commit, window, cx)
                }),
            });
        }
    }
    vcx.run_until_parked();
}
