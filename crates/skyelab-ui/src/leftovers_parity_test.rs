//! Own UI kit, stage 8c (.agent/plans/2026-11-29-own-ui-kit-leftovers.md): the small pieces that replaced
//! gpui-component's and gpui-base's give the same output as theirs.

use super::kbd::format_on;
use super::{CURSOR_BLINK, Kbd};
use gpui::{
    Bounds, Context, Hsla, InteractiveElement as _, IntoElement, Keystroke, Modifiers,
    ParentElement as _, Pixels, Render, Styled as _, TestAppContext, Window, div, hsla, px,
};
use gpui_component::{Colorize as _, ElementExt as _};
use std::{cell::Cell, rc::Rc, time::Duration};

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
            let theirs = gpui_component::kbd::Kbd::format(&s).replace('⎋', "Esc");
            assert_eq!(Kbd::new(s.clone()).label().as_ref(), theirs, "{s:?}");
            record.check(format!("{s:?}"), &theirs);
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

fn close(a: Hsla, b: Hsla) -> bool {
    [(a.h, b.h), (a.s, b.s), (a.l, b.l), (a.a, b.a)]
        .iter()
        .all(|(x, y)| (x - y).abs() <= 1e-6)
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
    // Exact values: ours matches them to 1e-6, not bit for bit, so the check reads them back with that tolerance.
    let exact = |c: Hsla| format!("{} {} {} {}", c.h, c.s, c.l, c.a);
    for &a in &colors {
        for &b in &colors {
            for factor in [-0.5, 0., 0.3, 0.55, 0.6, 0.7, 0.8, 1., 1.5] {
                let theirs = a.mix_oklab(b, factor);
                let ours = super::color::mix_oklab(a, b, factor);
                assert!(
                    close(theirs, ours),
                    "{a:?} x {b:?} @ {factor}: {theirs:?} vs {ours:?}"
                );
                record.check(format!("{a:?} x {b:?} @ {factor}"), exact(theirs));
                compared += 1;
            }
        }
    }
    assert_eq!(compared, 9 * 9 * 9);
    record.finish();
}

/// The caret blinks every 500 ms and holds still after 5 s, as the gpui-component policy it replaced did, and the
/// bridge hands gpui-component's inputs the same policy.
#[test]
fn caret_blink_policy_is_unchanged() {
    let before = gpui_component::input::CursorBlink::blinking(Duration::from_millis(500))
        .with_idle_timeout(Duration::from_secs(5));
    let bridged = super::theme_bridge::cursor_blink(CURSOR_BLINK);
    assert_eq!(bridged, before);
    assert_eq!(before.interval(), Some(CURSOR_BLINK.phase));
    assert_eq!(before.idle_timeout(), Some(CURSOR_BLINK.idle));
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    record.check("interval", format!("{:?}", before.interval()));
    record.check("idle", format!("{:?}", before.idle_timeout()));
    record.finish();
}

type Seen = Rc<Cell<Option<Bounds<Pixels>>>>;

struct Probes {
    ours: Seen,
    theirs: Seen,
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
        let (ours, theirs) = (self.ours.clone(), self.theirs.clone());
        div()
            .flex()
            .flex_col()
            .p(px(5.))
            .child(parent("ours").child(super::on_prepaint(move |b, _, _| ours.set(Some(b)))))
            .child(parent("theirs").on_prepaint(move |b, _, _| theirs.set(Some(b))))
    }
}

/// Our prepaint probe reports its parent's box inside the border (padding included), as gpui-base's did.
#[gpui::test]
fn on_prepaint_reports_the_parent_bounds(cx: &mut TestAppContext) {
    let (ours, theirs) = (Seen::default(), Seen::default());
    let (o, t) = (ours.clone(), theirs.clone());
    let (_, cx) = cx.add_window_view(|_, _| Probes { ours: o, theirs: t });
    cx.run_until_parked();
    let ours = ours.get().expect("ours ran at prepaint");
    let theirs = theirs.get().expect("theirs ran at prepaint");
    let mut parent = |name| cx.debug_bounds(name).expect("parent drawn");
    let (our_parent, their_parent) = (parent("ours"), parent("theirs"));
    assert_eq!(ours.size, theirs.size);
    assert_eq!(
        ours.origin - our_parent.origin,
        theirs.origin - their_parent.origin
    );
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    record.check("size", format!("{:?}", theirs.size));
    record.check(
        "offset",
        format!("{:?}", theirs.origin - their_parent.origin),
    );
    record.finish();
    // 170 x 45 less the 2 px border on each side.
    assert_eq!(ours.size, gpui::size(px(166.), px(41.)));
    assert_eq!(ours.origin - our_parent.origin, gpui::point(px(2.), px(2.)));
}
