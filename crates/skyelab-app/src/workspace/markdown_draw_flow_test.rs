//! Own UI kit, stage 7d-1b (.agent/plans/2026-11-29-own-ui-kit-markdown-inline.md), criteria 1, 2, 4 and 5: the
//! paragraphs gpui-base lays out with its inline flow (inline code chips, images among text, mixed sizes on a line)
//! draw the same with ours. `markdown_draw_test` compares the corpus at 640 and 320 px; this sweeps the flow
//! documents over the widths between, so a line breaking one glyph early or late shows, and checks a chip's fade.

use super::markdown_draw_test::{
    Frame, Pair, St, assert_same, every_char, frame, mark, rendered, show, tint, window,
};
use crate::ui::{self, markdown::engine as markdown, markdown::own};
use gpui::{
    App, AppContext as _, ClickEvent, Context, Entity, IntoElement, Modifiers, MouseButton,
    ParentElement as _, Render, SharedString, Styled as _, TestAppContext, VisualTestContext,
    Window, div, point, px,
};
use skyelab_core::markdown::{Block, Document};
use std::sync::{Arc, Mutex};

/// Whether `src` holds inline code or an image somewhere, headings included: what 7d-1a left undrawn.
fn has_flow(src: &str) -> bool {
    Document::parse(src, None).walk().any(|b| match b {
        Block::Paragraph(p) | Block::Heading { text: p, .. } => p
            .inlines
            .iter()
            .any(|i| i.image.is_some() || i.marks.iter().any(|(_, m)| m.code)),
        _ => false,
    })
}

/// The documents 7d-1b adds to the drawn corpus: no table, but inline code or an image somewhere.
fn flow_docs() -> Vec<(String, String)> {
    let docs: Vec<_> = super::markdown_model_test::corpus()
        .into_iter()
        .filter(|(_, src)| {
            !Document::parse(src, None)
                .walk()
                .any(|b| matches!(b, Block::Table(_)))
                && has_flow(src)
        })
        .collect();
    for name in [
        "inline-img.md",
        "inline-flow.md",
        "inline-breaks.md",
        "edge-inline.md",
        "edge-image.md",
        "agent-plan.md",
    ] {
        assert!(
            docs.iter().any(|(n, _)| n == name),
            "{name} is a flow document"
        );
    }
    docs
}

/// `markdown_draw_test` draws every document, the flow ones among them.
#[test]
fn the_flow_documents_are_drawn() {
    let drawn = super::markdown_draw_test::docs();
    for (name, _) in flow_docs() {
        assert!(drawn.iter().any(|(n, _)| *n == name), "{name} is drawn");
    }
}

fn sweep(cx: &mut TestAppContext, dark: bool, widths: &[f32]) {
    sweep_docs(cx, flow_docs(), dark, widths);
}

pub(super) fn sweep_docs(cx: &mut TestAppContext, docs: Vec<(String, String)>, dark: bool, widths: &[f32]) {
    let (view, cx) = window(cx, "", dark, 640.);
    for width in widths {
        set_width(&view, *width, cx);
        for (name, src) in &docs {
            let what = format!(
                "{name} ({}, {width} px)",
                if dark { "dark" } else { "light" }
            );
            let mut frames = Vec::new();
            for ours in [false, true] {
                show(&view, src, ours, cx);
                let text = rendered(&view, cx);
                mark(&view, &every_char(&text), tint, cx);
                frames.push((frame(cx), text));
            }
            super::markdown_draw_test::freeze(format_args!("{what}: rendered text"), &frames[0].1);
            assert_eq!(frames[0].1, frames[1].1, "{what}: rendered text");
            assert_same(&what, &frames[0].0, &frames[1].0);
        }
    }
}

pub(super) fn set_width(view: &Entity<Pair>, width: f32, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        v.width = gpui::px(width);
        cx.notify();
    });
}

/// Every character of every flow document lands where the engine puts it at widths between 200 and 700 px.
#[gpui::test]
fn flow_lines_break_the_same_at_every_width(cx: &mut TestAppContext) {
    sweep(
        cx,
        false,
        &[200., 247., 290., 351., 403., 466., 512., 577., 611., 700.],
    );
}

#[gpui::test]
fn flow_lines_break_the_same_at_every_width_dark(cx: &mut TestAppContext) {
    sweep(cx, true, &[233., 379., 489., 553.]);
}

/// The break rules (hanging punctuation, the tighter re-wrap after a full-width comma, a kerned rest that fits, chips
/// back to back) only show where a line ends right at them: `inline-breaks.md` at every pixel from 120 to 420.
#[gpui::test]
fn break_rules_match_at_every_pixel(cx: &mut TestAppContext) {
    let docs = flow_docs()
        .into_iter()
        .filter(|(n, _)| n == "inline-breaks.md")
        .collect();
    let widths: Vec<f32> = (120..=420).map(|w| w as f32).collect();
    sweep_docs(cx, docs, false, &widths);
}

/// A quad's bounds and corners, without its colors: what a fading frame shows the same on both engines at any moment.
pub(super) fn shapes(frame: &Frame) -> Vec<String> {
    frame
        .0
        .iter()
        .map(|q| q.split(" Solid(").next().unwrap_or(q).to_owned())
        .collect()
}

/// The alpha of the first chip box (the first rounded quad: the document has no code block) in `frame`, 0 when a
/// fully faded box paints nothing.
fn chip_alpha(frame: &Frame) -> f32 {
    let Some(quad) = frame.0.iter().find(|q| !q.contains("top_left: 0px")) else {
        return 0.;
    };
    let a = quad.split("a: ").nth(1).expect("a fill alpha");
    a.split(|c: char| c != '.' && !c.is_ascii_digit())
        .next()
        .and_then(|a| a.parse().ok())
        .expect("a number")
}

/// An appended inline code chip starts faded, its box with its text, and then settles, on both engines.
#[gpui::test]
fn an_appended_chip_fades_in_and_settles(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (view, cx) = window(cx, "", false, 640.);
    let start = "Words first.\n\nThen ";
    let end = "`code` and **bold** `more`.\n";
    let (mut settled_frames, mut fading_frames) = (Vec::new(), Vec::new());
    for is_ours in [false, true] {
        let who = if is_ours { "ours" } else { "the engine" };
        show(&view, &format!("{start}{end}"), is_ours, cx);
        let settled = frame(cx);
        assert!(
            chip_alpha(&settled) > 0.5,
            "{who}: the settled chip box shows"
        );
        show(&view, start, is_ours, cx);
        view.update(cx, |v, cx| {
            v.live = true;
            cx.notify();
        });
        let _ = frame(cx);
        super::markdown_draw_stream_test::set_text(&view, &format!("{start}{end}"), cx);
        let fading = frame(cx);
        assert!(
            chip_alpha(&fading) < chip_alpha(&settled),
            "{who}: the appended chip's box starts faded"
        );
        fading_frames.push(fading);
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert_eq!(
            frame(cx),
            settled,
            "{who}: after the fade the frame is the settled one"
        );
        settled_frames.push(settled);
        view.update(cx, |v, cx| {
            v.live = false;
            cx.notify();
        });
    }
    assert_same("the settled chip", &settled_frames[0], &settled_frames[1]);
    super::markdown_draw_test::freeze("the fading chip's shapes", &shapes(&fading_frames[0]));
    assert_eq!(
        shapes(&fading_frames[0]),
        shapes(&fading_frames[1]),
        "the fading chip sits where the engine's does"
    );
}

/// Records the links a click opens, on either engine.
struct Links {
    st: St,
    opened: Arc<Mutex<Vec<String>>>,
}

impl Render for Links {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(ui::ActiveTheme::theme(&**cx).font_size);
        let opened = self.opened.clone();
        let record = move |url: &SharedString, _: &ClickEvent, _: &mut Window, _: &mut App| {
            opened.lock().expect("unpoisoned").push(url.to_string());
        };
        let view = match &self.st {
            St::Theirs(s) => markdown::TextView::new(s)
                .on_link_click(record)
                .into_any_element(),
            St::Ours(s) => own::TextView::new(s)
                .on_link_click(record)
                .into_any_element(),
        };
        div()
            .w(px(320.))
            .text_color(ui::ActiveTheme::theme(&**cx).foreground)
            .text_size(ui::BODY)
            .child(view)
    }
}

/// Clicks every 3 px along the first two lines of a paragraph whose links come after chips (their fragments start
/// past offset 0) and lists what each click opened: the same on both engines.
#[gpui::test]
fn links_after_chips_hit_the_same(cx: &mut TestAppContext) {
    let src = "`a fairly long chip of code` then [docs](https://example.com/docs) and `x` [more](https://example.com/more) and [last](https://example.com/last) words.";
    let mut hits = Vec::new();
    let (_, cx) = window(cx, "", false, 640.);
    for ours in [false, true] {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let st = if ours {
            St::Ours(cx.new(|cx| own::TextViewState::markdown(src, cx)))
        } else {
            St::Theirs(cx.new(|cx| markdown::TextViewState::markdown(src, cx)))
        };
        let (_, lcx) = cx.add_window_view(|_, _| Links {
            st,
            opened: opened.clone(),
        });
        lcx.run_until_parked();
        let mut seen = Vec::new();
        for y in [8., 28.] {
            for x in (1..106).map(|n| n as f32 * 3.) {
                let at = point(px(x), px(y));
                lcx.simulate_mouse_move(at, None, Modifiers::none());
                lcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
                lcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
                lcx.run_until_parked();
                seen.push(
                    opened
                        .lock()
                        .expect("unpoisoned")
                        .drain(..)
                        .collect::<Vec<_>>(),
                );
            }
        }
        hits.push(seen);
    }
    let opened: usize = hits[0].iter().filter(|h| !h.is_empty()).count();
    assert!(opened > 10, "the engine opens links along the lines");
    super::markdown_draw_test::freeze("links opened along the lines", &hits[0]);
    assert_eq!(hits[1], hits[0], "ours opens the same link at every point");
}
