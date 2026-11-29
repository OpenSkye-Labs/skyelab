//! Own UI kit, stage 7c (.agent/plans/2026-11-29-own-ui-kit-markdown-parser.md), criterion 3: streamed chunk by
//! chunk, our model (`Document::append`) shows what the engine shows after `push_str`, after every chunk, and ends
//! where a whole parse of the engine's streamed state ends.

use super::markdown_model_test::{
    Engine, assert_same, corpus, corpus_dir, engine, engine_parse, engine_text, mermaid_hook, ours, probes, push,
    show,
};
use gpui::{Entity, TestAppContext, VisualTestContext};
use skyelab_core::markdown::Document;

/// `src` cut into pieces of about `size` bytes, each ending on a char boundary.
pub(super) fn chunks(src: &str, size: usize) -> Vec<&str> {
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

/// Streams `pieces` into a fresh engine state and into our model, comparing the rendered text after each, then
/// everything at the end. `group` pieces are pushed before the engine parses, so it coalesces them into one parse
/// as it does when deltas arrive faster than it parses; ours appends them as one delta, as 7d will.
/// Returns the final rendered text (both agree on it).
pub(super) fn stream(what: &str, pieces: &[&str], group: usize, view: &Entity<Engine>, cx: &mut VisualTestContext) -> String {
    let Some((first, rest)) = pieces.split_first() else { return String::new() };
    show(view, first, cx);
    let mut doc = Document::parse(first, Some(&mermaid_hook));
    let mut texts = vec![engine_text(view, cx)];
    assert_eq!(texts[0], doc.rendered().as_str(), "{what}: after chunk 0");
    for (i, batch) in rest.chunks(group).enumerate() {
        let state = view.read_with(cx, |v, _| v.state.clone());
        let (last, queued) = batch.split_last().expect("a non-empty batch");
        for piece in queued {
            state.update(cx, |s, cx| s.push_str(piece, cx));
        }
        push(view, last, cx);
        doc.append(&batch.concat(), Some(&mermaid_hook));
        texts.push(engine_text(view, cx));
        assert_eq!(texts[i + 1], doc.rendered().as_str(), "{what}: after batch {} ({batch:?})", i + 1);
    }
    super::markdown_draw_test::freeze(format_args!("{what}: the text after every batch"), &texts);
    let src = pieces.concat();
    assert_eq!(doc.source(), src, "{what}: the source");
    let streamed = engine_text(view, cx);
    let probes = probes(&src);
    let theirs = engine_parse(view, &probes, cx);
    assert_eq!(theirs.text, streamed, "{what}: drawing again kept the engine's streamed parse");
    assert_same(what, &src, &probes, &theirs, &ours(&doc, &probes));
    theirs.text
}

#[gpui::test]
fn the_corpus_streams_the_same_in_chunks(cx: &mut TestAppContext) {
    let (view, cx) = engine(cx, "");
    for (name, src) in corpus() {
        let mut sizes = vec![3, 16, 61];
        if src.len() <= 1024 {
            sizes.insert(0, 1);
        }
        for size in sizes {
            stream(&format!("{name} in {size}-byte chunks"), &chunks(&src, size), 1, &view, cx);
        }
        stream(&format!("{name} in 16-byte chunks, 5 per parse"), &chunks(&src, 16), 5, &view, cx);
    }
}

/// The engine's streaming quirk, kept on purpose: an append reparses only the last block, so a reference whose
/// definition arrives in a later block stays literal text, where a whole parse links it.
#[gpui::test]
fn a_reference_defined_later_stays_literal_when_streamed(cx: &mut TestAppContext) {
    let src = std::fs::read_to_string(corpus_dir().join("edge-inline.md")).expect("edge-inline.md");
    let (view, cx) = engine(cx, "");
    let streamed = stream("edge-inline.md in 3-byte chunks", &chunks(&src, 3), 1, &view, cx);
    assert!(streamed.contains("[ref][one]"), "{streamed}");
    let whole = Document::parse(&src, None).rendered().as_str().to_owned();
    assert!(!whole.contains("[ref][one]"), "a whole parse links it: {whole}");
}

#[gpui::test]
fn the_fake_stream_reply_streams_the_same(cx: &mut TestAppContext) {
    let deltas = std::fs::read_to_string(corpus_dir().join("fake-stream.deltas.txt")).expect("the deltas");
    let pieces: Vec<&str> = deltas.split('\u{1e}').collect();
    assert_eq!(pieces.len(), 1500, "fake-stream.sh sends 1,500 deltas");
    let (view, cx) = engine(cx, "");
    let whole = pieces.concat();
    show(&view, &whole, cx);
    let probes = probes(&whole);
    let theirs = engine_parse(&view, &probes, cx);
    let doc = Document::parse(&whole, Some(&mermaid_hook));
    assert_same("the stream reply, whole", &whole, &probes, &theirs, &ours(&doc, &probes));
    stream("the stream reply", &pieces, 1, &view, cx);
    stream("the stream reply, 8 deltas per parse", &pieces, 8, &view, cx);
}
