//! Own UI kit, stage 7c (.agent/plans/2026-11-29-own-ui-kit-markdown-parser.md), criteria 1, 5 and 6: our markdown
//! model holds each block kind, inline mark and source span; streaming appends reparse only the last top-level
//! block; HTML blocks stay raw.

use super::markdown::{Align, Block, Custom, Document, Mark, Paragraph};
use std::sync::Arc;

fn parse(src: &str) -> Document {
    Document::parse(src, None)
}

fn first_para(doc: &Document) -> &Paragraph {
    doc.walk()
        .find_map(|b| match b {
            Block::Paragraph(p) => Some(p),
            _ => None,
        })
        .expect("a paragraph")
}

/// The marked runs of a paragraph as (text, mark), adjacent runs with equal marks merged, unmarked runs left out.
fn runs(p: &Paragraph) -> Vec<(String, Mark)> {
    let mut out: Vec<(String, Mark)> = Vec::new();
    for inline in &p.inlines {
        for (range, mark) in &inline.marks {
            let text = &inline.text[range.clone()];
            match out.last_mut() {
                Some((t, m)) if m == mark => t.push_str(text),
                _ => out.push((text.to_owned(), mark.clone())),
            }
        }
    }
    out.retain(|(_, m)| *m != Mark::default());
    out
}

#[test]
fn headings_atx_and_setext() {
    let doc = parse("# One #\n\nTwo\n===\n\nThree\n---\n\n###### Six\n\n####### seven\n");
    let heads: Vec<(u8, String)> = doc
        .walk()
        .filter_map(|b| match b {
            Block::Heading { level, text, .. } => Some((*level, text.text())),
            _ => None,
        })
        .collect();
    assert_eq!(
        heads,
        [
            (1, "One".into()),
            (1, "Two".into()),
            (2, "Three".into()),
            (6, "Six".into())
        ]
    );
    assert_eq!(
        doc.rendered().as_str(),
        "One\nTwo\nThree\nSix\n####### seven\n"
    );
    let Block::Heading { span, .. } = &doc.blocks()[0] else {
        panic!("heading")
    };
    assert_eq!(span.clone(), Some(0..7));
}

#[test]
fn quotes_nest_and_hold_lists_and_fences() {
    let doc = parse("> one\n>> two\n> > > three\n\n> - item\n> ```js\n> x\n> ```\n");
    let depth = |b: &Block| -> usize {
        let mut d = 0;
        let mut cur = b;
        while let Block::Quote { children, .. } = cur {
            d += 1;
            match children.iter().find(|c| matches!(c, Block::Quote { .. })) {
                Some(c) => cur = c,
                None => break,
            }
        }
        d
    };
    assert_eq!(depth(&doc.blocks()[0]), 3);
    let Block::Quote { children, .. } = &doc.blocks()[1] else {
        panic!("quote")
    };
    assert!(matches!(children[0], Block::List { .. }));
    assert!(
        children.iter().any(
            |c| matches!(c, Block::Code(c) if c.lang.as_deref() == Some("js") && c.code == "x")
        )
    );
}

#[test]
fn lists_keep_order_start_spread_and_tasks() {
    let doc = parse(
        "7. seven\n8. eight\n\n1) paren\n\n- tight\n- two\n\n* loose\n\n  more\n\n* two\n\n+ [x] done\n+ [ ] open\n  - nested\n",
    );
    let lists: Vec<(bool, Option<u32>, usize)> = doc
        .blocks()
        .iter()
        .filter_map(|b| match b {
            Block::List {
                ordered,
                start,
                items,
                ..
            } => Some((*ordered, *start, items.len())),
            _ => None,
        })
        .collect();
    assert_eq!(
        lists,
        [
            (true, Some(7), 2),
            (true, Some(1), 1),
            (false, None, 2),
            (false, None, 2),
            (false, None, 2)
        ]
    );
    let spread: Vec<bool> = doc
        .walk()
        .filter_map(|b| match b {
            Block::Item { spread, .. } => Some(*spread),
            _ => None,
        })
        .collect();
    // An item is spread when blank lines part its own children.
    assert_eq!(&spread[3..7], [false, false, true, false]);
    let tasks: Vec<(Option<bool>, Option<std::ops::Range<usize>>)> = doc
        .walk()
        .filter_map(|b| match b {
            Block::Item {
                checked: Some(c),
                task_marker,
                ..
            } => Some((Some(*c), task_marker.clone())),
            _ => None,
        })
        .collect();
    let src = doc.source();
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].0, Some(true));
    assert_eq!(&src[tasks[0].1.clone().expect("marker")], "[x]");
    assert_eq!(&src[tasks[1].1.clone().expect("marker")], "[ ]");
    assert!(doc.rendered().as_str().contains("done\nopen\nnested\n"));
}

#[test]
fn code_blocks_keep_language_meta_and_text() {
    let doc = parse(
        "```rust,ignore extra meta\nfn a() {}\n```\n\n~~~py\nx\n~~~\n\n````md\n```in```\n````\n\n    indented\n    code\n\n```\nopen fence",
    );
    let codes: Vec<(Option<&str>, Option<&str>, &str)> = doc
        .walk()
        .filter_map(|b| match b {
            Block::Code(c) => Some((c.lang.as_deref(), c.meta.as_deref(), c.code.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        codes,
        [
            (Some("rust,ignore"), Some("extra meta"), "fn a() {}"),
            (Some("py"), None, "x"),
            (Some("md"), None, "```in```"),
            (None, None, "indented\ncode"),
            (None, None, "open fence"),
        ]
    );
}

#[test]
fn tables_keep_alignment_cells_and_data() {
    let doc = parse(
        "| l | c | r | n |\n|:--|:-:|--:|---|\n| a \\| b | `x` | **b** | [l](u) |\n| ragged |\n",
    );
    let Block::Table(table) = &doc.blocks()[0] else {
        panic!("table")
    };
    assert_eq!(
        table.aligns,
        [Align::Left, Align::Center, Align::Right, Align::None]
    );
    let data = table.data();
    assert_eq!(data.headers, ["l", "c", "r", "n"]);
    assert_eq!(data.rows[0], ["a | b", "x", "b", "l"]);
    assert_eq!(data.rows[1][0], "ragged");
    assert!(
        data.markdown
            .starts_with("| l | c | r | n |\n| :-- | :-: | --: | :-- |\n"),
        "{}",
        data.markdown
    );
    assert!(data.markdown.contains("a \\| b"), "{}", data.markdown);
    assert_eq!(data.span, Some(0..doc.source().len() - 1));
    // Each row ends in a newline, then the block ends in its own.
    assert_eq!(doc.rendered().as_str(), "l c r n\na | b x b l\nragged\n\n");
}

#[test]
fn rules_definitions_footnotes_and_math() {
    let doc = parse(
        "a\n\n***\n\n[one]: https://e.com/1 \"T\"\n\nref[^n]\n\n[^n]: note *it*\n\n$$\nE = mc^2\n$$\n",
    );
    assert!(doc.walk().any(|b| matches!(b, Block::Rule { .. })));
    assert!(doc.walk().any(
        |b| matches!(b, Block::Definition { identifier, url, title, .. }
        if identifier == "one" && url == "https://e.com/1" && title.as_deref() == Some("T"))
    ));
    assert!(
        doc.walk()
            .any(|b| matches!(b, Block::Code(c) if c.lang.is_none() && c.code == "E = mc^2"))
    );
    let text = doc.rendered();
    assert!(
        text.as_str().contains("ref[n]\n[n]: note it\n"),
        "{:?}",
        text.as_str()
    );
}

#[test]
fn inline_marks() {
    let doc = parse(
        "**b** *i* ***bi*** ~~s~~ `c` [l](https://e.com \"T\") <https://a.e> <b>hb</b> <u>hu</u> <mark>hm</mark>",
    );
    let r = runs(first_para(&doc));
    let find = |t: &str| {
        r.iter()
            .find(|(x, _)| x == t)
            .map(|(_, m)| m.clone())
            .unwrap_or_else(|| panic!("{t}: {r:?}"))
    };
    assert!(find("b").bold && !find("b").italic);
    assert!(find("i").italic);
    assert!(find("bi").bold && find("bi").italic);
    assert!(find("s").strikethrough);
    assert!(find("c").code);
    let link = find("l").link.expect("link");
    assert_eq!(
        (link.url.as_str(), link.title.as_deref()),
        ("https://e.com", Some("T"))
    );
    assert_eq!(
        find("https://a.e").link.expect("autolink").url,
        "https://a.e"
    );
    assert!(find("hb").bold);
    assert!(find("hu").underline);
    assert!(find("hm").highlight.is_some());
}

#[test]
fn reference_links_images_and_breaks() {
    let doc = parse("[ref][one] ![alt](i.png \"p\") a  \nb\\\nc<br>d\n\n[one]: https://e.com/1\n");
    let p = first_para(&doc);
    let r = runs(p);
    let link = r
        .iter()
        .find(|(t, _)| t == "ref")
        .and_then(|(_, m)| m.link.clone())
        .expect("ref link");
    assert_eq!(link.identifier.as_deref(), Some("one"));
    assert_eq!(
        doc.definition("one").map(|d| d.url.as_str()),
        Some("https://e.com/1")
    );
    let image = p
        .inlines
        .iter()
        .find_map(|i| i.image.as_ref())
        .expect("image");
    assert_eq!(
        (image.url.as_str(), image.title.as_deref()),
        ("i.png", Some("p"))
    );
    assert!(p.text().ends_with("a\nb\nc\nd"), "{:?}", p.text());
}

#[test]
fn escapes_and_entities_map_to_their_whole_source() {
    let doc = parse("a\\*b &amp; c");
    let text = doc.rendered();
    assert_eq!(text.as_str(), "a*b & c\n");
    assert_eq!(
        text.range_for_source(1..2),
        Some(1..2),
        "the escape maps whole"
    );
    assert_eq!(
        text.range_for_source(5..6),
        Some(4..5),
        "inside the entity maps to its char"
    );
    assert_eq!(text.range_for_source(0..1), Some(0..1));
}

#[test]
fn dollar_text_stays_literal_and_math_with_markup_reparses() {
    let doc = parse("cost $5 and $10 then $a **b** c$");
    let p = first_para(&doc);
    assert_eq!(p.text(), "cost $5 and $10 then $a b c$");
    assert!(runs(p).iter().any(|(t, m)| t == "b" && m.bold));
}

#[test]
fn html_blocks_stay_raw_with_their_span() {
    let src = "<details>\n<summary>S</summary>\n\nInner\n\n</details>\n\ntext\n";
    let doc = parse(src);
    let html: Vec<(&str, Option<std::ops::Range<usize>>)> = doc
        .blocks()
        .iter()
        .filter_map(|b| match b {
            Block::Html { raw, span, .. } => Some((raw.as_str(), span.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(html[0].0, "<details>\n<summary>S</summary>");
    assert_eq!(html[0].1, Some(0..30));
    assert_eq!(html.last().map(|h| h.0), Some("</details>"));
}

#[test]
fn a_block_parser_claims_its_block() {
    let hook = |node: &markdown::mdast::Node, raw: &str| -> Option<Custom> {
        let markdown::mdast::Node::Code(code) = node else {
            return None;
        };
        (code.lang.as_deref() == Some("mermaid")).then(|| Custom {
            name: "mermaid".into(),
            text: code.value.clone(),
            markdown: raw.to_owned(),
            data: Arc::new(code.value.len()),
            span: None,
        })
    };
    let src = "intro\n\n```mermaid\ngraph LR\n```\n\n```rust\nx\n```\n";
    let doc = Document::parse(src, Some(&hook));
    let customs: Vec<&Custom> = doc
        .walk()
        .filter_map(|b| match b {
            Block::Custom(c) => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!(customs.len(), 1);
    assert_eq!(customs[0].text, "graph LR");
    assert_eq!(customs[0].span, Some(7..30));
    assert_eq!(customs[0].data.downcast_ref::<usize>(), Some(&8));
    assert_eq!(doc.rendered().as_str(), "intro\ngraph LR\nx\n");
}

#[test]
fn crlf_sources_render_without_carriage_returns() {
    let doc = parse("one\r\ntwo\r\n\r\n```\r\ncode\r\n```\r\n");
    assert!(
        !doc.rendered().as_str().contains('\r'),
        "{:?}",
        doc.rendered().as_str()
    );
}

#[test]
fn append_reparses_only_the_last_top_level_block() {
    let blocks = [
        "# Title\n\n",
        "para one\n\n",
        "- a\n- b\n\n",
        "```rust\nfn x() {}\n```\n\n",
        "| a |\n|---|\n| 1 |\n\n",
        "end",
    ];
    let mut doc = Document::parse(blocks[0], None);
    for chunk in &blocks[1..] {
        let before = doc.source().len();
        let last_start = doc
            .blocks()
            .last()
            .and_then(Block::span)
            .map_or(before, |s| s.start);
        doc.append(chunk, None);
        assert_eq!(
            doc.last_parse(),
            last_start..doc.source().len(),
            "after {chunk:?}"
        );
    }
    assert_eq!(doc.source(), blocks.concat());
    assert_eq!(
        doc.rendered().as_str(),
        Document::parse(&blocks.concat(), None).rendered().as_str()
    );
}

#[test]
fn append_continues_an_open_fence_and_list() {
    let mut doc = Document::parse("```rust\nfn a", None);
    doc.append("() {}\n```\n\n- one", None);
    doc.append("\n- two", None);
    let codes = doc.walk().filter(|b| matches!(b, Block::Code(_))).count();
    let items = doc
        .walk()
        .filter(|b| matches!(b, Block::Item { .. }))
        .count();
    assert_eq!((codes, items), (1, 2));
}

/// An input that makes markdown 1.0.0 panic (found by fuzzing, markdown-rs#275's kind): agent text is untrusted, so
/// it shows as one plain paragraph keeping its line breaks instead of taking the app down.
#[test]
fn a_parser_panic_falls_back_to_plain_text() {
    let src = "*  \t <!--\n1. >*&-->-1.";
    let options = {
        let mut o = markdown::ParseOptions::gfm();
        o.constructs.math_text = true;
        o.constructs.math_flow = true;
        o
    };
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        markdown::to_mdast(src, &options)
    }))
    .is_err();
    assert!(
        panicked,
        "the input still panics the parser, or this test proves nothing"
    );
    let doc = parse(src);
    assert_eq!(doc.blocks().len(), 1);
    assert!(matches!(doc.blocks()[0], Block::Paragraph(_)));
    assert_eq!(doc.rendered().as_str(), "* <!--\n1. >*&-->-1.\n");
}

#[test]
fn a_streamed_definition_keeps_its_whole_url() {
    let mut doc = Document::parse("[a]: http://exa", None);
    doc.append("mple.com\n", None);
    assert_eq!(
        doc.definition("a").map(|d| d.url.as_str()),
        Some("http://example.com")
    );
}

#[test]
fn reference_titles_footnote_marks_tag_pairs_and_nesting() {
    let doc = parse(
        "[r][d] x[^n] **b** <i>hi</i> <s>hs</s>\n\n[d]: https://e.com \"Title\"\n\n[^n]: f\n\n- outer\n  - inner\n",
    );
    let r = runs(first_para(&doc));
    let find = |t: &str| {
        r.iter()
            .find(|(x, _)| x == t)
            .map(|(_, m)| m.clone())
            .unwrap_or_else(|| panic!("{t}: {r:?}"))
    };
    assert_eq!(
        find("r").link.and_then(|l| l.identifier).as_deref(),
        Some("d")
    );
    assert_eq!(
        doc.definition("d").and_then(|d| d.title.as_deref()),
        Some("Title")
    );
    assert!(find("[n]").italic, "a footnote reference is italic");
    assert!(find("hi").italic);
    assert!(find("hs").strikethrough);
    let Some(Block::List { items, .. }) = doc.blocks().last() else {
        panic!("a list last")
    };
    let Block::Item { children, .. } = &items[0] else {
        panic!("an item")
    };
    assert!(
        matches!(&children[1], Block::List { items, .. } if items.len() == 1),
        "the inner list sits in the outer item: {children:?}"
    );
}
