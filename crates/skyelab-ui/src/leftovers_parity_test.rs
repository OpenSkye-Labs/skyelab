//! Own UI kit, stage 8c (.agent/plans/2026-11-29-own-ui-kit-leftovers.md): the small pieces that replaced
//! gpui-component's and gpui-base's give the output theirs gave (frozen in stage 8j-1, `tests/frozen/`).

use super::kbd::format_on;
use super::{CURSOR_BLINK, Kbd};
use gpui::{
    Bounds, Context, Hsla, InteractiveElement as _, IntoElement, Keystroke, Modifiers,
    ParentElement as _, Pixels, Render, Styled as _, TestAppContext, Window, div, hsla, px,
};
use std::{cell::Cell, rc::Rc};

const KEYS: &[&str] = &[
    "ctrl",
    "alt",
    "shift",
    "cmd",
    "space",
    "backspace",
    "delete",
    "escape",
    "enter",
    "pagedown",
    "pageup",
    "left",
    "right",
    "up",
    "down",
    "tab",
    "home",
    "end",
    "f1",
    "f12",
    "k",
    "a",
    "1",
    ",",
    ".",
    "/",
    "`",
    "é",
    "ß",
    "",
];

fn every_modifier_set() -> impl Iterator<Item = Modifiers> {
    (0..16u8).map(|bits| Modifiers {
        control: bits & 1 != 0,
        alt: bits & 2 != 0,
        shift: bits & 4 != 0,
        platform: bits & 8 != 0,
        function: false,
    })
}

fn stroke(key: &str, modifiers: Modifiers) -> Keystroke {
    Keystroke {
        modifiers,
        key: key.into(),
        key_char: None,
    }
}

/// On the platform this runs on, every label is what gpui-component's `Kbd::format` wrote, with Escape as "Esc".
#[test]
fn key_labels_match_gpui_component_on_this_platform() {
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for key in KEYS {
        for modifiers in every_modifier_set() {
            let s = stroke(key, modifiers);
            record.check(format!("{s:?}"), Kbd::new(s.clone()).label());
        }
    }
    record.finish();
}

/// Both platforms' spellings, written out: the one this test doesn't run on has no reference to compare against.
#[test]
fn key_labels_on_each_platform() {
    let all = Modifiers {
        control: true,
        alt: true,
        shift: true,
        platform: true,
        function: false,
    };
    let cases = [
        ("k", Modifiers::command_shift(), "⇧⌘K", "Shift+Win+K"),
        ("k", all, "⌃⌥⇧⌘K", "Ctrl+Alt+Shift+Win+K"),
        ("escape", Modifiers::none(), "Esc", "Esc"),
        ("escape", Modifiers::shift(), "⇧Esc", "Shift+Esc"),
        ("enter", Modifiers::command(), "⌘⏎", "Win+Enter"),
        ("backspace", Modifiers::none(), "⌫", "Backspace"),
        ("delete", Modifiers::none(), "⌫", "Delete"),
        ("space", Modifiers::control(), "⌃Space", "Ctrl+Space"),
        ("pagedown", Modifiers::none(), "Page Down", "Page Down"),
        ("pageup", Modifiers::alt(), "⌥Page Up", "Alt+Page Up"),
        ("left", Modifiers::none(), "←", "Left"),
        ("right", Modifiers::none(), "→", "Right"),
        ("up", Modifiers::none(), "↑", "Up"),
        ("down", Modifiers::none(), "↓", "Down"),
        ("cmd", Modifiers::none(), "⌘", "Win"),
        ("ctrl", Modifiers::none(), "⌃", "Ctrl"),
        ("alt", Modifiers::none(), "⌥", "Alt"),
        ("shift", Modifiers::none(), "⇧", "Shift"),
        ("f12", Modifiers::none(), "F12", "F12"),
        (",", Modifiers::command(), "⌘,", "Win+,"),
        ("é", Modifiers::none(), "É", "É"),
        ("", Modifiers::none(), "", ""),
    ];
    for (key, modifiers, mac, other) in cases {
        let s = stroke(key, modifiers);
        assert_eq!(format_on(&s, true), mac, "macOS {s:?}");
        assert_eq!(format_on(&s, false), other, "Windows/Linux {s:?}");
    }
}

#[test]
fn mix_oklab_matches_gpui_component() {
    let colors = [
        hsla(0., 0., 0., 1.),
        hsla(0., 0., 1., 1.),
        hsla(0.6, 0.9, 0.55, 1.),
        hsla(0.83, 0.7, 0.6, 1.),
        hsla(0.1, 0.95, 0.5, 1.),
        hsla(0.33, 0.5, 0.25, 0.4),
        hsla(0., 0., 0.98, 0.07),
        gpui::transparent_black(),
        hsla(0.5, 0.2, 0.3, 0.),
    ];
    let mut compared = 0;
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    // Theirs to 1e-6, not bit for bit.
    let exact = |c: Hsla| format!("{} {} {} {}", c.h, c.s, c.l, c.a);
    for &a in &colors {
        for &b in &colors {
            for factor in [-0.5, 0., 0.3, 0.55, 0.6, 0.7, 0.8, 1., 1.5] {
                let ours = super::color::mix_oklab(a, b, factor);
                record.check_close(format!("{a:?} x {b:?} @ {factor}"), exact(ours), 1e-6);
                compared += 1;
            }
        }
    }
    assert_eq!(compared, 9 * 9 * 9);
    record.finish();
}

/// The caret blinks every 500 ms and holds still after 5 s, as the gpui-component policy it replaced did.
#[test]
fn caret_blink_policy_is_unchanged() {
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    record.check("interval", format!("{:?}", Some(CURSOR_BLINK.phase)));
    record.check("idle", format!("{:?}", Some(CURSOR_BLINK.idle)));
    record.finish();
    // The bridge hands the same policy to gpui-component's inputs while they still run (until 8j-2 removes it).
    let bridged = super::theme_bridge::cursor_blink(CURSOR_BLINK);
    assert_eq!(bridged.interval(), Some(CURSOR_BLINK.phase));
    assert_eq!(bridged.idle_timeout(), Some(CURSOR_BLINK.idle));
}

type Seen = Rc<Cell<Option<Bounds<Pixels>>>>;

struct Probes {
    ours: Seen,
}

impl Render for Probes {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let parent = |name: &'static str| {
            div()
                .debug_selector(move || name.into())
                .mt(px(13.))
                .ml(px(21.))
                .w(px(170.))
                .h(px(45.))
                .p(px(7.))
                .border_2()
                .child(div().size(px(20.)))
        };
        let ours = self.ours.clone();
        div()
            .flex()
            .flex_col()
            .p(px(5.))
            .child(parent("ours").child(super::on_prepaint(move |b, _, _| ours.set(Some(b)))))
    }
}

/// Our prepaint probe reports its parent's box inside the border (padding included), as gpui-base's did.
#[gpui::test]
fn on_prepaint_reports_the_parent_bounds(cx: &mut TestAppContext) {
    let ours = Seen::default();
    let o = ours.clone();
    let (_, cx) = cx.add_window_view(|_, _| Probes { ours: o });
    cx.run_until_parked();
    let ours = ours.get().expect("ours ran at prepaint");
    let our_parent = cx.debug_bounds("ours").expect("parent drawn");
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    record.check("size", format!("{:?}", ours.size));
    record.check("offset", format!("{:?}", ours.origin - our_parent.origin));
    record.finish();
    // 170 x 45 less the 2 px border on each side.
    assert_eq!(ours.size, gpui::size(px(166.), px(41.)));
    assert_eq!(ours.origin - our_parent.origin, gpui::point(px(2.), px(2.)));
}
