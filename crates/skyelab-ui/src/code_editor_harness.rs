//! Own UI kit, stage 6d-1 (.agent/plans/2026-11-29-own-ui-kit-code-editor-6d1.md): the window the code editor
//! acceptance tests use. One code editor, ours (`ui::CodeEditor` over a `ui::TextInput` in code mode), drawn at the
//! app's 14 px rem at the window's top left in a box of the spec's size. A parent around it counts the keys that
//! reach it. Stage 8j-1 froze what the old reference editor did into `tests/frozen/` (`test_support::frozen`).

use crate::{self as ui, CodeEditor, TextInput, TextInputEvent};
use gpui::{
    AnyElement, AppContext as _, Bounds, Context, Entity, EntityInputHandler as _, Focusable as _,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Pixels, Render,
    Styled as _, Subscription, TestAppContext, VisualTestContext, Window, div, px,
};
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
};

gpui::actions!(code_editor_harness, [Passed]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Engine {
    Ours,
}

#[derive(Clone, Debug)]
pub(super) struct Spec {
    pub engine: Engine,
    pub width: f32,
    pub height: f32,
    pub text: String,
    /// As `ui::syntax::language` gives it: `rs`, `py`, `` for none.
    pub language: &'static str,
    pub read_only: bool,
}

impl Spec {
    /// A 480 by 320 px, editable Rust editor of `engine` holding `text`.
    pub fn new(engine: Engine, text: &str) -> Self {
        Self {
            engine,
            width: 480.,
            height: 320.,
            text: text.to_owned(),
            language: "rs",
            read_only: false,
        }
    }
}

pub(super) enum Field {
    Ours(Entity<TextInput>),
}

impl Field {
    pub(super) fn clone_handle(&self) -> Field {
        let Field::Ours(i) = self;
        Field::Ours(i.clone())
    }
}

pub(super) struct Host {
    pub field: Field,
    pub spec: Spec,
    pub events: Rc<RefCell<Vec<TextInputEvent>>>,
    /// `Passed` actions the parent handled.
    pub passed: Rc<Cell<usize>>,
    _sub: Option<Subscription>,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        let passed = self.passed.clone();
        let Field::Ours(input) = &self.field;
        let field: AnyElement = CodeEditor::new(input)
            .read_only(self.spec.read_only)
            .accessibility_label("Code")
            .into_any_element();
        div()
            .id("code-parent")
            .key_context("CodeParent")
            .on_action(move |_: &Passed, _, _| passed.set(passed.get() + 1))
            .size_full()
            .child(
                div()
                    .debug_selector(|| "code-field".into())
                    .w(px(self.spec.width))
                    .h(px(self.spec.height))
                    .child(field),
            )
    }
}

impl Host {
    fn new(spec: Spec, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let events: Rc<RefCell<Vec<TextInputEvent>>> = Rc::default();
        let (field, sub) = match spec.engine {
            Engine::Ours => {
                let input = cx.new(|cx| TextInput::new(window, cx).code_editor());
                input.update(cx, |i, cx| {
                    i.set_language(spec.language, cx);
                    i.set_value(&spec.text, window, cx);
                    i.set_cursor_line(0, window, cx);
                });
                let log = events.clone();
                let sub = cx.subscribe_in(&input, window, move |_, _, e: &TextInputEvent, _, _| {
                    log.borrow_mut().push(e.clone());
                });
                (Field::Ours(input), Some(sub))
            }
        };
        Self {
            field,
            spec,
            events,
            passed: Rc::default(),
            _sub: sub,
        }
    }
}

/// The parent's binding for each of `keys`, so a test sees which ones the editor leaves to it.
pub(super) fn watch(cx: &mut TestAppContext, keys: &[&str]) {
    let bindings: Vec<_> = keys
        .iter()
        // A binding keeps its keystroke text for the app's life.
        .map(|k| {
            KeyBinding::new(
                Box::leak(k.to_string().into_boxed_str()),
                Passed,
                Some("CodeParent"),
            )
        })
        .collect();
    cx.update(|cx| cx.bind_keys(bindings));
}

/// A window holding `spec`'s editor, focused, the caret at the text's start.
pub(super) fn open(cx: &mut TestAppContext, spec: Spec) -> (Entity<Host>, &mut VisualTestContext) {
    ui::button_test::setup(cx);
    let made: Rc<RefCell<Option<Entity<Host>>>> = Rc::default();
    let out = made.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| Host::new(spec, window, cx));
        *out.borrow_mut() = Some(view.clone());
        ui::window_root(view.into(), window, cx)
    });
    let view = made.take().expect("made with the window");
    vcx.update(|window, _| window.activate_window());
    vcx.run_until_parked();
    let focus = view.read_with(vcx, |h, cx| {
        let Field::Ours(i) = &h.field;
        i.focus_handle(cx)
    });
    vcx.update(|window, cx| window.focus(&focus, cx));
    vcx.run_until_parked();
    view.read_with(vcx, |h, _| h.events.borrow_mut().clear());
    (view, vcx)
}

pub(super) fn ours(view: &Entity<Host>, vcx: &mut VisualTestContext) -> Entity<TextInput> {
    view.read_with(vcx, |h, _| {
        let Field::Ours(i) = &h.field;
        i.clone()
    })
}

pub(super) fn value(view: &Entity<Host>, vcx: &mut VisualTestContext) -> String {
    view.read_with(vcx, |h, cx| match &h.field {
        Field::Ours(i) => i.read(cx).value().to_string(),
    })
}

/// The selection as (anchor, head), in bytes.
pub(super) fn selection(view: &Entity<Host>, vcx: &mut VisualTestContext) -> (usize, usize) {
    view.read_with(vcx, |h, cx| match &h.field {
        Field::Ours(i) => {
            let i = i.read(cx);
            let r = i.selected_range();
            if i.cursor() == r.start {
                (r.end, r.start)
            } else {
                (r.start, r.end)
            }
        }
    })
}

/// The caret's line, 0-based (the macOS-only real-text test reads it).
#[cfg(target_os = "macos")]
pub(super) fn caret_line(view: &Entity<Host>, vcx: &mut VisualTestContext) -> usize {
    view.read_with(vcx, |h, cx| match &h.field {
        Field::Ours(i) => i.read(cx).cursor_line(),
    })
}

/// Puts the caret at the start of `line` (0-based), scrolled into view, as the preview's "open at line" does.
pub(super) fn go_to_line(view: &Entity<Host>, vcx: &mut VisualTestContext, line: usize) {
    let field = view.read_with(vcx, |h, _| h.field.clone_handle());
    vcx.update(|window, cx| match field {
        Field::Ours(i) => i.update(cx, |i, cx| i.set_cursor_line(line, window, cx)),
    });
    vcx.run_until_parked();
}

pub(super) fn events(view: &Entity<Host>, vcx: &mut VisualTestContext) -> Vec<TextInputEvent> {
    view.read_with(vcx, |h, _| h.events.borrow_mut().drain(..).collect())
}

pub(super) fn passed(view: &Entity<Host>, vcx: &mut VisualTestContext) -> usize {
    view.read_with(vcx, |h, _| h.passed.replace(0))
}

/// The editor's box in the window.
pub(super) fn box_bounds(vcx: &mut VisualTestContext) -> Bounds<Pixels> {
    vcx.run_until_parked();
    vcx.debug_bounds("code-field").expect("the editor is drawn")
}

/// Where the UTF-16 `range` is drawn in the window, rounded to 1/100 px, as the platform's input method asks it (in
/// window coordinates).
pub(super) fn bounds_of(
    view: &Entity<Host>,
    vcx: &mut VisualTestContext,
    range: Range<usize>,
) -> Option<Bounds<Pixels>> {
    let field = view.read_with(vcx, |h, _| h.field.clone_handle());
    let given = box_bounds(vcx);
    let b = vcx.update(|window, cx| match field {
        Field::Ours(i) => i.update(cx, |i, cx| i.bounds_for_range(range, given, window, cx)),
    })?;
    let r = |p: Pixels| px((f32::from(p) * 100.).round() / 100.);
    Some(Bounds::new(
        gpui::point(r(b.left()), r(b.top())),
        gpui::size(r(b.size.width), r(b.size.height)),
    ))
}

/// The platform's command key plus `k` (`cmd-` on macOS, `ctrl-` elsewhere).
pub(super) fn cmd(k: &str) -> String {
    let m = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    format!("{m}-{k}")
}

/// `n` lines of Rust-looking code, each holding its own number so no two are alike.
pub(super) fn code_lines(n: usize) -> String {
    (0..n)
        .map(|i| match i % 4 {
            0 => format!("fn f{i}(a: u32) -> u32 {{"),
            1 => format!("    let s = \"text {i}\"; // note {i}"),
            2 => format!("    a + {i}"),
            _ => format!("}} // end {i}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}
