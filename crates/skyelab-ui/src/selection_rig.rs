//! Own UI kit, stage 8g-1: the window the selection tests share. A page is built by a closure, inside a window built
//! the way SkyeLab builds every window (`ui::window_root`, 14 px rem), and holds text on our engine (`ours`), on
//! gpui-base's (`theirs`, the reference until 8g-2), or both.

use crate as ui;
use gpui::{
    AnyElement, AppContext as _, Bounds, ClipboardItem, Context, FocusHandle,
    InteractiveElement as _, IntoElement, Modifiers, MouseButton, ParentElement as _, Pixels,
    Point, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px,
};

type Build = Box<dyn Fn(&mut Window, &mut Context<Page>) -> AnyElement>;

pub(super) struct Page {
    build: Build,
    /// Like the app's workspace, the page holds the focus, so keys pass through the window's contexts.
    focus: Option<FocusHandle>,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = div().size_full().child((self.build)(window, cx));
        match &self.focus {
            Some(focus) => body.track_focus(focus),
            None => body,
        }
    }
}

/// A window showing what `build` draws on a focused page, settled, with an empty clipboard.
pub(super) fn window(
    cx: &mut TestAppContext,
    build: impl Fn(&mut Window, &mut Context<Page>) -> AnyElement + 'static,
) -> &mut VisualTestContext {
    open(cx, build, true)
}

/// [`window`] with nothing focusable on the page: nothing in the window has the focus.
pub(super) fn bare_window(
    cx: &mut TestAppContext,
    build: impl Fn(&mut Window, &mut Context<Page>) -> AnyElement + 'static,
) -> &mut VisualTestContext {
    open(cx, build, false)
}

fn open(
    cx: &mut TestAppContext,
    build: impl Fn(&mut Window, &mut Context<Page>) -> AnyElement + 'static,
    focused: bool,
) -> &mut VisualTestContext {
    ui::button_test::setup(cx);
    let page = cx.update(|cx| {
        cx.new(|cx| Page {
            build: Box::new(build),
            focus: focused.then(|| cx.focus_handle()),
        })
    });
    let content = page.clone();
    let (_, vcx) =
        cx.add_window_view(move |window, cx| ui::window_root(content.clone().into(), window, cx));
    vcx.run_until_parked();
    if let Some(focus) = vcx.update(|_, cx| page.read(cx).focus.clone()) {
        vcx.update(|window, cx| window.focus(&focus, cx));
        vcx.run_until_parked();
    }
    vcx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(String::new())));
    vcx
}

/// `text` on our engine, findable by `id`.
pub(super) fn ours(id: &'static str, text: &'static str) -> AnyElement {
    div()
        .debug_selector(move || id.into())
        .child(ui::selection::SelectableText::new(id, text))
        .into_any_element()
}

/// `text` on gpui-base's engine, findable by `id`.
pub(super) fn theirs(id: &'static str, text: &'static str) -> AnyElement {
    div()
        .debug_selector(move || id.into())
        .child(gpui_base::SelectableText::new(id, text))
        .into_any_element()
}

/// `text` on gpui-base's engine at `order` in its document, as the app's gpui-base users set it: without one,
/// gpui-base joins a copy of several texts in no fixed order.
pub(super) fn theirs_at(order: u64, id: &'static str, text: &'static str) -> AnyElement {
    div()
        .debug_selector(move || id.into())
        .child(gpui_base::SelectableText::new(id, text).document_order(order))
        .into_any_element()
}

/// A page of `items` in a column, 360 px wide, as the app's text sits.
pub(super) fn column(items: Vec<AnyElement>) -> AnyElement {
    div()
        .p_4()
        .w(px(360.))
        .flex()
        .flex_col()
        .gap_2()
        .children(items)
        .into_any_element()
}

pub(super) fn bounds(vcx: &mut VisualTestContext, id: &'static str) -> Bounds<Pixels> {
    vcx.debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} is drawn"))
}

/// The point at fractions `fx`, `fy` of `id`'s bounds (above 1 or below 0 lands outside them).
pub(super) fn at(vcx: &mut VisualTestContext, id: &'static str, fx: f32, fy: f32) -> Point<Pixels> {
    let b = bounds(vcx, id);
    point(b.left() + b.size.width * fx, b.top() + b.size.height * fy)
}

pub(super) fn drag(vcx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    let mid = point((from.x + to.x) / 2., (from.y + to.y) / 2.);
    vcx.simulate_mouse_move(mid, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    vcx.run_until_parked();
}

/// A press and release at `at`, `count` clicks in a row, with or without shift.
pub(super) fn click(vcx: &mut VisualTestContext, at: Point<Pixels>, count: usize, shift: bool) {
    let modifiers = if shift {
        Modifiers::shift()
    } else {
        Modifiers::none()
    };
    for n in 1..=count {
        vcx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: n,
            first_mouse: false,
        });
        vcx.simulate_event(gpui::MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: n,
        });
    }
    vcx.run_until_parked();
}

/// Cmd-C (Ctrl-C off macOS), then what the clipboard holds.
pub(super) fn copy(vcx: &mut VisualTestContext) -> String {
    vcx.simulate_keystrokes("secondary-c");
    vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()))
        .unwrap_or_default()
}

pub(super) fn theirs_selected(vcx: &mut VisualTestContext) -> String {
    vcx.update(gpui_base::TextSelection::selected_text)
}

pub(super) fn ours_selected(vcx: &mut VisualTestContext) -> String {
    vcx.update(ui::selection::ours_selected_text)
}
