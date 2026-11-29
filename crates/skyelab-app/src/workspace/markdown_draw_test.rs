//! Own UI kit, stages 7d-1a, 7d-1b and 7d-1c (.agent/plans/2026-11-29-own-ui-kit-markdown-drawing.md, -inline.md,
//! -tables.md), criteria 1, 2 and 3 of 7d-1a, 1 of 7d-1b and 1 of 7d-1c: our
//! markdown drawing (`ui::markdown::own`) paints what the engine (the old kit's text view with our skin) painted, quad
//! for quad and underline for underline, over 7c's corpus and the HTML files, with the app's hooks (mermaid, the code copy
//! button, the table menu), at the app's 14 px rem, 640 and 320 px wide, light and dark; every character lands where
//! the engine put it; and find marks paint alike. Since stage 8j-1 the engine's output is kept as frozen records
//! (`tests/frozen/<os>/`), written from it before it was removed.

use crate::ui::markdown::own;
use crate::ui::{self, themes};
use gpui::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Pixels, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};
use skyelab_core::{AppearanceSettings, ColorMode};

/// The state of the document on screen.
pub(super) enum St {
    Ours(Entity<own::TextViewState>),
}

pub(super) struct Pair {
    pub st: St,
    pub width: Pixels,
    /// Fades streamed words in (`stream_fade(true)`), as a live reply does.
    pub live: bool,
}

/// A stand-in for the mermaid card: the real one draws its diagram on worker threads, so its frames depend on timing
/// (the card is app code the view hands the block to).
fn card(text: &str) -> AnyElement {
    div().p_2().border_1().bg(gpui::blue().opacity(0.1)).child(text.to_owned()).into_any_element()
}

impl Render for Pair {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(ui::ActiveTheme::theme(&**cx).font_size);
        let St::Ours(s) = &self.st;
        // The app's hooks: mermaid's parser, a stand-in card, the code copy button, the table menu.
        let view: AnyElement = own::TextView::new(s)
            .selectable(true)
            .motion(own::stream_fade(self.live))
            .markdown_block_parser(super::mermaid::parse)
            .markdown_block_renderer(super::mermaid::NODE, |node, _, _| card(node.as_text()))
            .code_block_actions(|block, _, _| super::timeline_text::code_copy(block.code()))
            .table_actions(super::table_copy::actions)
            .into_any_element();
        // The text color the timeline gives replies (a container in another color reads as an inverted surface).
        div()
            .w(self.width)
            .text_color(ui::ActiveTheme::theme(&**cx).foreground)
            .text_size(ui::BODY)
            .child(div().w_full().max_w(ui::CHAT_MAX_W).child(view))
    }
}

/// Quads, underlines, and the bounds of every visible "Copy code" and "Copy table" button (an icon: it paints a sprite, no quad).
pub(super) type Frame = (Vec<String>, Vec<String>, Vec<String>);

pub(super) fn frame(cx: &mut VisualTestContext) -> Frame {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let quads = window
            .painted_quads()
            .iter()
            .map(|q| {
                format!(
                    "{:?} {:?} {:?} {:?} {:?} {:?} {:?}",
                    q.bounds,
                    q.background,
                    q.border_color,
                    q.border_widths,
                    q.corner_radii,
                    q.border_style,
                    q.content_mask
                )
            })
            .collect();
        let lines = window
            .painted_underlines()
            .iter()
            .map(|u| format!("{:?} {:?} {:?} {:?}", u.bounds, u.color, u.thickness, u.wavy))
            .collect();
        // Sorted: the registry lists them in its own order, which isn't drawing.
        let mut buttons: Vec<String> = crate::ui::test_support::snapshots(window)
            .into_iter()
            .filter(|s| matches!(s.label(), Some("Copy code" | "Copy table")) && s.visible())
            .map(|s| format!("{:?}", s.bounds()))
            .collect();
        buttons.sort();
        (quads, lines, buttons)
    })
}

pub(super) fn settings(dark: bool) -> AppearanceSettings {
    AppearanceSettings {
        mode: if dark { ColorMode::Dark } else { ColorMode::Light },
        ..Default::default()
    }
}

/// A window holding our view of `src`, in `dark` or light.
pub(super) fn window<'a>(
    cx: &'a mut TestAppContext,
    src: &str,
    dark: bool,
    width: f32,
) -> (Entity<Pair>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ui::install_theme(cx).expect("the bundled themes parse");
        themes::set(settings(dark), cx).detach();
    });
    cx.run_until_parked();
    let st = St::Ours(cx.new(|cx| own::TextViewState::markdown(src, cx)));
    let (view, vcx) = cx.add_window_view(|_, _| Pair {
        st,
        width: px(width),
        live: false,
    });
    // Tall enough for the longest corpus document at 200 px: GPUI paints nothing below the window, so a shorter one
    // would leave the end of a long document uncompared.
    vcx.simulate_resize(gpui::size(px(1536.), px(WINDOW_HEIGHT)));
    vcx.run_until_parked();
    (view, vcx)
}

const WINDOW_HEIGHT: f32 = 16000.;

/// Swaps the window to a fresh state of `src` and draws it.
pub(super) fn show(view: &Entity<Pair>, src: &str, cx: &mut VisualTestContext) {
    let st = St::Ours(cx.new(|cx| own::TextViewState::markdown(src, cx)));
    view.update(cx, |v, cx| {
        v.st = st;
        cx.notify();
    });
    // Two frames, as the engine needed (a fresh state parsed without mermaid's parser until drawn once, 7c).
    let _ = frame(cx);
    let _ = frame(cx);
    if let Some(drawn) = cx.debug_bounds("own-markdown") {
        assert!(drawn.bottom() < px(WINDOW_HEIGHT), "the whole document is in the window");
    }
}

/// Marks `ranges` of the rendered text (rendered byte ranges) with `tint(n)`.
pub(super) fn mark(
    view: &Entity<Pair>,
    ranges: &[std::ops::Range<usize>],
    tint: impl Fn(usize) -> gpui::Hsla,
    cx: &mut VisualTestContext,
) {
    let St::Ours(s) = view.read_with(cx, |v, _| match &v.st {
        St::Ours(s) => St::Ours(s.clone()),
    });
    s.update(cx, |s, cx| {
        let marks = ranges
            .iter()
            .enumerate()
            .map(|(n, r)| own::RangeHighlight::new(r.clone(), tint(n)));
        s.set_range_highlights(marks, cx).expect("marks in the rendered text");
    });
}

pub(super) fn rendered(view: &Entity<Pair>, cx: &mut VisualTestContext) -> String {
    let St::Ours(s) = view.read_with(cx, |v, _| match &v.st {
        St::Ours(s) => St::Ours(s.clone()),
    });
    s.read_with(cx, |s, _| s.rendered_text().as_str().to_owned())
}

/// The corpus ours draws: all of it, 7c's and the HTML files (7e). Nothing is skipped since 7d-1c.
pub(super) fn docs() -> Vec<(String, String)> {
    let mut docs = super::markdown_model_test::corpus();
    docs.extend(super::markdown_html_parity_test::html_corpus());
    for name in [
        "plain-blocks.md",
        "plain-agent.md",
        "fake-mermaid.md",
        "fake-table.md",
        "tables.md",
        "html-blocks.md",
        "html-nested.md",
    ] {
        assert!(docs.iter().any(|(n, _)| n == name), "{name} is drawn");
    }
    docs
}

/// The running test's record, kept for [`finish_frozen`].
struct Frozen(Option<crate::ui::test_support::frozen::Record>);

impl Drop for Frozen {
    fn drop(&mut self) {
        // Still here at thread teardown: the test failed before `finish_frozen`. Finishing it now would panic inside a
        // thread-local destructor, which aborts the whole test binary.
        if let Some(record) = self.0.take() {
            std::mem::forget(record);
        }
    }
}

thread_local! {
    static FROZEN: std::cell::RefCell<Frozen> = const { std::cell::RefCell::new(Frozen(None)) };
}

/// Stage 8j-1 (.agent/plans/2026-11-30-own-ui-kit-window-root.md): checks `ours` against the running test's frozen
/// record, which holds what the engine produced before it was removed. A long value is kept as its length and a hash
/// of its `Debug` text (a corpus frame is megabytes). A test that calls this ends with [`finish_frozen`].
pub(super) fn freeze(key: impl std::fmt::Display, ours: &impl std::fmt::Debug) {
    let text = format!("{ours:?}");
    let value = if text.len() <= 1500 {
        text
    } else {
        // FNV-1a, 64 bits: stable across runs and machines, unlike std's hasher.
        let hash = text
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        format!("{} bytes, fnv1a {hash:016x}", text.len())
    };
    FROZEN.with(|r| {
        r.borrow_mut()
            .0
            .get_or_insert_with(|| crate::ui::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR")))
            .check(key, value)
    });
}

/// Fails on any case of the running test's record that [`freeze`] never checked.
pub(super) fn finish_frozen() {
    let record = FROZEN.with(|r| r.borrow_mut().0.take()).expect("this test froze something");
    record.finish();
}

/// Checks a frame of ours against the engine's.
pub(super) fn assert_same(what: &str, ours: &Frame) {
    freeze(format_args!("{what}: frame"), ours);
}

/// Every document, with `marks(rendered text)` applied to each before its frame.
fn every_doc(
    cx: &mut TestAppContext,
    dark: bool,
    width: f32,
    marks: fn(&str) -> Vec<std::ops::Range<usize>>,
) {
    let docs = docs();
    let (view, cx) = window(cx, "", dark, width);
    let mut painted = 0;
    for (name, src) in &docs {
        let what = format!("{name} ({}, {width} px)", if dark { "dark" } else { "light" });
        show(&view, src, cx);
        let text = rendered(&view, cx);
        let ranges = marks(&text);
        if !ranges.is_empty() {
            mark(&view, &ranges, tint, cx);
        }
        let painted_frame = frame(cx);
        freeze(format_args!("{what}: rendered text"), &text);
        assert_same(&what, &painted_frame);
        painted += painted_frame.0.len();
    }
    finish_frozen();
    // A text-only document paints no quad (glyphs aren't quads); the corpus as a whole must.
    assert!(painted > 0, "the corpus paints quads");
}

pub(super) fn tint(n: usize) -> gpui::Hsla {
    gpui::red().opacity(if n == 1 { 0.6 } else { 0.25 })
}

fn no_marks(_: &str) -> Vec<std::ops::Range<usize>> {
    Vec::new()
}

/// Each character on its own (a space too; a newline ends a line and draws no glyph): its quad is where the engine
/// laid that glyph out.
pub(super) fn every_char(text: &str) -> Vec<std::ops::Range<usize>> {
    text.char_indices()
        .filter(|(_, c)| *c != '\n')
        .map(|(i, c)| i..i + c.len_utf8())
        .collect()
}

/// Find's words, as `find_marks::word_ranges` folds them.
pub(super) fn find_words(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    for q in ["the", "a", "one"] {
        out.extend(super::find_marks::word_ranges(text, q));
    }
    out.sort_by_key(|r| r.start);
    out.dedup_by(|a, b| a.start < b.end);
    out
}

#[gpui::test]
fn light_blocks_paint_the_same(cx: &mut TestAppContext) {
    every_doc(cx, false, 640., no_marks);
}

#[gpui::test]
fn dark_blocks_paint_the_same(cx: &mut TestAppContext) {
    every_doc(cx, true, 640., no_marks);
}

#[gpui::test]
fn narrow_blocks_wrap_the_same(cx: &mut TestAppContext) {
    every_doc(cx, false, 320., no_marks);
}

#[gpui::test]
fn every_character_lands_in_the_same_place(cx: &mut TestAppContext) {
    every_doc(cx, false, 640., every_char);
}

#[gpui::test]
fn every_character_lands_in_the_same_place_when_narrow(cx: &mut TestAppContext) {
    every_doc(cx, true, 320., every_char);
}

#[gpui::test]
fn find_marks_paint_the_same(cx: &mut TestAppContext) {
    every_doc(cx, false, 640., find_words);
}

/// Setting the same marks again repaints nothing new, and clearing them gives back the plain frame.
#[gpui::test]
fn find_marks_settle_and_clear(cx: &mut TestAppContext) {
    let src = std::fs::read_to_string(super::markdown_model_test::corpus_dir().join("plain-blocks.md"))
        .expect("the corpus file");
    let (view, cx) = window(cx, "", false, 640.);
    show(&view, &src, cx);
    let plain = frame(cx);
    let text = rendered(&view, cx);
    let ranges = find_words(&text);
    assert!(ranges.len() >= 3, "the document has matches");
    mark(&view, &ranges, tint, cx);
    let marked = frame(cx);
    assert_ne!(plain.0, marked.0, "the marks paint");
    let state = view.read_with(cx, |v, _| match &v.st {
        St::Ours(s) => s.clone(),
    });
    let notified = std::rc::Rc::new(std::cell::Cell::new(0));
    let n = notified.clone();
    let _sub = cx.update(|_, cx| cx.observe(&state, move |_, _| n.set(n.get() + 1)));
    mark(&view, &ranges, tint, cx);
    cx.run_until_parked();
    assert_eq!(notified.get(), 0, "the same marks again notify no one");
    state.update(cx, |s, cx| s.clear_range_highlights(cx));
    assert_eq!(frame(cx), plain, "cleared marks leave the plain frame");
}
