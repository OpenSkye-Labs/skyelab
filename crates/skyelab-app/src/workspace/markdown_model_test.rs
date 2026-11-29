//! Own UI kit, stage 7c (.agent/plans/2026-11-29-own-ui-kit-markdown-parser.md), criteria 2, 4 and 6: our markdown
//! model (`skyelab_core::markdown`) parses the corpus as the engine the timeline drew with parsed it: the same
//! rendered text, source map, code blocks, table data and custom (mermaid) blocks. The engine was read only through
//! its public outputs, collected while it drew; since stage 8j-1 those outputs are frozen records
//! (`tests/frozen/<os>/`), written from it before it was removed.

use skyelab_core::markdown::{Block, Custom, Document};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A table's headers, rows, markdown and source span.
pub(super) type TableSeen = (Vec<String>, Vec<Vec<String>>, String, Option<Range<usize>>);

/// What one parse shows through the outputs the engine had.
#[derive(Debug, Default, PartialEq, Clone)]
pub(super) struct Parse {
    pub text: String,
    /// `range_for_source` of each probed source range, in the order of [`probes`].
    pub map: Vec<Option<Range<usize>>>,
    pub codes: Vec<(Option<String>, String)>,
    pub tables: Vec<TableSeen>,
    pub customs: Vec<(String, String, Option<Range<usize>>)>,
}

/// Every one-byte range of `src` and every line's range (without its newline), skipping empty lines.
pub(super) fn probes(src: &str) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = (0..src.len()).map(|i| i..i + 1).collect();
    let mut start = 0;
    for line in src.split_inclusive('\n') {
        let end = start + line.trim_end_matches(['\n', '\r']).len();
        if end > start {
            out.push(start..end);
        }
        start += line.len();
    }
    out
}

/// Mermaid's block parser, as the timeline hands it to the engine.
pub(super) fn mermaid_hook(node: &markdown::mdast::Node, raw: &str) -> Option<Custom> {
    let block = super::mermaid::block(node, raw)?;
    Some(Custom {
        name: super::mermaid::NODE.into(),
        text: block.source.to_string(),
        markdown: raw.to_owned(),
        data: Arc::new(block),
        span: None,
    })
}

/// Ours, read the way the engine's outputs are read.
pub(super) fn ours(doc: &Document, probes: &[Range<usize>]) -> Parse {
    let text = doc.rendered();
    let mut parse = Parse {
        text: text.as_str().to_owned(),
        map: probes.iter().map(|r| text.range_for_source(r.clone())).collect(),
        ..Default::default()
    };
    for block in doc.walk() {
        match block {
            Block::Code(c) => parse.codes.push((c.lang.clone(), c.code.clone())),
            Block::Table(t) => {
                let d = t.data();
                parse.tables.push((d.headers, d.rows, d.markdown, d.span));
            }
            Block::Custom(c) => parse.customs.push((c.name.clone(), c.text.clone(), c.span.clone())),
            _ => {}
        }
    }
    parse
}

pub(super) fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/markdown")
}

/// The corpus documents both parsers must agree on, by name. The HTML files (`html-*.md`) have their own parity
/// test, `markdown_html_parity_test`.
pub(super) fn corpus() -> Vec<(String, String)> {
    let mut docs = Vec::new();
    let mut skipped = Vec::new();
    for entry in std::fs::read_dir(corpus_dir()).expect("the corpus folder") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().expect("a name").to_string_lossy().into_owned();
        if !name.ends_with(".md") {
            continue;
        }
        if name.starts_with("html-") {
            skipped.push(name);
            continue;
        }
        docs.push((name, std::fs::read_to_string(&path).expect("utf-8")));
    }
    skipped.sort();
    let html = [
        "html-blocks.md",
        "html-entities.md",
        "html-inline.md",
        "html-malformed.md",
        "html-nested.md",
        "html-unsafe.md",
    ];
    assert_eq!(skipped, html, "only the HTML files are left out");
    docs.sort();
    assert!(docs.len() >= 9, "the corpus is there: {docs:?}");
    docs
}

/// Checks a parse of ours against the engine's frozen one.
pub(super) fn assert_same(what: &str, ours: &Parse) {
    super::markdown_draw_test::freeze(format_args!("{what}: parse"), ours);
}

#[test]
fn the_corpus_parses_the_same_whole() {
    for (name, src) in corpus() {
        let probes = probes(&src);
        let doc = Document::parse(&src, Some(&mermaid_hook));
        let ours = ours(&doc, &probes);
        assert!(!ours.text.is_empty(), "{name}: it renders");
        assert_same(&name, &ours);
    }
    super::markdown_draw_test::finish_frozen();
}

#[test]
fn html_blocks_keep_their_source() {
    let src = std::fs::read_to_string(corpus_dir().join("html-blocks.md")).expect("the HTML file");
    let doc = Document::parse(&src, None);
    let html: Vec<&str> = doc
        .blocks()
        .iter()
        .filter_map(|b| match b {
            Block::Html { raw, span, .. } => {
                assert_eq!(span.clone().map(|s| &src[s]), Some(raw.as_str()), "the span is the raw HTML");
                Some(raw.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(html.len(), 4, "{html:?}");
    assert!(html[0].starts_with("<details>"));
    assert_eq!(html[3], "<!-- a comment -->");
}

/// Criterion 4: inline marks, through the one public output that shows them, each line as a table cell.
#[test]
fn inline_marks_serialize_the_same_in_table_cells() {
    let cells = std::fs::read_to_string(corpus_dir().join("cells.txt")).expect("cells.txt");
    for cell in cells.lines().filter(|l| !l.is_empty()) {
        // The definition after the table is for the image reference cell.
        let src = format!("| cell |\n|---|\n| {cell} |\n\n[img]: pic.png \"T\"\n");
        let ours = ours(&Document::parse(&src, None), &[]);
        assert_eq!(ours.tables.len(), 1, "{cell}: one table");
        super::markdown_draw_test::freeze(format_args!("cell {cell:?}: tables"), &ours.tables);
        super::markdown_draw_test::freeze(format_args!("cell {cell:?}: rendered text"), &ours.text);
    }
    super::markdown_draw_test::finish_frozen();
}
