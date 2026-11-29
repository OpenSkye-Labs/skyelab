//! Issue #32: a file link inside bold text opens like any other. The 0.1.8 nightly drew it as a link that a click
//! didn't open; on main our own renderer opens it (seen live), and these sweeps keep it so in every shape a reply
//! puts a link in.

use crate::ui::{self, markdown::own};
use gpui::{
    App, AppContext as _, ClickEvent, Context, Entity, IntoElement, Modifiers, MouseButton,
    ParentElement as _, Render, SharedString, Styled as _, TestAppContext, Window, div, point, px,
};
use std::sync::{Arc, Mutex};

struct Links {
    st: Entity<own::TextViewState>,
    opened: Arc<Mutex<Vec<String>>>,
}

impl Render for Links {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(ui::ActiveTheme::theme(&**cx).font_size);
        let opened = self.opened.clone();
        let record = move |url: &SharedString, _: &ClickEvent, _: &mut Window, _: &mut App| {
            opened.lock().expect("unpoisoned").push(url.to_string());
        };
        div()
            .w(px(480.))
            .text_color(ui::ActiveTheme::theme(&**cx).foreground)
            .text_size(ui::BODY)
            .child(own::TextView::new(&self.st).on_link_click(record))
    }
}

/// Clicks every 2 px along the first line of `src` and returns each distinct link it opened.
fn opened_along(src: &str, cx: &mut TestAppContext) -> Vec<String> {
    opened_at(src, &[8.], cx)
}

/// Clicks every 2 px along each row `ys` of `src` and returns each distinct link it opened.
fn opened_at(src: &str, ys: &[f32], cx: &mut TestAppContext) -> Vec<String> {
    super::markdown_draw_test::window(cx, "", false, 640.);
    let opened = Arc::new(Mutex::new(Vec::new()));
    let st = cx.new(|cx| own::TextViewState::markdown(src, cx));
    let (_, lcx) = cx.add_window_view(|_, _| Links {
        st,
        opened: opened.clone(),
    });
    lcx.run_until_parked();
    for (x, y) in ys
        .iter()
        .flat_map(|&y| (1..220).map(move |n| (n as f32 * 2., y)))
    {
        let at = point(px(x), px(y));
        lcx.simulate_mouse_move(at, None, Modifiers::none());
        lcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        lcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        lcx.run_until_parked();
    }
    let mut seen: Vec<String> = opened.lock().expect("unpoisoned").clone();
    seen.dedup();
    seen
}

#[gpui::test]
fn a_code_link_opens_in_plain_text(cx: &mut TestAppContext) {
    assert_eq!(
        opened_along("Add a test for [`scripts/x.ts`](scripts/x.ts) now", cx),
        ["scripts/x.ts"]
    );
}

#[gpui::test]
fn a_code_link_opens_inside_bold_text(cx: &mut TestAppContext) {
    assert_eq!(
        opened_along("**Add a test for [`scripts/x.ts`](scripts/x.ts)**", cx),
        ["scripts/x.ts"]
    );
}

#[gpui::test]
fn a_plain_link_opens_inside_bold_text(cx: &mut TestAppContext) {
    assert_eq!(
        opened_along("**Add a test for [scripts/x.ts](scripts/x.ts)**", cx),
        ["scripts/x.ts"]
    );
}

#[gpui::test]
fn a_link_opens_in_every_shape_a_reply_puts_it(cx: &mut TestAppContext) {
    let ys: Vec<f32> = (0..30).map(|n| n as f32 * 4. + 2.).collect();
    let mut out = Vec::new();
    for src in [
        "- **Add a test for [`scripts/x.ts`](scripts/x.ts)**",
        "1. **Add a test for [`scripts/x.ts`](scripts/x.ts)**\n2. next",
        "### Add a test for [`scripts/x.ts`](scripts/x.ts)",
        "**Add a test for [`scripts/x.ts`](scripts/x.ts)** — then a long tail of words so the line wraps over the edge of the column and keeps going",
        "Some words first that fill the line up to the edge and a bit more, **then a test for [`scripts/x.ts`](scripts/x.ts)**",
        "> **Add a test for [`scripts/x.ts`](scripts/x.ts)**",
        "| a | b |\n|---|---|\n| **Add [`scripts/x.ts`](scripts/x.ts)** | c |",
        "1. Step:\n   **Add a test for [`scripts/x.ts`](scripts/x.ts)**",
    ] {
        out.push((src, opened_at(src, &ys, cx)));
    }
    assert!(out.iter().all(|(_, g)| g == &["scripts/x.ts"]), "{out:#?}");
}
