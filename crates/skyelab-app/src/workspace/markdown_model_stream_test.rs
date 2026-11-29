//! Own UI kit, stage 7c (.agent/plans/2026-11-29-own-ui-kit-markdown-parser.md), criterion 3: streamed chunk by
//! chunk, our model (`Document::append`) shows what the engine showed after `push_str` (frozen records since 8j-1),
//! after every chunk, and ends where a whole parse of the engine's streamed state ended.

use super::markdown_model_test::{assert_same, corpus, corpus_dir, mermaid_hook, ours, probes};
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

/// Streams `pieces` into our model, checking the rendered text after each batch, then everything at the end, against
/// what the engine showed (frozen). `group` pieces went into the engine before it parsed, so it coalesced them into one
/// parse as it does when deltas arrive faster than it parses; ours appends them as one delta, as 7d will.
/// Returns the final rendered text.
pub(super) fn stream(what: &str, pieces: &[&str], group: usize) -> String {
    let Some((first, rest)) = pieces.split_first() else { return String::new() };
    let mut doc = Document::parse(first, Some(&mermaid_hook));
    let mut texts = vec![doc.rendered().as_str().to_owned()];
    for batch in rest.chunks(group) {
        doc.append(&batch.concat(), Some(&mermaid_hook));
        texts.push(doc.rendered().as_str().to_owned());
    }
    super::markdown_draw_test::freeze(format_args!("{what}: the text after every batch"), &texts);
    let src = pieces.concat();
    assert_eq!(doc.source(), src, "{what}: the source");
    let probes = probes(&src);
    let ours = ours(&doc, &probes);
    assert_same(what, &ours);
    ours.text
}

#[test]
fn the_corpus_streams_the_same_in_chunks() {
    for (name, src) in corpus() {
        let mut sizes = vec![3, 16, 61];
        if src.len() <= 1024 {
            sizes.insert(0, 1);
        }
        for size in sizes {
            stream(&format!("{name} in {size}-byte chunks"), &chunks(&src, size), 1);
        }
        stream(&format!("{name} in 16-byte chunks, 5 per parse"), &chunks(&src, 16), 5);
    }
    super::markdown_draw_test::finish_frozen();
}

/// The engine's streaming quirk, kept on purpose: an append reparses only the last block, so a reference whose
/// definition arrives in a later block stays literal text, where a whole parse links it.
#[test]
fn a_reference_defined_later_stays_literal_when_streamed() {
    let src = std::fs::read_to_string(corpus_dir().join("edge-inline.md")).expect("edge-inline.md");
    let streamed = stream("edge-inline.md in 3-byte chunks", &chunks(&src, 3), 1);
    super::markdown_draw_test::finish_frozen();
    assert!(streamed.contains("[ref][one]"), "{streamed}");
    let whole = Document::parse(&src, None).rendered().as_str().to_owned();
    assert!(!whole.contains("[ref][one]"), "a whole parse links it: {whole}");
}

#[test]
fn the_fake_stream_reply_streams_the_same() {
    let deltas = std::fs::read_to_string(corpus_dir().join("fake-stream.deltas.txt")).expect("the deltas");
    let pieces: Vec<&str> = deltas.split('\u{1e}').collect();
    assert_eq!(pieces.len(), 1500, "fake-stream.sh sends 1,500 deltas");
    let whole = pieces.concat();
    let probes = probes(&whole);
    let doc = Document::parse(&whole, Some(&mermaid_hook));
    assert_same("the stream reply, whole", &ours(&doc, &probes));
    stream("the stream reply", &pieces, 1);
    stream("the stream reply, 8 deltas per parse", &pieces, 8);
    super::markdown_draw_test::finish_frozen();
}
