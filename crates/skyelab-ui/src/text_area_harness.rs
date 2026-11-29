//! Own UI kit, stage 6b (.agent/plans/2026-11-29-own-ui-kit-text-areas-6b.md): the window the text area acceptance
//! tests type into. One multi-line field, ours (`ui::TextField` over a `ui::TextInput` with `auto_grow`) or today's
//! (gpui-component's `Textarea`), drawn at the app's 14 px rem at the window's top left, so the same window point
//! means the same place in both. A parent around it counts the keys and wheel turns that reach it.

use crate::{self as ui, Size, TextField, TextInput, TextInputEvent};
use gpui::{
    AnyElement, AppContext as _, Bounds, Context, Entity, EntityInputHandler as _, Focusable as _,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Pixels, Render,
    Styled as _, Subscription, TestAppContext, VisualTestContext, Window, div, point, px,
};
use gpui_component::Sizable as _;
use gpui_component::input::{Textarea, TextareaState};
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
};

// What the parent binds in its own `AreaParent` context, for every key a test asks it to watch.
gpui::actions!(text_area_harness, [Passed]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Engine {
    Ours,
    Theirs,
}

#[derive(Clone, Debug)]
pub(super) struct Spec {
    pub engine: Engine,
    pub width: f32,
    pub small: bool,
    pub rows: (usize, usize),
    pub submit: bool,
    pub disabled: bool,
    pub text: String,
    pub placeholder: &'static str,
    pub label: &'static str,
}

impl Spec {
    /// A 200 px, small, 2-to-6-row field of `engine` holding `text`.
    pub fn new(engine: Engine, text: &str) -> Self {
        Self {
            engine,
            width: 200.,
            small: true,
            rows: (2, 6),
            submit: false,
            disabled: false,
            text: text.to_owned(),
            placeholder: "",
            label: "Area",
        }
    }
}

pub(super) enum Field {
    Ours(Entity<TextInput>),
    Theirs(Entity<TextareaState>),
}

pub(super) struct Area {
    pub field: Field,
    pub spec: Spec,
    pub events: Rc<RefCell<Vec<TextInputEvent>>>,
    /// `Passed` actions the parent handled.
    pub passed: Rc<Cell<usize>>,
    /// Wheel turns that reached the parent.
    pub wheels: Rc<Cell<usize>>,
    _sub: Option<Subscription>,
}

impl Render for Area {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        let (passed, wheels) = (self.passed.clone(), self.wheels.clone());
        let field: AnyElement = match &self.field {
            Field::Ours(input) => {
                let f = TextField::new(input)
                    .accessibility_label(self.spec.label)
                    .disabled(self.spec.disabled);
                if self.spec.small {
                    f.small().into_any_element()
                } else {
                    f.with_size(Size::Md).into_any_element()
                }
            }
            Field::Theirs(state) => {
                let t = Textarea::new(state)
                    .aria_label(self.spec.label)
                    .disabled(self.spec.disabled);
                if self.spec.small {
                    t.small().into_any_element()
                } else {
                    t.into_any_element()
                }
            }
        };
        div()
            .id("area-parent")
            .key_context("AreaParent")
            .on_action(move |_: &Passed, _, _| passed.set(passed.get() + 1))
            .on_scroll(move |_, _, _| wheels.set(wheels.get() + 1))
            .size_full()
            .child(
                div()
                    .debug_selector(|| "area-field".into())
                    .w(px(self.spec.width))
                    .child(field),
            )
    }
}

impl Area {
    fn new(spec: Spec, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let events: Rc<RefCell<Vec<TextInputEvent>>> = Rc::default();
        let (min, max) = spec.rows;
        let (field, sub) = match spec.engine {
            Engine::Ours => {
                let input = cx.new(|cx| {
                    TextInput::new(window, cx)
                        .auto_grow(min, max)
                        .submit_on_enter(spec.submit)
                        .placeholder(spec.placeholder)
                });
                input.update(cx, |i, cx| i.set_value(&spec.text, window, cx));
                let log = events.clone();
                let sub = cx.subscribe_in(&input, window, move |_, _, e: &TextInputEvent, _, _| {
                    log.borrow_mut().push(e.clone());
                });
                (Field::Ours(input), Some(sub))
            }
            Engine::Theirs => {
                let state = cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .auto_grow(min, max)
                        .submit_on_enter(spec.submit)
                        .placeholder(spec.placeholder)
                });
                state.update(cx, |s, cx| s.set_value(spec.text.clone(), window, cx));
                (Field::Theirs(state), None)
            }
        };
        Self {
            field,
            spec,
            events,
            passed: Rc::default(),
            wheels: Rc::default(),
            _sub: sub,
        }
    }
}

/// The parent's binding for each of `keys`, so a test sees which ones the field leaves to it.
pub(super) fn watch(cx: &mut TestAppContext, keys: &[&str]) {
    let bindings: Vec<_> = keys
        .iter()
        // A binding keeps its keystroke text for the app's life.
        .map(|k| {
            KeyBinding::new(
                Box::leak(k.to_string().into_boxed_str()),
                Passed,
                Some("AreaParent"),
            )
        })
        .collect();
    cx.update(|cx| cx.bind_keys(bindings));
}

/// A window holding `spec`'s field, focused, the caret where `set_value` left it (the end).
pub(super) fn open(cx: &mut TestAppContext, spec: Spec) -> (Entity<Area>, &mut VisualTestContext) {
    ui::button_test::setup(cx);
    let made: Rc<RefCell<Option<Entity<Area>>>> = Rc::default();
    let out = made.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| Area::new(spec, window, cx));
        *out.borrow_mut() = Some(view.clone());
        ui::window_root(view.into(), window, cx)
    });
    let view = made.take().expect("made with the window");
    vcx.update(|window, _| window.activate_window());
    vcx.run_until_parked();
    let focus = view.read_with(vcx, |a, cx| match &a.field {
        Field::Ours(i) => i.focus_handle(cx),
        Field::Theirs(s) => s.focus_handle(cx),
    });
    vcx.update(|window, cx| window.focus(&focus, cx));
    vcx.run_until_parked();
    view.read_with(vcx, |a, _| a.events.borrow_mut().clear());
    (view, vcx)
}

pub(super) fn ours(view: &Entity<Area>, vcx: &mut VisualTestContext) -> Entity<TextInput> {
    view.read_with(vcx, |a, _| match &a.field {
        Field::Ours(i) => i.clone(),
        Field::Theirs(_) => panic!("our field"),
    })
}

pub(super) fn value(view: &Entity<Area>, vcx: &mut VisualTestContext) -> String {
    view.read_with(vcx, |a, cx| match &a.field {
        Field::Ours(i) => i.read(cx).value().to_string(),
        Field::Theirs(s) => s.read(cx).value().to_string(),
    })
}

/// The selection as (anchor, head), in bytes.
pub(super) fn selection(view: &Entity<Area>, vcx: &mut VisualTestContext) -> (usize, usize) {
    view.read_with(vcx, |a, cx| match &a.field {
        Field::Ours(i) => {
            let i = i.read(cx);
            let r = i.selected_range();
            if i.cursor() == r.start {
                (r.end, r.start)
            } else {
                (r.start, r.end)
            }
        }
        Field::Theirs(s) => {
            let s = s.read(cx);
            let r = s.selected_range();
            if s.is_selection_reversed() {
                (r.end, r.start)
            } else {
                (r.start, r.end)
            }
        }
    })
}

pub(super) fn events(view: &Entity<Area>, vcx: &mut VisualTestContext) -> Vec<TextInputEvent> {
    view.read_with(vcx, |a, _| a.events.borrow_mut().drain(..).collect())
}

pub(super) fn passed(view: &Entity<Area>, vcx: &mut VisualTestContext) -> usize {
    view.read_with(vcx, |a, _| a.passed.replace(0))
}

/// The field's box in the window.
pub(super) fn box_bounds(vcx: &mut VisualTestContext) -> Bounds<Pixels> {
    vcx.run_until_parked();
    vcx.debug_bounds("area-field").expect("the field is drawn")
}

/// Where the UTF-16 `range` is drawn, relative to the text's origin, as the platform's input method asks either
/// engine: theirs answers from the element bounds it is given (here the origin), ours in window coordinates.
pub(super) fn bounds_of(
    view: &Entity<Area>,
    vcx: &mut VisualTestContext,
    range: Range<usize>,
) -> Bounds<Pixels> {
    let field = view.read_with(vcx, |a, _| match &a.field {
        Field::Ours(i) => Field::Ours(i.clone()),
        Field::Theirs(s) => Field::Theirs(s.clone()),
    });
    vcx.run_until_parked();
    let none = Bounds::default();
    let b = vcx.update(|window, cx| match field {
        Field::Ours(i) => i.update(cx, |i, cx| {
            let origin = i.text_bounds().expect("drawn").origin;
            let b = i.bounds_for_range(range.clone(), none, window, cx)?;
            Some(Bounds::new(
                point(b.left() - origin.x, b.top() - origin.y),
                b.size,
            ))
        }),
        Field::Theirs(s) => s.update(cx, |s, cx| {
            s.bounds_for_range(range.clone(), none, window, cx)
        }),
    });
    // To 1/100 px: ours is measured in the window and moved back by the text's origin.
    let r = |p: Pixels| px((f32::from(p) * 100.).round() / 100.);
    let b = b.unwrap_or_else(|| panic!("{range:?} was drawn"));
    Bounds::new(
        point(r(b.left()), r(b.top())),
        gpui::size(r(b.size.width), r(b.size.height)),
    )
}

/// The window point `at` (relative to the text's origin) of a field drawn by `view`: the box plus its border and
/// padding (1 px, then 8 by 2 small or 10 by 8 default, gpui-component's textarea insets).
pub(super) fn window_point(
    view: &Entity<Area>,
    vcx: &mut VisualTestContext,
    at: gpui::Point<Pixels>,
) -> gpui::Point<Pixels> {
    let small = view.read_with(vcx, |a, _| a.spec.small);
    let (x, y) = if small { (9., 3.) } else { (11., 9.) };
    let b = box_bounds(vcx);
    point(b.left() + px(x) + at.x, b.top() + px(y) + at.y)
}

/// The platform's command key plus `k` (`cmd-` on macOS, `ctrl-` elsewhere).
pub(super) fn cmd(k: &str) -> String {
    format!(
        "{}-{k}",
        if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        }
    )
}

/// The word-move modifier plus `k` (`alt-` on macOS, `ctrl-` elsewhere).
pub(super) fn word(k: &str) -> String {
    format!(
        "{}-{k}",
        if cfg!(target_os = "macos") {
            "alt"
        } else {
            "ctrl"
        }
    )
}

/// To the text's start or end: `cmd-up`/`cmd-down` on macOS, `ctrl-home`/`ctrl-end` elsewhere.
/// Redo: gpui-base binds only cmd-shift-z on macOS and only ctrl-y elsewhere (ours takes ctrl-shift-z there too).
pub(super) fn redo() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd-shift-z"
    } else {
        "ctrl-y"
    }
}

pub(super) fn to_start() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd-up"
    } else {
        "ctrl-home"
    }
}

pub(super) fn to_end() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd-down"
    } else {
        "ctrl-end"
    }
}
