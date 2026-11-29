//! Own UI kit, stage 7e (.agent/plans/2026-11-29-own-ui-kit-markdown-html.md), criteria 2, 3 and 5: HTML in a
//! reply (blocks, inline tags, tables, entities, comments, unsafe and malformed HTML) converts in our model
//! (`skyelab_core::markdown`) as the engine `ui::markdown` draws with today converts it, parsed whole and streamed,
//! and every link it keeps meets the same click check as a markdown link.

use super::markdown_model_stream_test::{chunks, stream};
use super::markdown_model_test::{
    assert_same, corpus_dir, engine, engine_parse, mermaid_hook, ours, probes, show,
};
use gpui::TestAppContext;
use skyelab_core::markdown::{Block, Document, Paragraph};

/// The HTML documents of the corpus (`html-*.md`), by name.
pub(super) fn html_corpus() -> Vec<(String, String)> {
    let mut docs: Vec<(String, String)> = std::fs::read_dir(corpus_dir())
        .expect("the corpus folder")
        .map(|e| e.expect("an entry").path())
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            (name.starts_with("html-") && name.ends_with(".md"))
                .then(|| (name, std::fs::read_to_string(&path).expect("utf-8")))
        })
        .collect();
    docs.sort();
    let names: Vec<&str> = docs.iter().map(|d| d.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "html-blocks.md",
            "html-entities.md",
            "html-inline.md",
            "html-malformed.md",
            "html-nested.md",
            "html-unsafe.md"
        ],
        "the HTML corpus"
    );
    docs
}

#[gpui::test]
fn html_parses_the_same_whole(cx: &mut TestAppContext) {
    let (view, cx) = engine(cx, "");
    for (name, src) in html_corpus() {
        show(&view, &src, cx);
        let probes = probes(&src);
        let theirs = engine_parse(&view, &probes, cx);
        let doc = Document::parse(&src, Some(&mermaid_hook));
        let ours = ours(&doc, &probes);
        // The engine's tables are told apart by span, or by content when they have none (converted HTML): two
        // identical span-less tables would read as one, so the corpus must have none.
        for (i, t) in ours.tables.iter().enumerate() {
            assert!(
                t.3.is_some() || !ours.tables[..i].contains(t),
                "{name}: a repeated HTML table {t:?}"
            );
        }
        assert_same(&name, &src, &probes, &theirs, &ours);
    }
}

/// A pinned difference: inside inline HTML (`<b>`, `<svg>`, a table cell, a heading, `<pre>`), the engine shows a
/// script's or style's source as text; ours drops it, as it does everywhere else. The rest of the text is the same.
#[gpui::test]
fn scripts_inside_inline_html_drop_where_the_engine_shows_them(cx: &mut TestAppContext) {
    let (view, cx) = engine(cx, "");
    for (src, gone) in [
        ("<p>a <b>b<script>alert('b')</script></b> c</p>\n", "alert('b')"),
        ("<div><svg><script>alert('svg')</script><text>svg text</text></svg></div>\n", "alert('svg')"),
        ("<table><tr><td>t<style>td { color: red }</style></td></tr></table>\n", "td { color: red }"),
        ("<h2>h<script>go()</script></h2>\n", "go()"),
    ] {
        show(&view, src, cx);
        let probes = probes(src);
        let theirs = engine_parse(&view, &probes, cx);
        let ours = Document::parse(src, None).rendered().as_str().to_owned();
        super::markdown_draw_test::freeze(format_args!("{src:?}: rendered text"), &theirs.text);
        assert!(theirs.text.contains(gone), "the engine shows {gone:?}: {:?}", theirs.text);
        assert!(!ours.contains(gone), "ours drops {gone:?}: {ours:?}");
        assert_eq!(theirs.text.replacen(gone, "", 1), ours, "{src}: the rest is the same");
    }
}

#[gpui::test]
fn html_streams_the_same_in_chunks(cx: &mut TestAppContext) {
    let (view, cx) = engine(cx, "");
    for (name, src) in html_corpus() {
        let mut sizes = vec![3, 16, 61];
        if src.len() <= 1024 {
            sizes.insert(0, 1);
        }
        for size in sizes {
            stream(
                &format!("{name} in {size}-byte chunks"),
                &chunks(&src, size),
                1,
                &view,
                cx,
            );
        }
        stream(
            &format!("{name} in 16-byte chunks, 5 per parse"),
            &chunks(&src, 16),
            5,
            &view,
            cx,
        );
    }
}

/// Every link URL in `blocks`, from text marks and images, inside HTML blocks too.
fn links(blocks: &[Block], out: &mut Vec<String>) {
    fn para(p: &Paragraph, out: &mut Vec<String>) {
        for inline in &p.inlines {
            out.extend(
                inline
                    .marks
                    .iter()
                    .filter_map(|(_, m)| m.link.as_ref().map(|l| l.url.clone())),
            );
            out.extend(
                inline
                    .image
                    .as_ref()
                    .and_then(|i| i.link.as_ref())
                    .map(|l| l.url.clone()),
            );
        }
    }
    for block in blocks {
        match block {
            Block::Paragraph(p) | Block::Heading { text: p, .. } => para(p, out),
            Block::Table(t) => t.rows.iter().flatten().for_each(|p| para(p, out)),
            Block::Quote { children, .. }
            | Block::Item { children, .. }
            | Block::Html { children, .. } => {
                links(children, out);
            }
            Block::List { items, .. } => links(items, out),
            _ => {}
        }
    }
}

#[test]
fn html_links_meet_the_markdown_link_check() {
    let src = std::fs::read_to_string(corpus_dir().join("html-unsafe.md")).expect("html-unsafe.md");
    let doc = Document::parse(&src, None);
    let mut urls = Vec::new();
    links(doc.blocks(), &mut urls);
    assert_eq!(
        urls,
        [
            "javascript:alert('js')",
            "javascript:alert(2)",
            "file:///etc/passwd",
            ""
        ],
        "HTML links keep their URL as written, decoded, for the click check"
    );
    for url in &urls {
        assert!(
            !super::thread_render::opens_in_browser(url),
            "{url} must not open"
        );
    }
    let nested =
        std::fs::read_to_string(corpus_dir().join("html-nested.md")).expect("html-nested.md");
    let mut urls = Vec::new();
    links(Document::parse(&nested, None).blocks(), &mut urls);
    assert!(
        urls.contains(&"https://example.com/a".to_owned()),
        "{urls:?}"
    );
    assert!(
        urls.iter()
            .all(|u| super::thread_render::opens_in_browser(u)),
        "{urls:?}"
    );
}
