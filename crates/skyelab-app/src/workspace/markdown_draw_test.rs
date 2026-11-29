//! Own UI kit, stages 7d-1a, 7d-1b and 7d-1c (.agent/plans/2026-11-29-own-ui-kit-markdown-drawing.md, -inline.md,
//! -tables.md), criteria 1, 2 and 3 of 7d-1a, 1 of 7d-1b and 1 of 7d-1c: our
//! markdown drawing (`ui::markdown::own`) paints what the engine (`ui::markdown`, gpui-base's text view with our skin)
//! paints, quad for quad and underline for underline, over 7c's corpus and the HTML files, with the app's hooks (mermaid, the code copy
//! button, the table menu), at the app's 14 px rem, 640 and 320 px wide, light and dark; every character lands where
//! the engine puts it; and find marks paint alike.

use crate::ui::markdown::{engine as markdown, own};
use crate::ui::{self, themes};
use gpui::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Pixels, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};
use skyelab_core::{AppearanceSettings, ColorMode};

/// One engine's state for the document on screen.
pub(super) enum St {
    Theirs(Entity<markdown::TextViewState>),
    Ours(Entity<own::TextViewState>),
}

pub(super) struct Pair {
    pub st: St,
    pub width: Pixels,
    /// Fades streamed words in (`stream_fade(true)`), as a live reply does.
    pub live: bool,
}

/// A stand-in for the mermaid card, the same on both engines: the real one draws its diagram on worker threads, so
/// its frames depend on timing (the card is app code either engine hands the block to).
fn card(text: &str) -> AnyElement {
    div().p_2().border_1().bg(gpui::blue().opacity(0.1)).child(text.to_owned()).into_any_element()
}

/// The app's hooks on either engine: mermaid's parser, a stand-in card, the code copy button, the table menu.
macro_rules! draw {
    ($m:path, $state:expr, $live:expr, $parse:path, $table:path) => {{
        use $m as m;
        m::TextView::new($state)
            .selectable(true)
            .motion(m::stream_fade($live))
            .markdown_block_parser($parse)
            .markdown_block_renderer(super::mermaid::NODE, |node, _, _| card(node.as_text()))
            .code_block_actions(|block, _, _| super::timeline_text::code_copy(block.code()))
            .table_actions($table)
            .into_any_element()
    }};
}

impl Render for Pair {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(ui::ActiveTheme::theme(&**cx).font_size);
        let live = self.live;
        let view: AnyElement = match &self.st {
            St::Theirs(s) => draw!(
                crate::ui::markdown::engine,
                s,
                live,
                super::mermaid::parse_engine,
                super::table_copy::actions_engine
            ),
            St::Ours(s) => draw!(
                crate::ui::markdown::own,
                s,
                live,
                super::mermaid::parse,
                super::table_copy::actions
            ),
        };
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

/// A window holding the engine's view of `src`, our skin installed, in `dark` or light.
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
        // As `themes::show` does after the bridge: the engine's look from our theme, whichever wrote last.
        markdown::install(cx);
    });
    cx.run_until_parked();
    let st = St::Theirs(cx.new(|cx| markdown::TextViewState::markdown(src, cx)));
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

/// Swaps the window to `ours` (or back to a fresh engine state) of `src` and draws it.
pub(super) fn show(view: &Entity<Pair>, src: &str, ours: bool, cx: &mut VisualTestContext) {
    let st = if ours {
        St::Ours(cx.new(|cx| own::TextViewState::markdown(src, cx)))
    } else {
        St::Theirs(cx.new(|cx| markdown::TextViewState::markdown(src, cx)))
    };
    view.update(cx, |v, cx| {
        v.st = st;
        cx.notify();
    });
    // A fresh engine state parses without mermaid's parser until drawn once (kit-markdown.md, 7c).
    let _ = frame(cx);
    let _ = frame(cx);
    if let Some(drawn) = cx.debug_bounds("own-markdown") {
        assert!(drawn.bottom() < px(WINDOW_HEIGHT), "the whole document is in the window");
    }
}

/// Marks `ranges` of the rendered text (rendered byte ranges) with `tint(n)` on whichever engine is on screen.
pub(super) fn mark(
    view: &Entity<Pair>,
    ranges: &[std::ops::Range<usize>],
    tint: impl Fn(usize) -> gpui::Hsla,
    cx: &mut VisualTestContext,
) {
    match view.read_with(cx, |v, _| match &v.st {
        St::Theirs(s) => (Some(s.clone()), None),
        St::Ours(s) => (None, Some(s.clone())),
    }) {
        (Some(s), _) => s.update(cx, |s, cx| {
            let marks = ranges
                .iter()
                .enumerate()
                .map(|(n, r)| markdown::RangeHighlight::new(r.clone(), tint(n)));
            s.set_range_highlights(marks, cx).expect("marks in the rendered text");
        }),
        (_, Some(s)) => s.update(cx, |s, cx| {
            let marks = ranges
                .iter()
                .enumerate()
                .map(|(n, r)| own::RangeHighlight::new(r.clone(), tint(n)));
            s.set_range_highlights(marks, cx).expect("marks in the rendered text");
        }),
        _ => unreachable!("one engine is on screen"),
    }
}

pub(super) fn rendered(view: &Entity<Pair>, cx: &mut VisualTestContext) -> String {
    let st = view.read_with(cx, |v, _| match &v.st {
        St::Theirs(s) => Err(s.clone()),
        St::Ours(s) => Ok(s.clone()),
    });
    match st {
        Err(s) => s.read_with(cx, |s, _| s.rendered_text().as_str().to_owned()),
        Ok(s) => s.read_with(cx, |s, _| s.rendered_text().as_str().to_owned()),
    }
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

thread_local! {
    static FROZEN: std::cell::RefCell<Option<crate::ui::test_support::frozen::Record>> =
        const { std::cell::RefCell::new(None) };
}

/// Stage 8j-1 (.agent/plans/2026-11-30-own-ui-kit-window-root.md): records what the engine (theirs) produced, in the
/// running test's frozen record, so ours stays held to it once the engine is gone. A long value is kept as its length
/// and a hash of its `Debug` text (a corpus frame is megabytes). The record is checked when the test thread ends.
pub(super) fn freeze(key: impl std::fmt::Display, theirs: &impl std::fmt::Debug) {
    let text = format!("{theirs:?}");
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
            .get_or_insert_with(|| crate::ui::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR")))
            .check(key, value)
    });
}

pub(super) fn assert_same(what: &str, theirs: &Frame, ours: &Frame) {
    freeze(format_args!("{what}: frame"), theirs);
    if theirs.0 != ours.0 {
        let at = theirs.0.iter().zip(&ours.0).position(|(a, b)| a != b);
        panic!(
            "{what}: quads differ ({} vs {}), first at {at:?}: {:?} vs {:?}",
            theirs.0.len(),
            ours.0.len(),
            at.map(|i| &theirs.0[i]),
            at.map(|i| &ours.0[i])
        );
    }
    assert_eq!(theirs.1, ours.1, "{what}: underlines");
    assert_eq!(theirs.2, ours.2, "{what}: code copy buttons");
}

/// Theirs then ours of every document, with `marks(rendered text)` applied to each before its frame.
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
        let mut frames = Vec::new();
        for ours in [false, true] {
            show(&view, src, ours, cx);
            let text = rendered(&view, cx);
            let ranges = marks(&text);
            if !ranges.is_empty() {
                mark(&view, &ranges, tint, cx);
            }
            frames.push((frame(cx), text));
        }
        freeze(format_args!("{what}: rendered text"), &frames[0].1);
        assert_eq!(frames[0].1, frames[1].1, "{what}: rendered text");
        assert_same(&what, &frames[0].0, &frames[1].0);
        painted += frames[0].0.0.len();
    }
    // A text-only document paints no quad (glyphs aren't quads); the corpus as a whole must.
    assert!(painted > 0, "the engine painted quads");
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
    show(&view, &src, true, cx);
    let plain = frame(cx);
    let text = rendered(&view, cx);
    let ranges = find_words(&text);
    assert!(ranges.len() >= 3, "the document has matches");
    mark(&view, &ranges, tint, cx);
    let marked = frame(cx);
    assert_ne!(plain.0, marked.0, "the marks paint");
    let state = view.read_with(cx, |v, _| match &v.st {
        St::Ours(s) => s.clone(),
        St::Theirs(_) => unreachable!("ours is on screen"),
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
