//! Own UI kit, stage 8g-2, criterion 2: with a reply's text on the page (our engine) and a diff open, a drag that
//! starts in the diff viewer's blank space selects diff text, never the reply's. Until 8g-2 a press there went to
//! whichever engine held text (the 8g-1 interim limit).

use super::changes_model::LineKind;
use super::diff_viewer::DiffViewer;
use crate::ui;
use gpui::{
    AppContext as _, ClipboardItem, Context, Entity, IntoElement, Modifiers, MouseButton, Pixels,
    Point, Render, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};

const REPLY: &str = "Reply text on the page";

struct Page {
    viewer: Option<Entity<DiffViewer>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div().h(px(40.)).child(
                    div()
                        .debug_selector(|| "reply".into())
                        .child(ui::selection::SelectableText::new("reply", REPLY)),
                ),
            )
            .children(
                self.viewer
                    .clone()
                    .map(|v| div().w(px(600.)).h(px(400.)).child(v)),
            )
    }
}

fn lines(n: u32) -> Vec<super::diff_view::Line> {
    (1..=n)
        .map(|i| {
            (
                None,
                Some(i),
                LineKind::Added,
                format!("fn line_{i}() {{}}"),
            )
        })
        .collect()
}

/// A window with the reply on the page and a viewer of `n` lines, on the page or in a dialog over it.
fn window(cx: &mut TestAppContext, n: u32, in_dialog: bool) -> &mut VisualTestContext {
    cx.update(|cx| {
        gpui_component::init(cx);
        ui::install_theme(cx).expect("the bundled themes parse");
        ui::bind_keys(cx);
        super::diff_viewer::bind_keys(cx);
    });
    let v = cx.update(|cx| cx.new(|cx| DiffViewer::new("/r/a.rs", lines(n), Vec::new(), cx)));
    let shown = v.clone();
    let page = cx.update(|cx| {
        cx.new(|_| Page {
            viewer: (!in_dialog).then(|| v.clone()),
        })
    });
    let (_, vcx) =
        cx.add_window_view(move |window, cx| ui::window_root(page.clone().into(), window, cx));
    vcx.simulate_resize(size(px(1200.), px(800.)));
    if in_dialog {
        vcx.update(|window, cx| {
            ui::open_dialog(window, cx, move |dialog, _, _| {
                dialog
                    .w(px(600.))
                    .title("/r/a.rs")
                    .child(div().w_full().h(px(400.)).child(shown.clone()))
            })
        });
    }
    vcx.run_until_parked();
    vcx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    vcx.run_until_parked();
    vcx
}

fn text(vcx: &mut VisualTestContext, ix: usize) -> gpui::Bounds<Pixels> {
    vcx.debug_bounds(Box::leak(format!("diff-viewer-text-{ix}").into_boxed_str()))
        .unwrap_or_else(|| panic!("control: line {} is drawn", ix + 1))
}

fn copied_after_drag(
    vcx: &mut VisualTestContext,
    from: Point<Pixels>,
    to: Point<Pixels>,
) -> String {
    vcx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("nothing copied".into())));
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    vcx.run_until_parked();
    vcx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    });
    vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()))
        .unwrap_or_default()
}

/// The three blank places a drag can start in: right of a line's end, left of its text (the gutter), below the last
/// row. Each drags to the middle of line 3.
fn starts(vcx: &mut VisualTestContext, n: usize) -> Vec<(&'static str, Point<Pixels>)> {
    let (first, last) = (text(vcx, 0), text(vcx, n - 1));
    vec![
        (
            "right of line 1's end",
            point(first.right() + px(40.), first.center().y),
        ),
        (
            "left of line 1's text",
            point(first.left() - px(6.), first.center().y),
        ),
        (
            "below the last row",
            point(last.left() + px(4.), last.bottom() + px(30.)),
        ),
    ]
}

/// `held`: the reply holds a dragged selection before each drag (the dialog case can't: opening it clears it).
fn check(cx: &mut TestAppContext, in_dialog: bool, held: bool) {
    let n = 5;
    let vcx = window(cx, n as u32, in_dialog);
    let reply = vcx
        .debug_bounds("reply")
        .expect("control: the reply is drawn");
    assert!(reply.size.width > px(0.), "control: the reply has a size");
    for (place, from) in starts(vcx, n) {
        if held {
            let (a, b) = (
                point(reply.left() + px(1.), reply.center().y),
                point(reply.right() - px(1.), reply.center().y),
            );
            vcx.simulate_mouse_down(a, MouseButton::Left, Modifiers::none());
            vcx.simulate_mouse_move(b, MouseButton::Left, Modifiers::none());
            vcx.simulate_mouse_up(b, MouseButton::Left, Modifiers::none());
            vcx.run_until_parked();
            assert!(
                vcx.update(ui::selection::has_selection),
                "control: the reply holds a selection"
            );
        }
        let third = text(vcx, 2);
        let to = point(third.left() + third.size.width / 2., third.center().y);
        let got = copied_after_drag(vcx, from, to);
        assert!(
            !got.contains("Reply"),
            "in_dialog {in_dialog}: a drag from {place} selected the reply: {got:?}"
        );
        assert!(
            got.contains("fn line_"),
            "in_dialog {in_dialog}: a drag from {place} selected no diff text: {got:?}"
        );
        // Start over: a click in the reply clears the selection for the next row.
        vcx.simulate_click(reply.center(), Modifiers::none());
        vcx.run_until_parked();
    }
}

#[gpui::test]
fn a_drag_from_the_viewers_blank_space_selects_diff_text_on_the_page(cx: &mut TestAppContext) {
    check(cx, false, false);
}

#[gpui::test]
fn a_drag_from_the_viewers_blank_space_selects_diff_text_while_the_reply_holds_a_selection(
    cx: &mut TestAppContext,
) {
    check(cx, false, true);
}

#[gpui::test]
fn a_drag_from_the_viewers_blank_space_selects_diff_text_in_a_dialog(cx: &mut TestAppContext) {
    check(cx, true, false);
}

/// A drag between the reply and the viewer on one page selects both, the viewer's part up to the key nearest the
/// other end (gpui-base's rule for an end outside its participant), either way round. Cmd-C after a drag that
/// started in the viewer runs the viewer's own copy (it took the focus), which copies its code alone.
#[gpui::test]
fn a_drag_between_the_reply_and_the_viewer_selects_both(cx: &mut TestAppContext) {
    let vcx = window(cx, 5, false);
    let reply = vcx.debug_bounds("reply").expect("control: the reply is drawn");
    let third = text(vcx, 2);
    let (in_reply, in_diff) = (
        point(reply.left() + px(1.), reply.center().y),
        point(third.right() - px(1.), third.center().y),
    );
    for (from, to) in [(in_reply, in_diff), (in_diff, in_reply)] {
        let copied = copied_after_drag(vcx, from, to);
        let selected = vcx.update(ui::selection::selected_text);
        assert!(
            selected.contains("Reply text") && selected.contains("fn line_2() {}\nfn line_3"),
            "a drag from {from:?} to {to:?} selected {selected:?}"
        );
        let want = if from == in_reply { "Reply text" } else { "fn line_1() {}\nfn line_2() {}\nfn line_3" };
        assert!(copied.contains(want), "a drag from {from:?} copied {copied:?}");
        if from == in_diff {
            assert!(!copied.contains("Reply"), "the viewer's copy took the reply too: {copied:?}");
        }
        vcx.simulate_click(reply.center(), Modifiers::none());
        vcx.run_until_parked();
    }
}
