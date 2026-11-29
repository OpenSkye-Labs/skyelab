//! Own UI kit, stage 6c-1 (.agent/plans/2026-11-29-own-ui-kit-composer-6c1.md): the window the token tests type
//! into. One multi-line field with inline tokens (the composer's mention chips), ours (`ui::TextField` over a
//! `ui::TextInput`) or gpui-component's (`Textarea` over `TextareaState`), drawn at the app's 14 px rem at the
//! window's top left with the same chip renderer. A parent around it counts the keys that reach it.

use super::text_area_harness::Passed;
use crate::{
    self as ui, TextContent, TextField, TextInput, TextInputEvent, Token, TokenContext, h_flex,
};
use gpui::{
    AnyElement, App, AppContext as _, ClipboardItem, Context, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, Styled as _,
    Subscription, TestAppContext, VisualTestContext, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_component::Sizable as _;
use gpui_component::input::{InlineToken, InlineTokenContext, InputContent, Textarea, TextareaState};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    ops::Range,
    rc::Rc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Engine {
    Ours,
    Theirs,
}

/// What the renderer was told about one chip on the last frame, keyed by its start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Told {
    pub end: usize,
    pub selected: bool,
    pub line_height: Pixels,
    pub available_width: Pixels,
}

/// A chip's (start, end) bytes.
pub(super) type Chip = (usize, usize);

pub(super) type Hook = Rc<dyn Fn(&ClipboardItem) -> bool>;

#[derive(Clone)]
pub(super) struct Spec {
    pub engine: Engine,
    pub width: f32,
    pub text: String,
    /// Byte ranges of `text` drawn as chips; each chip's label is its text without the first character.
    pub chips: Vec<Chip>,
    pub read_only: bool,
    pub hook: Option<Hook>,
}

impl Spec {
    /// A 200 px, small, 2-to-6-row field of `engine` holding `text` with chips on `chips`.
    pub fn new(engine: Engine, text: &str, chips: &[Chip]) -> Self {
        Self {
            engine,
            width: 200.,
            text: text.to_owned(),
            chips: chips.to_vec(),
            read_only: false,
            hook: None,
        }
    }
}

/// The chip both engines draw, as `composer_mentions::chip` does: an icon-sized square and the label, one line
/// high, never wider than the row. Its debug selector is `chip-<start>`.
fn chip(start: usize, label: &str, selected: bool, line_height: Pixels, max: Pixels) -> AnyElement {
    h_flex()
        .debug_selector(move || format!("chip-{start}"))
        .h(line_height)
        .max_w(max)
        .gap(px(3.))
        .px(px(1.))
        .when(selected, |d| d.bg(gpui::red()))
        .child(div().size(px(14.)).flex_shrink_0().bg(gpui::blue()))
        .child(div().min_w_0().truncate().child(label.to_owned()))
        .into_any_element()
}

fn label(text: &str) -> String {
    text.chars().skip(1).collect()
}

pub(super) enum Field {
    Ours(Entity<TextInput>),
    Theirs(Entity<TextareaState>),
}

pub(super) struct Area {
    pub field: Field,
    pub spec: Spec,
    pub events: Rc<RefCell<Vec<TextInputEvent>>>,
    pub passed: Rc<Cell<usize>>,
    pub told: Rc<RefCell<BTreeMap<usize, Told>>>,
    pub pasted: Rc<RefCell<Vec<ClipboardItem>>>,
    _sub: Option<Subscription>,
}

impl Render for Area {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        let passed = self.passed.clone();
        let told = self.told.clone();
        told.borrow_mut().clear();
        let field: AnyElement = match &self.field {
            Field::Ours(input) => {
                let (hook, pasted) = (self.spec.hook.clone(), self.pasted.clone());
                TextField::new(input)
                    .small()
                    .accessibility_label("Area")
                    .read_only(self.spec.read_only)
                    .token(move |t: &TokenContext, _: &mut Window, _: &mut App| {
                        let r = t.range();
                        told.borrow_mut().insert(
                            r.start,
                            Told {
                                end: r.end,
                                selected: t.is_selected(),
                                line_height: t.line_height(),
                                available_width: t.available_width(),
                            },
                        );
                        chip(r.start, t.token().label(), t.is_selected(), t.line_height(), t.available_width())
                    })
                    .when_some(hook, |f, hook| {
                        f.on_paste(move |item: &ClipboardItem, _: &mut Window, _: &mut App| {
                            pasted.borrow_mut().push(item.clone());
                            hook(item)
                        })
                    })
                    .into_any_element()
            }
            Field::Theirs(state) => Textarea::new(state)
                .small()
                .aria_label("Area")
                .readonly(self.spec.read_only)
                .token(move |t: &InlineTokenContext, _: &mut Window, _: &mut App| {
                    let r = t.range();
                    told.borrow_mut().insert(
                        r.start,
                        Told {
                            end: r.end,
                            selected: t.is_selected(),
                            line_height: t.line_height(),
                            available_width: t.available_width(),
                        },
                    );
                    chip(r.start, t.token().label(), t.is_selected(), t.line_height(), t.available_width())
                })
                .into_any_element(),
        };
        div()
            .id("area-parent")
            .key_context("AreaParent")
            .on_action(move |_: &Passed, _, _| passed.set(passed.get() + 1))
            .size_full()
            .child(
                div()
                    .debug_selector(|| "area-field".into())
                    .w(px(self.spec.width))
                    .child(field),
            )
    }
}

/// `text` with chips on `chips` as our content.
pub(super) fn our_content(text: &str, chips: &[Chip]) -> TextContent {
    chips.iter().map(|&(a, b)| a..b).fold(TextContent::new(text), |c, r| {
        let t = &text[r.clone()];
        c.with_token(r.clone(), Token::new(t).with_label(label(t)))
            .expect("a valid chip")
    })
}

fn their_content(text: &str, chips: &[Chip]) -> InputContent {
    chips.iter().map(|&(a, b)| a..b).fold(InputContent::new(text.to_owned()), |c, r| {
        let t = &text[r.clone()];
        c.with_token(r.clone(), InlineToken::new(t.to_owned(), t.to_owned()).with_label(label(t)))
            .expect("a valid chip")
    })
}

impl Area {
    fn new(spec: Spec, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let events: Rc<RefCell<Vec<TextInputEvent>>> = Rc::default();
        let (field, sub) = match spec.engine {
            Engine::Ours => {
                let input = cx.new(|cx| TextInput::new(window, cx).auto_grow(2, 6));
                input.update(cx, |i, cx| {
                    i.set_content(our_content(&spec.text, &spec.chips), window, cx)
                });
                let log = events.clone();
                let sub = cx.subscribe_in(&input, window, move |_, _, e: &TextInputEvent, _, _| {
                    log.borrow_mut().push(e.clone());
                });
                (Field::Ours(input), Some(sub))
            }
            Engine::Theirs => {
                let state = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 6));
                state.update(cx, |s, cx| {
                    s.set_value(their_content(&spec.text, &spec.chips), window, cx)
                });
                (Field::Theirs(state), None)
            }
        };
        Self {
            field,
            spec,
            events,
            passed: Rc::default(),
            told: Rc::default(),
            pasted: Rc::default(),
            _sub: sub,
        }
    }
}

/// A window holding `spec`'s field, focused, the caret where `set_content` left it (the end).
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

/// The chips' byte ranges.
pub(super) fn chips(view: &Entity<Area>, vcx: &mut VisualTestContext) -> Vec<Chip> {
    let pair = |r: Range<usize>| (r.start, r.end);
    view.read_with(vcx, |a, cx| match &a.field {
        Field::Ours(i) => i.read(cx).tokens().iter().map(|s| pair(s.range())).collect(),
        Field::Theirs(s) => s.read(cx).tokens().iter().map(|s| pair(s.range())).collect(),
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

/// Puts the caret (or a selection) at bytes `range` the way each engine's program would.
pub(super) fn select(view: &Entity<Area>, vcx: &mut VisualTestContext, range: Range<usize>) {
    let field = view.read_with(vcx, |a, _| match &a.field {
        Field::Ours(i) => Field::Ours(i.clone()),
        Field::Theirs(s) => Field::Theirs(s.clone()),
    });
    vcx.update(|_, cx| match field {
        Field::Ours(i) => i.update(cx, |i, cx| i.set_selected_range(range, cx)),
        Field::Theirs(s) => s.update(cx, |s, cx| s.set_selected_range(range, cx)),
    });
    vcx.run_until_parked();
}

pub(super) fn events(view: &Entity<Area>, vcx: &mut VisualTestContext) -> Vec<TextInputEvent> {
    view.read_with(vcx, |a, _| a.events.borrow_mut().drain(..).collect())
}

pub(super) fn passed(view: &Entity<Area>, vcx: &mut VisualTestContext) -> usize {
    view.read_with(vcx, |a, _| a.passed.replace(0))
}

/// What the renderer was told on the last frame, by chip start.
pub(super) fn told(view: &Entity<Area>, vcx: &mut VisualTestContext) -> BTreeMap<usize, Told> {
    vcx.run_until_parked();
    view.read_with(vcx, |a, _| a.told.borrow().clone())
}

/// The clipboard items the paste hook was given.
pub(super) fn pasted(view: &Entity<Area>, vcx: &mut VisualTestContext) -> Vec<ClipboardItem> {
    view.read_with(vcx, |a, _| a.pasted.borrow_mut().drain(..).collect())
}

/// Where the UTF-16 `range` is drawn relative to the text's origin, as the platform's input method asks either
/// engine (theirs answers from the element origin it is given, ours in the window), to 1/100 px.
pub(super) fn bounds_of(
    view: &Entity<Area>,
    vcx: &mut VisualTestContext,
    range: Range<usize>,
) -> gpui::Bounds<Pixels> {
    use gpui::EntityInputHandler as _;
    let field = view.read_with(vcx, |a, _| match &a.field {
        Field::Ours(i) => Field::Ours(i.clone()),
        Field::Theirs(s) => Field::Theirs(s.clone()),
    });
    vcx.run_until_parked();
    let none = gpui::Bounds::default();
    let b = vcx.update(|window, cx| match field {
        Field::Ours(i) => i.update(cx, |i, cx| {
            let origin = i.text_bounds().expect("drawn").origin;
            let b = i.bounds_for_range(range.clone(), none, window, cx)?;
            Some(gpui::Bounds::new(
                gpui::point(b.left() - origin.x, b.top() - origin.y),
                b.size,
            ))
        }),
        Field::Theirs(s) => s.update(cx, |s, cx| s.bounds_for_range(range.clone(), none, window, cx)),
    });
    let r = |p: Pixels| px((f32::from(p) * 100.).round() / 100.);
    let b = b.unwrap_or_else(|| panic!("{range:?} was drawn"));
    gpui::Bounds::new(gpui::point(r(b.left()), r(b.top())), gpui::size(r(b.size.width), r(b.size.height)))
}

/// The field's box in the window.
pub(super) fn box_bounds(vcx: &mut VisualTestContext) -> gpui::Bounds<Pixels> {
    vcx.run_until_parked();
    vcx.debug_bounds("area-field").expect("the field is drawn")
}
