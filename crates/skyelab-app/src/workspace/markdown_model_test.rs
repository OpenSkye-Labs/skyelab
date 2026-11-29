//! Own UI kit, stage 7c (.agent/plans/2026-11-29-own-ui-kit-markdown-parser.md), criteria 2, 4 and 6: our markdown
//! model (`skyelab_core::markdown`) parses the corpus as the engine `ui::markdown` draws with today parses it: the
//! same rendered text, source map, code blocks, table data and custom (mermaid) blocks. The engine is read only
//! through its public outputs, collected while it draws.

use crate::ui::{self, markdown::engine::{TextView, TextViewState}};
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};
use skyelab_core::markdown::{Block, Custom, Document};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// A table's headers, rows, markdown and source span.
pub(super) type TableSeen = (Vec<String>, Vec<Vec<String>>, String, Option<Range<usize>>);

/// What one parse shows through the engine's public outputs.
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

#[derive(Default)]
struct Seen {
    /// With the block's address in the engine's document, which tells a block seen again from its twin.
    codes: Vec<(usize, (Option<String>, String))>,
    tables: Vec<TableSeen>,
    customs: Vec<(String, String, Option<Range<usize>>)>,
}

pub(super) struct Engine {
    pub state: Entity<TextViewState>,
    seen: Arc<Mutex<Seen>>,
}

impl Render for Engine {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(ui::ActiveTheme::theme(&**cx).font_size);
        let (codes, tables, customs) = (self.seen.clone(), self.seen.clone(), self.seen.clone());
        let view = TextView::new(&self.state)
            .markdown_block_parser(super::mermaid::parse_engine)
            .markdown_block_renderer(super::mermaid::NODE, move |node, _, _| {
                let mut s = customs.lock().expect("not poisoned");
                s.customs.push((node.name().to_owned(), node.as_text().to_owned(), node.source_range()));
                div()
            })
            .code_block_actions(move |block, _, _| {
                let mut s = codes.lock().expect("not poisoned");
                let at = std::ptr::from_ref(block) as usize;
                s.codes.push((at, (block.lang().map(|l| l.to_string()), block.code().to_string())));
                div()
            })
            .table_actions(move |t, _, _| {
                let mut s = tables.lock().expect("not poisoned");
                s.tables.push((t.headers.clone(), t.rows.clone(), t.markdown.clone(), t.span.clone()));
                div()
            });
        div().w(px(900.)).child(view)
    }
}

/// The engine, in a window, holding `src`.
pub(super) fn engine<'a>(cx: &'a mut TestAppContext, src: &str) -> (Entity<Engine>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ui::install_theme(cx).expect("the bundled themes parse");
    });
    let state = cx.new(|cx| TextViewState::markdown(src, cx));
    let (view, cx) = cx.add_window_view(|_, _| Engine {
        state,
        seen: Default::default(),
    });
    cx.run_until_parked();
    (view, cx)
}

/// Puts a fresh engine state holding `src` in the view and draws it once, so the view hands it mermaid's block
/// parser (a state that was never drawn parses without it, and its first draw reparses it whole).
pub(super) fn show(view: &Entity<Engine>, src: &str, cx: &mut VisualTestContext) {
    let fresh = cx.new(|cx| TextViewState::markdown(src, cx));
    view.update(cx, |v, cx| {
        v.state = fresh;
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

/// Appends `chunk` and lets the engine parse it before anything else arrives.
pub(super) fn push(view: &Entity<Engine>, chunk: &str, cx: &mut VisualTestContext) {
    let state = view.read_with(cx, |v, _| v.state.clone());
    state.update(cx, |s, cx| s.push_str(chunk, cx));
    cx.run_until_parked();
}

/// The engine's rendered text as of its last parse.
pub(super) fn engine_text(view: &Entity<Engine>, cx: &mut VisualTestContext) -> String {
    let state = view.read_with(cx, |v, _| v.state.clone());
    state.read_with(cx, |s, _| s.rendered_text().as_str().to_owned())
}

/// Everything the engine shows of its current parse: drawn once more to collect its blocks.
pub(super) fn engine_parse(view: &Entity<Engine>, probes: &[Range<usize>], cx: &mut VisualTestContext) -> Parse {
    cx.run_until_parked();
    let (state, seen) = view.read_with(cx, |v, _| (v.state.clone(), v.seen.clone()));
    *seen.lock().expect("not poisoned") = Seen::default();
    state.update(cx, |_, cx| cx.notify());
    view.update(cx, |_, cx| cx.notify());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let text = state.read_with(cx, |s, _| s.rendered_text());
    let seen = std::mem::take(&mut *seen.lock().expect("not poisoned"));
    Parse {
        text: text.as_str().to_owned(),
        map: probes.iter().map(|r| text.range_for_source(r.clone())).collect(),
        codes: first_by(seen.codes, |c| c.0).into_iter().map(|c| c.1).collect(),
        // Converted HTML tables have no span: those are told apart by what they hold.
        tables: first_by(seen.tables, |t| (t.3.clone(), t.3.is_none().then(|| t.clone()))),
        customs: first_by(seen.customs, |c| c.2.clone()),
    }
}

/// The engine calls the block hooks on more than one pass of a draw, each in document order: the first of each
/// block, by `key`, in the order seen.
fn first_by<T, K: PartialEq>(seen: Vec<T>, key: impl Fn(&T) -> K) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for item in seen {
        if !out.iter().any(|o| key(o) == key(&item)) {
            out.push(item);
        }
    }
    out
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

/// The first difference between two parses, named, so a failure says where to look.
pub(super) fn assert_same(what: &str, src: &str, probes: &[Range<usize>], theirs: &Parse, ours: &Parse) {
    super::markdown_draw_test::freeze(format_args!("{what}: parse"), theirs);
    assert_eq!(theirs.text, ours.text, "{what}: rendered text");
    for (i, r) in probes.iter().enumerate() {
        assert_eq!(theirs.map[i], ours.map[i], "{what}: source {r:?} ({:?})", src.get(r.clone()));
    }
    assert_eq!(theirs.codes, ours.codes, "{what}: code blocks");
    assert_eq!(theirs.tables, ours.tables, "{what}: tables");
    assert_eq!(theirs.customs, ours.customs, "{what}: custom blocks");
}

#[gpui::test]
fn the_corpus_parses_the_same_whole(cx: &mut TestAppContext) {
    let (view, cx) = engine(cx, "");
    for (name, src) in corpus() {
        // A fresh state per document: `set_text` appends when the new text extends the old.
        show(&view, &src, cx);
        let probes = probes(&src);
        let theirs = engine_parse(&view, &probes, cx);
        assert!(!theirs.text.is_empty(), "{name}: the engine drew it");
        let doc = Document::parse(&src, Some(&mermaid_hook));
        assert_same(&name, &src, &probes, &theirs, &ours(&doc, &probes));
    }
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
#[gpui::test]
fn inline_marks_serialize_the_same_in_table_cells(cx: &mut TestAppContext) {
    let cells = std::fs::read_to_string(corpus_dir().join("cells.txt")).expect("cells.txt");
    let (view, cx) = engine(cx, "");
    for cell in cells.lines().filter(|l| !l.is_empty()) {
        // The definition after the table is for the image reference cell.
        let src = format!("| cell |\n|---|\n| {cell} |\n\n[img]: pic.png \"T\"\n");
        show(&view, &src, cx);
        let theirs = engine_parse(&view, &[], cx);
        assert_eq!(theirs.tables.len(), 1, "{cell}: one table drawn");
        let ours = ours(&Document::parse(&src, None), &[]);
        super::markdown_draw_test::freeze(format_args!("cell {cell:?}: tables"), &theirs.tables);
        super::markdown_draw_test::freeze(format_args!("cell {cell:?}: rendered text"), &theirs.text);
        assert_eq!(theirs.tables, ours.tables, "cell {cell:?}");
        assert_eq!(theirs.text, ours.text, "cell {cell:?}: rendered text");
    }
}
