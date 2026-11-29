//! Own UI kit, stage 8d (.agent/plans/2026-11-29-own-ui-kit-button-behavior.md), criteria 1 and 2: our headless
//! `ui::Pressable` behaves as gpui-base's headless `Button` did under the same styles. Each case runs one input script
//! (pointer, Enter/Space key down and up, Tab/Shift-Tab, disabling itself while focused) in a window of each, at the
//! app's 14 px rem, and the two behavior tables must be equal row for row.

use super::Pressable;
use gpui::{
    ClickEvent, Context, Element as _, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    KeyUpEvent, Keystroke, Modifiers, MouseButton, ParentElement as _, Pixels, Point,
    Refineable as _, Render, RenderOnce as _, Role, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, VisualTestContext, Window, accesskit, canvas, div, point,
    prelude::FluentBuilder as _, px,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone, Copy, Debug)]
struct Case {
    disabled: bool,
    /// `on_any_mouse_down(prevent_default)`, as every SkyeLab caller adds: a press keeps focus where it was.
    keep_focus: bool,
    /// A caller-owned focus handle (`track_focus`), as `settings::scroll::track_button` gives.
    provided: bool,
    tab_stop: bool,
    /// `ui::Button`'s loading guard: mouse down and click stop propagation.
    inert: bool,
    /// The click disables the button (a Save that greys out while it runs).
    disable_on_click: bool,
    role: Option<Role>,
    /// Run the keyboard steps before the pointer steps, so a key press (not a click) is what disables it.
    keys_first: bool,
    /// 0: the defaults stand. 1: the caller overrides them (a theme card's column, a switch's start). 2: built as
    /// `ui::Button` builds it: the caller's style taken out, ours set, the caller's refined back on. 3: sized by
    /// its content, so its line height shows.
    geometry: u8,
}

struct Rig {
    theirs: bool,
    case: Case,
    disabled: bool,
    handle: gpui::FocusHandle,
    log: Rc<RefCell<Vec<String>>>,
    color: Rc<Cell<Option<Hsla>>>,
    child: Rc<Cell<Option<gpui::Bounds<Pixels>>>>,
}

fn name(c: Option<Hsla>) -> String {
    match c {
        Some(c) if c == gpui::red() => "rest".into(),
        Some(c) if c == gpui::green() => "hover".into(),
        Some(c) if c == gpui::blue() => "active".into(),
        Some(c) if c == gpui::yellow() => "focus-visible".into(),
        other => format!("{other:?}"),
    }
}

/// One builder chain, spelled once and applied to either type (they share these method names).
macro_rules! side {
    (plain $ty:path, $id:literal, $log:expr) => {{
        let log = $log.clone();
        <$ty>::new($id)
            .accessibility_label($id)
            .h_8()
            .w_16()
            .on_click(move |_, _, _| log.borrow_mut().push(format!("{} click", $id)))
    }};
    (subject $ty:path, $rig:expr, $cx:expr) => {{
        let rig: &Rig = $rig;
        let case = rig.case;
        let (log, color, handle) = (rig.log.clone(), rig.color.clone(), rig.handle.clone());
        let child = rig.child.clone();
        <$ty>::new("subject")
            .disabled(rig.disabled)
            .tab_stop(case.tab_stop)
            .when_some(case.role, |b, r| b.role(r))
            .accessibility_label("Subject")
            .when(case.provided, |b| b.track_focus(&handle))
            .h_8()
            .px_2()
            .gap_1()
            .rounded_md()
            .border_1()
            .text_color(gpui::red())
            .hover(|s| s.text_color(gpui::green()))
            .active(|s| s.text_color(gpui::blue()))
            .focus_visible(|s| s.text_color(gpui::yellow()))
            .cursor_pointer()
            .when(case.geometry == 1, |b| {
                b.flex_col()
                    .items_start()
                    .justify_start()
                    .line_height(px(24.))
            })
            .when(case.geometry == 2, |b| b.items_start())
            .when(case.geometry == 3, |b| b.h_auto())
            .map(|mut b| {
                if case.geometry != 2 {
                    return b;
                }
                let caller = std::mem::take(b.style());
                let mut b = b.h_10().w_24().px_3().justify_end();
                b.style().refine(&caller);
                b
            })
            .when(case.keep_focus, |b| {
                b.on_any_mouse_down(|_, window, _| window.prevent_default())
            })
            .when(case.inert, |b| {
                b.on_any_mouse_down(|_, _, cx| cx.stop_propagation())
            })
            .child("Label")
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        color.set(Some(window.text_style().color));
                        child.set(Some(bounds));
                    },
                )
                .size_4(),
            )
            .on_click($cx.listener(move |this, e: &ClickEvent, _, cx| {
                let kind = if matches!(e, ClickEvent::Keyboard(_)) {
                    "key"
                } else {
                    "mouse"
                };
                log.borrow_mut().push(format!("subject click ({kind})"));
                if case.inert {
                    cx.stop_propagation();
                }
                if case.disable_on_click {
                    this.disabled = true;
                    cx.notify();
                }
            }))
    }};
}

impl Render for Rig {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The app's rem (14 px), as its window root sets it from the theme (lesson 121).
        window.set_rem_size(super::theme::Theme::global(cx).font_size);
        let parent = self.log.clone();
        let row = div()
            .id("row")
            .tab_group()
            .flex()
            // Not stretched, so a content-sized subject shows its own height.
            .items_start()
            .gap_2()
            .p_4()
            .size_full()
            .on_click(move |_, _, _| parent.borrow_mut().push("parent click".into()));
        if self.theirs {
            row.child(side!(plain gpui_base::Button, "before", self.log))
                .child(side!(subject gpui_base::Button, self, cx))
                .child(side!(plain gpui_base::Button, "after", self.log))
        } else {
            row.child(side!(plain Pressable, "before", self.log))
                .child(side!(subject Pressable, self, cx))
                .child(side!(plain Pressable, "after", self.log))
        }
    }
}

fn redraw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

/// A real key press: GPUI's keyboard click fires on the key-up (`simulate_keystrokes` sends only the down).
fn key(cx: &mut VisualTestContext, key: &str, down: bool) {
    let keystroke = cx.update(|_, cx| {
        Keystroke::parse_with_os(key, cx.platform_info().os).expect("a plain key parses")
    });
    if down {
        cx.simulate_event(KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: false,
        });
    } else {
        cx.simulate_event(KeyUpEvent { keystroke });
    }
    redraw(cx);
}

fn snap(
    cx: &mut VisualTestContext,
    id: &'static str,
) -> Option<crate::test_support::reference::ElementSnapshot> {
    cx.update(|window, _| crate::test_support::reference::find(window, &[], &id.into()))
}

/// One row of the table: what the step logged, who has focus, the subject's color and its snapshot facts.
fn row(step: &str, cx: &mut VisualTestContext, view: &gpui::Entity<Rig>) -> String {
    redraw(cx);
    let (log, color, child) = cx.update(|_, cx| {
        let rig = view.read(cx);
        let log = rig.log.borrow_mut().drain(..).collect::<Vec<_>>();
        (log, rig.color.get(), rig.child.get())
    });
    let focus: Vec<_> = ["before", "subject", "after"]
        .into_iter()
        .filter(|id| snap(cx, id).and_then(|s| s.focused()) == Some(true))
        .collect();
    // The focused handle as the focus map holds it: a disabled button that keeps focus must not stay a tab stop.
    let tab_stop = cx.update(|window, cx| window.focused(cx).map(|f| f.tab_stop));
    let s = snap(cx, "subject").expect("the subject is observed");
    format!(
        "{step}: log {log:?}, focus {focus:?}, color {}, role {:?}, label {:?}, disabled {:?}, bounds {:?}, child {child:?}, focused tab stop {tab_stop:?}",
        name(color),
        s.role(),
        s.label(),
        s.disabled(),
        s.bounds(),
    )
}

type View = gpui::Entity<Rig>;

fn pointer(
    cx: &mut VisualTestContext,
    view: &View,
    out: &mut Vec<String>,
    subject: Point<Pixels>,
    off: Point<Pixels>,
) {
    cx.simulate_mouse_move(subject, None, Modifiers::none());
    out.push(row("hover", cx, view));
    cx.simulate_mouse_down(subject, MouseButton::Left, Modifiers::none());
    out.push(row("left down", cx, view));
    cx.simulate_mouse_up(subject, MouseButton::Left, Modifiers::none());
    out.push(row("left up", cx, view));
    cx.simulate_mouse_move(off, None, Modifiers::none());
    out.push(row("pointer off", cx, view));
    cx.simulate_mouse_down(subject, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(subject, MouseButton::Right, Modifiers::none());
    out.push(row("right click", cx, view));
    cx.simulate_click(subject, Modifiers::none());
    out.push(row("click", cx, view));
}

fn keys(
    cx: &mut VisualTestContext,
    view: &View,
    out: &mut Vec<String>,
    before: Point<Pixels>,
    off: Point<Pixels>,
) {
    cx.simulate_click(before, Modifiers::none());
    cx.simulate_mouse_move(off, None, Modifiers::none());
    out.push(row("click before", cx, view));
    cx.update(|window, cx| window.focus_next(cx));
    out.push(row("tab", cx, view));
    key(cx, "enter", true);
    out.push(row("enter down", cx, view));
    key(cx, "enter", false);
    out.push(row("enter up", cx, view));
    key(cx, "space", true);
    out.push(row("space down", cx, view));
    key(cx, "space", false);
    out.push(row("space up", cx, view));
    key(cx, "enter", true);
    key(cx, "enter", false);
    out.push(row("enter again", cx, view));
    cx.update(|window, cx| window.focus_next(cx));
    out.push(row("tab", cx, view));
    cx.update(|window, cx| window.focus_prev(cx));
    out.push(row("shift-tab", cx, view));
    cx.update(|window, cx| window.focus_prev(cx));
    out.push(row("shift-tab", cx, view));
    cx.update(|window, cx| window.focus_next(cx));
    out.push(row("tab", cx, view));
}

fn table(cx: &mut TestAppContext, theirs: bool, case: Case) -> Vec<String> {
    let (view, cx) = cx.add_window_view(move |_, cx| Rig {
        theirs,
        case,
        disabled: case.disabled,
        handle: cx.focus_handle(),
        log: Rc::default(),
        color: Rc::default(),
        child: Rc::default(),
    });
    let mut out = vec![row("first frame", cx, &view)];
    let at = |cx: &mut VisualTestContext, id| snap(cx, id).expect("drawn").bounds().center();
    let subject = at(cx, "subject");
    let before = at(cx, "before");
    let off = point(px(4.), px(200.));
    if case.keys_first {
        keys(cx, &view, &mut out, before, off);
        pointer(cx, &view, &mut out, subject, off);
    } else {
        pointer(cx, &view, &mut out, subject, off);
        keys(cx, &view, &mut out, before, off);
    }
    view.update(cx, |rig, cx| {
        rig.disabled = !rig.disabled;
        cx.notify();
    });
    out.push(row("disabled flipped", cx, &view));
    cx.update(|window, cx| window.focus_next(cx));
    out.push(row("tab", cx, &view));
    cx.update(|window, cx| window.focus_prev(cx));
    out.push(row("shift-tab", cx, &view));
    key(cx, "space", true);
    key(cx, "space", false);
    out.push(row("space", cx, &view));
    cx.simulate_click(subject, Modifiers::none());
    out.push(row("click", cx, &view));
    out
}

fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    for bits in 0..128u32 {
        let on = |b: u32| bits & (1 << b) != 0;
        out.push(Case {
            disabled: on(0),
            keep_focus: on(1),
            provided: on(2),
            tab_stop: !on(3),
            inert: on(4),
            disable_on_click: on(5),
            role: None,
            keys_first: on(6),
            geometry: 0,
        });
    }
    for geometry in [1, 2, 3] {
        for bits in 0..8u32 {
            let on = |b: u32| bits & (1 << b) != 0;
            out.push(Case {
                disabled: on(0),
                keep_focus: on(1),
                provided: on(2),
                tab_stop: true,
                inert: false,
                disable_on_click: false,
                role: None,
                keys_first: false,
                geometry,
            });
        }
    }
    for role in [Role::RadioButton, Role::Tab, Role::Switch, Role::CheckBox] {
        out.push(Case {
            disabled: false,
            keep_focus: true,
            provided: true,
            tab_stop: true,
            inert: false,
            disable_on_click: false,
            role: Some(role),
            keys_first: false,
            geometry: 0,
        });
    }
    out
}

#[gpui::test]
fn ours_behaves_as_gpui_base_s_headless_button(cx: &mut TestAppContext) {
    super::button_test::setup(cx);
    let mut keyboard_clicks = 0;
    assert_eq!(cases().len(), 156);
    let mut rows = 0;
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for case in cases() {
        let theirs = table(cx, true, case);
        let ours = table(cx, false, case);
        keyboard_clicks += theirs.iter().filter(|r| r.contains("(key)")).count();
        for (i, (a, b)) in theirs.iter().zip(&ours).enumerate() {
            assert_eq!(a, b, "{case:?}\ntheirs: {theirs:#?}");
            record.check(format!("{case:?} {i}"), a);
        }
        assert_eq!(theirs.len(), ours.len(), "{case:?}");
        rows += theirs.len();
    }
    // The script must reach Enter/Space activation at all, or equal tables prove nothing about the keyboard.
    assert!(keyboard_clicks > 0, "no case fired a keyboard click");
    assert_eq!(rows, 156 * 23);
    record.finish();
}

type Node = (Role, Option<String>, bool, bool, bool);

fn node(element: impl IntoElement) -> Node {
    let element = element.into_element();
    let mut node = accesskit::Node::new(element.a11y_role().unwrap_or(Role::Unknown));
    element.write_a11y_info(&mut node);
    (
        node.role(),
        node.label().map(str::to_owned),
        node.is_disabled(),
        node.supports_action(accesskit::Action::Click),
        node.supports_action(accesskit::Action::Focus),
    )
}

macro_rules! probe {
    ($ty:path, $disabled:expr, $role:expr, $click:expr, $window:expr, $cx:expr) => {
        node(
            <$ty>::new("probe")
                .disabled($disabled)
                .when_some($role, |b, r| b.role(r))
                .accessibility_label("Save")
                .when($click, |b| b.on_click(|_, _, _| {}))
                .render($window, $cx),
        )
    };
}

struct A11yProbe(Rc<RefCell<Vec<(Node, Node)>>>);

impl Render for A11yProbe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let out = self.0.clone();
        canvas(
            move |_, window, cx| {
                let mut out = out.borrow_mut();
                out.clear();
                for disabled in [false, true] {
                    for click in [false, true] {
                        for role in [None, Some(Role::RadioButton), Some(Role::Tab)] {
                            let theirs =
                                probe!(gpui_base::Button, disabled, role, click, window, cx);
                            let ours = probe!(Pressable, disabled, role, click, window, cx);
                            out.push((theirs, ours));
                        }
                    }
                }
            },
            |_, _, _, _| {},
        )
        .size_full()
    }
}

#[gpui::test]
fn ours_writes_the_same_accessibility_node(cx: &mut TestAppContext) {
    super::button_test::setup(cx);
    let nodes: Rc<RefCell<Vec<(Node, Node)>>> = Rc::default();
    let n = nodes.clone();
    let (_, cx) = cx.add_window_view(move |_, _| A11yProbe(n));
    redraw(cx);
    let nodes = nodes.borrow();
    assert_eq!(nodes.len(), 12);
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (i, (theirs, ours)) in nodes.iter().enumerate() {
        assert_eq!(theirs, ours);
        record.check(i, format!("{theirs:?}"));
    }
    record.finish();
    // A disabled button is marked disabled and advertises no press; an enabled one with a click does.
    assert!(nodes.iter().any(|(t, _)| t.2 && !t.3));
    assert!(nodes.iter().any(|(t, _)| !t.2 && t.3));
}
