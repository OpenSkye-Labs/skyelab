//! Own UI kit, stage 7d-1 (.agent/plans/2026-11-29-own-ui-kit-markdown-drawing.md), criterion 4: streamed text draws
//! alike after every parse (fade off), parses when and where the engine parses (appends and long replaces in the
//! background, short replaces at once), coalesces queued appends into one parse, and keeps element state (the mermaid
//! card's toggle) across appends.

use super::markdown_draw_test::{Frame, Pair, St, frame, rendered, show, window};
use crate::ui::markdown::own;
use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};

fn chunks(src: &str, size: usize) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    while start < src.len() {
        let mut end = (start + size).min(src.len());
        while !src.is_char_boundary(end) {
            end += 1;
        }
        out.push(&src[start..end]);
        start = end;
    }
    out
}

/// Sets the whole text so far (as `timeline_text::markdown` does each frame) on the engine on screen.
pub(super) fn set_text(view: &Entity<Pair>, text: &str, cx: &mut VisualTestContext) {
    let st = view.read_with(cx, |v, _| match &v.st {
        St::Theirs(s) => Err(s.clone()),
        St::Ours(s) => Ok(s.clone()),
    });
    match st {
        Err(s) => s.update(cx, |s, cx| s.set_text(text, cx)),
        Ok(s) => s.update(cx, |s, cx| s.set_text(text, cx)),
    }
}

fn ours(view: &Entity<Pair>, cx: &mut VisualTestContext) -> Entity<own::TextViewState> {
    view.read_with(cx, |v, _| match &v.st {
        St::Ours(s) => s.clone(),
        St::Theirs(_) => unreachable!("ours is on screen"),
    })
}

/// Streams `pieces` into one engine, `group` set_text calls per parse, and returns the frame after every parse.
fn stream(view: &Entity<Pair>, pieces: &[&str], group: usize, is_ours: bool, cx: &mut VisualTestContext) -> Vec<(String, Frame)> {
    let Some((first, rest)) = pieces.split_first() else { return Vec::new() };
    show(view, first, is_ours, cx);
    let mut text = first.to_string();
    let mut out = vec![(rendered(view, cx), frame(cx))];
    for batch in rest.chunks(group) {
        for piece in batch {
            text.push_str(piece);
            set_text(view, &text, cx);
        }
        out.push((rendered(view, cx), frame(cx)));
    }
    out
}

#[gpui::test]
fn the_corpus_streams_the_same_in_chunks(cx: &mut TestAppContext) {
    let docs = super::markdown_draw_test::docs();
    let (view, cx) = window(cx, "", false, 640.);
    for (name, src) in &docs {
        for size in [3, 16, 61] {
            let pieces = chunks(src, size);
            for group in [1, 5] {
                let theirs = stream(&view, &pieces, group, false, cx);
                let ours = stream(&view, &pieces, group, true, cx);
                super::markdown_draw_test::freeze(format_args!("{name} by {size} x{group}: every parse"), &theirs);
                assert_eq!(theirs.len(), ours.len());
                for (i, (t, o)) in theirs.iter().zip(&ours).enumerate() {
                    assert_eq!(t.0, o.0, "{name} by {size} x{group}: rendered text after parse {i}");
                    assert_eq!(t.1, o.1, "{name} by {size} x{group}: frame after parse {i}");
                }
            }
        }
    }
}

#[gpui::test]
fn the_fake_stream_reply_streams_the_same(cx: &mut TestAppContext) {
    let deltas = std::fs::read_to_string(super::markdown_model_test::corpus_dir().join("fake-stream.deltas.txt"))
        .expect("the recorded deltas");
    let pieces: Vec<&str> = deltas.split('\u{1e}').collect();
    assert_eq!(pieces.len(), 1500, "the recorded deltas");
    let (view, cx) = window(cx, "", true, 640.);
    let theirs = stream(&view, &pieces, 8, false, cx);
    let ours = stream(&view, &pieces, 8, true, cx);
    super::markdown_draw_test::freeze("every parse", &theirs);
    for (i, (t, o)) in theirs.iter().zip(&ours).enumerate() {
        assert_eq!(t.0, o.0, "rendered text after parse {i}");
        assert_eq!(t.1, o.1, "frame after parse {i}");
    }
}

/// Appends parse in the background on both: right after `set_text` the previous text still shows; a full replace
/// of 4 KB or less shows at once, a longer one only after its background parse.
#[gpui::test]
fn both_parse_on_the_same_thread(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, "", false, 640.);
    let long = "word ".repeat(1000); // 5,000 bytes
    for is_ours in [false, true] {
        let who = if is_ours { "ours" } else { "the engine" };
        show(&view, "Hello", is_ours, cx);
        set_text(&view, "Hello there", cx);
        assert_eq!(rendered(&view, cx), "Hello\n", "{who}: an append waits for its background parse");
        cx.run_until_parked();
        assert_eq!(rendered(&view, cx), "Hello there\n", "{who}: then shows");
        set_text(&view, "Other short text", cx);
        assert_eq!(rendered(&view, cx), "Other short text\n", "{who}: a short replace parses at once");
        set_text(&view, &long, cx);
        assert_eq!(rendered(&view, cx), "Other short text\n", "{who}: a long replace parses in the background");
        cx.run_until_parked();
        assert_eq!(rendered(&view, cx), format!("{}\n", long.trim_end()), "{who}: then shows");
    }
}

/// Appends queued before a parse runs are parsed together: one parse, from the last top-level block's start.
#[gpui::test]
fn queued_appends_parse_once(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, "", false, 640.);
    show(&view, "# Title\n\nFirst paragraph.\n\nSecond", true, cx);
    let state = ours(&view, cx);
    let start = "# Title\n\nFirst paragraph.\n\n".len();
    let parses = state.read_with(cx, |s, _| s.parse_count());
    let mut text = "# Title\n\nFirst paragraph.\n\nSecond".to_owned();
    for piece in [" part", " grows", " longer."] {
        text.push_str(piece);
        set_text(&view, &text, cx);
    }
    cx.run_until_parked();
    state.read_with(cx, |s, _| {
        assert_eq!(s.parse_count(), parses + 1, "three queued appends, one parse");
        assert_eq!(s.last_parse(), start..text.len(), "from the last block's start to the end");
    });
    assert_eq!(rendered(&view, cx), "Title\nFirst paragraph.\nSecond part grows longer.\n");
}

/// A code block's copy button keeps its "Copied" state (element state under the view's ids) while text streams in
/// after the block, on both engines.
#[gpui::test]
fn element_state_survives_appends(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, "", false, 640.);
    let copied = |cx: &mut VisualTestContext| {
        cx.update(|window, _| crate::ui::test_support::snapshots(window))
            .into_iter()
            .find(|s| s.label() == Some("Copy code") && s.visible())
            .map(|s| (s.bounds().center(), s.description() == Some("Copied")))
    };
    for is_ours in [false, true] {
        let who = if is_ours { "ours" } else { "the engine" };
        let mut text = "Intro\n\n```rust\nfn a() {}\n```\n".to_owned();
        show(&view, &text, is_ours, cx);
        let (at, before) = copied(cx).expect("the block's copy button");
        assert!(!before, "{who}: not copied yet");
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        let _ = frame(cx);
        assert_eq!(copied(cx).map(|c| c.1), Some(true), "{who}: copied");
        for piece in ["\nMore", " text", " after the block.\n"] {
            text.push_str(piece);
            set_text(&view, &text, cx);
            let _ = frame(cx);
        }
        assert_eq!(copied(cx).map(|c| c.1), Some(true), "{who}: still copied after appends");
    }
}

/// The fade in a drawn view: right after an append the new bold word and link paint differently from their
/// settled look (they start transparent) on both engines; once the fade's 280 ms are over the frame equals the settled
/// one. (Whether the view then stops asking for frames can't be read in a test window, where every draw renders the
/// root: criterion 10's render counts check it live.)
#[gpui::test]
fn a_live_append_fades_in_and_then_stops(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (view, cx) = window(cx, "", false, 640.);
    let start = "Words first.\n\nThen ";
    let end = "**bold** and [a link](https://example.com).\n";
    for is_ours in [false, true] {
        let who = if is_ours { "ours" } else { "the engine" };
        show(&view, &format!("{start}{end}"), is_ours, cx);
        let settled = frame(cx);
        show(&view, start, is_ours, cx);
        view.update(cx, |v, cx| {
            v.live = true;
            cx.notify();
        });
        let _ = frame(cx);
        set_text(&view, &format!("{start}{end}"), cx);
        let fading = frame(cx);
        assert_ne!(fading, settled, "{who}: the appended link starts faded");
        std::thread::sleep(std::time::Duration::from_millis(400));
        let done = frame(cx);
        assert_eq!(done, settled, "{who}: after the fade the frame is the settled one");
        view.update(cx, |v, cx| {
            v.live = false;
            cx.notify();
        });
    }
}
