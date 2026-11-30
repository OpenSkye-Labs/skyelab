//! Own UI kit, stage 7e (.agent/plans/2026-11-29-own-ui-kit-markdown-html.md), criteria 1, 4 and 6: HTML in a
//! reply converts into our model's blocks and inline runs (headings, paragraphs, lists, quotes, code, tables,
//! images, links, marks), nothing of a script, style, comment or event handler survives, and parsing stays
//! bounded on deeply nested and huge HTML.

use super::markdown::{Block, Document, Image, Inline, Paragraph};
use std::time::{Duration, Instant};

fn parse(src: &str) -> Document {
    Document::parse(src, None)
}

fn text(src: &str) -> String {
    parse(src).rendered().as_str().to_owned()
}

fn paragraphs(doc: &Document) -> Vec<&Paragraph> {
    doc.walk()
        .filter_map(|b| match b {
            Block::Paragraph(p) => Some(p),
            _ => None,
        })
        .collect()
}

fn images(doc: &Document) -> Vec<Image> {
    let mut out: Vec<Image> = Vec::new();
    for block in doc.walk() {
        let cells: Vec<&Paragraph> = match block {
            Block::Paragraph(p) | Block::Heading { text: p, .. } => vec![p],
            Block::Table(t) => t.rows.iter().flatten().collect(),
            _ => vec![],
        };
        for p in cells {
            out.extend(p.inlines.iter().filter_map(|i: &Inline| i.image.clone()));
        }
    }
    out
}

#[test]
fn an_html_block_keeps_its_source_and_converts_its_blocks() {
    let src = "<div>\n<h2>Title <em>here</em></h2>\n<p>One <b>two</b></p>\n<ul><li>a</li><li>b</li></ul>\n\
               <blockquote>q</blockquote>\n<pre><code class=\"language-rust\">fn x() {}\n</code></pre>\n</div>";
    let doc = parse(src);
    let [
        Block::Html {
            raw,
            children,
            span,
        },
    ] = doc.blocks()
    else {
        panic!("one HTML block: {:?}", doc.blocks());
    };
    assert_eq!(raw, src);
    assert_eq!(span.clone(), Some(0..src.len()));
    assert!(!children.is_empty(), "converted");
    let heading = doc.walk().find_map(|b| match b {
        Block::Heading { level, text, .. } => Some((*level, text.text())),
        _ => None,
    });
    assert_eq!(heading, Some((2, "Title here".to_owned())));
    let bold: Vec<String> = paragraphs(&doc)
        .iter()
        .flat_map(|p| &p.inlines)
        .flat_map(|i| {
            i.marks
                .iter()
                .filter(|(_, m)| m.bold)
                .map(|(r, _)| i.text[r.clone()].to_owned())
        })
        .collect();
    assert_eq!(bold, ["two"]);
    let list = doc.walk().find_map(|b| match b {
        Block::List { ordered, items, .. } => Some((*ordered, items.len())),
        _ => None,
    });
    assert_eq!(list, Some((false, 2)));
    assert!(
        doc.walk().any(|b| matches!(b, Block::Quote { .. })),
        "the quote"
    );
    let code = doc.walk().find_map(|b| match b {
        Block::Code(c) => Some((c.lang.clone(), c.code.clone())),
        _ => None,
    });
    assert_eq!(
        code,
        Some((Some("rust".to_owned()), "fn x() {}".to_owned()))
    );
    let rendered = doc.rendered();
    assert!(
        rendered.as_str().contains("Title here"),
        "{:?}",
        rendered.as_str()
    );
    assert!(
        rendered.as_str().contains("One two"),
        "{:?}",
        rendered.as_str()
    );
}

#[test]
fn an_html_table_is_a_table_with_marked_cells() {
    let src = "<table><thead><tr><th>A</th><th>B</th></tr></thead><tbody><tr><td><a href=\"https://e.com\" \
               title=\"t\">l</a></td><td><code>c</code><br>d</td></tr></tbody></table>";
    let doc = parse(src);
    let table = doc
        .walk()
        .find_map(|b| match b {
            Block::Table(t) => Some(t),
            _ => None,
        })
        .expect("a table");
    let cells: Vec<Vec<String>> = table
        .rows
        .iter()
        .map(|r| r.iter().map(Paragraph::text).collect())
        .collect();
    assert_eq!(cells, [vec!["A", "B"], vec!["l", "c\nd"]]);
    let link = table.rows[1][0]
        .inlines
        .iter()
        .find_map(|i| i.marks.iter().find_map(|(_, m)| m.link.clone()));
    let link = link.expect("the link mark");
    assert_eq!(
        (link.url.as_str(), link.title.as_deref()),
        ("https://e.com", Some("t"))
    );
    assert!(
        table.rows[1][1]
            .inlines
            .iter()
            .any(|i| i.marks.iter().any(|(_, m)| m.code)),
        "code mark"
    );
}

#[test]
fn html_images_keep_source_alt_title_size_and_link() {
    let doc = parse(
        "<p><a href=\"https://x.dev\"><img src=\"a.png\" alt=\"A\" title=\"T\" width=\"40\" \
         style=\"height: 20px\"></a></p>\n\nText <img src=\"i.png\" alt=\"I\"> more\n",
    );
    let found = images(&doc);
    assert_eq!(found.len(), 2, "{found:?}");
    let a = &found[0];
    assert_eq!(
        (a.url.as_str(), a.alt.as_deref(), a.title.as_deref()),
        ("a.png", Some("A"), Some("T"))
    );
    assert_eq!(
        (a.width.as_deref(), a.height.as_deref()),
        (Some("40"), Some("20px"))
    );
    let sized = images(&parse(
        "<img src=\"s.png\" width=\"auto\" style=\"width: 50%; height: 3em\" height=\"12px\">",
    ));
    let sized = sized.first().expect("the image");
    assert_eq!(
        (sized.width.as_deref(), sized.height.as_deref()),
        (Some("50%"), Some("12px")),
        "a size that isn't a length falls back to the style's, as the old kit reads it"
    );
    assert_eq!(
        a.link.as_ref().map(|l| l.url.as_str()),
        Some("https://x.dev")
    );
    assert_eq!(
        (found[1].url.as_str(), found[1].alt.as_deref()),
        ("i.png", Some("I")),
        "inline HTML image"
    );
    assert!(
        parse("<img alt=\"no source\">")
            .rendered()
            .as_str()
            .is_empty(),
        "an image without src is dropped"
    );
}

#[test]
fn entities_decode_in_html() {
    let rendered = text("<p>&amp; &lt;b&gt; &copy; &#169; &#x1F600;</p>");
    assert_eq!(rendered.trim_end(), "& <b> © © 😀");
    assert!(
        images(&parse("<b>&lt;img src=x&gt;</b>")).is_empty(),
        "an escaped tag stays text"
    );
}

#[test]
fn scripts_styles_comments_and_handlers_leave_nothing() {
    let src = "<script>alert('a')</script>\n\n<style>p { color: red }</style>\n\n\
               <div onclick=\"alert('b')\">Safe <b onmouseover=\"alert('c')\">text</b><!-- secret --></div>\n\n\
               <img src=\"x.png\" onerror=\"alert('d')\">\n\n<p>in <b>b<script>alert('f')</script></b> \
               <code><style>q {}</style></code></p>\n";
    let doc = parse(src);
    let rendered = doc.rendered().as_str().to_owned();
    for gone in [
        "alert",
        "color",
        "secret",
        "onclick",
        "onerror",
        "onmouseover",
    ] {
        assert!(!rendered.contains(gone), "{gone} in {rendered:?}");
    }
    assert!(rendered.contains("Safe text"), "{rendered:?}");
    let debug = format!(
        "{:?}",
        doc.walk()
            .filter(|b| !matches!(b, Block::Html { .. }))
            .collect::<Vec<_>>()
    );
    for gone in [
        "alert(",
        "color: red",
        "secret",
        "onclick",
        "onerror",
        "onmouseover",
    ] {
        assert!(
            !debug.contains(gone),
            "{gone} survives in a converted block: {debug}"
        );
    }
}

/// the old kit's behavior, pinned: markdown hands an inline `<script>` and `</script>` over as two separate tags, so
/// the text between them is ordinary markdown text. It shows as text and nothing runs; the tags and their
/// attributes are gone.
#[test]
fn inline_script_tags_drop_and_their_text_stays_text() {
    let doc = parse("Inline <script src=\"x.js\" onload=\"go()\">alert('e')</script> end.\n");
    let p = paragraphs(&doc);
    assert_eq!(
        p.iter().map(|p| p.text()).collect::<Vec<_>>(),
        ["Inline alert('e') end."]
    );
    assert!(images(&doc).is_empty());
}

#[test]
fn html_link_urls_are_kept_decoded_for_the_click_check() {
    let doc = parse(
        "<p><a href=\"java&#115;cript:alert(1)\">x</a> <a href=\" https://ok.dev\">y</a></p>",
    );
    let urls: Vec<String> = paragraphs(&doc)
        .iter()
        .flat_map(|p| &p.inlines)
        .flat_map(|i| {
            i.marks
                .iter()
                .filter_map(|(_, m)| m.link.as_ref().map(|l| l.url.clone()))
        })
        .collect();
    assert_eq!(
        urls,
        ["javascript:alert(1)", "https://ok.dev"],
        "the clean-up trims attribute values, as the old kit does"
    );
}

/// Runs `f` on a thread with a small stack, so a conversion that recurses once per nesting level overflows here.
/// A quarter of the smallest stack the app parses on (Windows' 1 MiB main thread) on macOS and Linux; MSVC's debug
/// frames are bigger (the deepest capped walk needs ~220 KiB on macOS and overflowed 256 KiB on Windows), so half.
fn on_small_stack(f: impl FnOnce() -> String + Send + 'static) -> String {
    let kib = if cfg!(windows) { 512 } else { 256 };
    std::thread::Builder::new()
        .stack_size(kib * 1024)
        .spawn(f)
        .expect("a thread")
        .join()
        .expect("no stack overflow")
}

#[test]
fn deeply_nested_html_parses_in_bounded_time_and_stack() {
    for (open, n) in [
        ("<div>", 40_000),
        ("<b>", 60_000),
        ("<blockquote>", 30_000),
        ("<ul><li>", 20_000),
    ] {
        let src = format!("{}deep text", open.repeat(n));
        let started = Instant::now();
        let rendered =
            on_small_stack(move || Document::parse(&src, None).rendered().as_str().to_owned());
        let took = started.elapsed();
        assert!(
            rendered.contains("deep text"),
            "{open} x {n}: the text survives"
        );
        assert!(took < Duration::from_secs(3), "{open} x {n} took {took:?}");
    }
}

/// Under the start-tag cap the tree is built, then the depth check falls back to text: a walk or a depth check that
/// recursed per level would overflow here.
#[test]
fn nesting_under_the_tag_cap_walks_in_bounded_stack() {
    for open in ["<div>", "<b>", "<blockquote>", "<span>"] {
        let src = format!("{}deep text", open.repeat(2_000));
        let rendered =
            on_small_stack(move || Document::parse(&src, None).rendered().as_str().to_owned());
        assert!(
            rendered.contains("deep text"),
            "{open} x 2,000: the text survives"
        );
    }
}

/// html5ever rebuilds every open formatting element (Noah's Ark keeps only three alike, so distinct `id`s pass) at
/// each new paragraph: 1,000 of them and 1,000 paragraphs would build a million elements from 20 KB.
#[test]
fn reopened_formatting_elements_are_bounded() {
    let opens: String = (0..1_000).map(|i| format!("<b id=\"{i}\">")).collect();
    let src = format!("<p>{opens}{}", "</p><p>x".repeat(1_000));
    assert!(src.len() < 40_000);
    let started = Instant::now();
    let rendered =
        on_small_stack(move || Document::parse(&src, None).rendered().as_str().to_owned());
    let took = started.elapsed();
    // Past the open-formatting cap the block is its text on one line, not 1,000 paragraphs of rebuilt elements.
    assert_eq!(
        rendered.trim_end(),
        "x".repeat(1_000),
        "the text survives, as plain text"
    );
    assert!(took < Duration::from_secs(3), "took {took:?}");
}

#[test]
fn a_huge_html_block_parses_in_bounded_time() {
    let src = format!(
        "<div>\n<script>alert('huge')</script><style>p {{ color: red }}</style><!-- hidden -->\n{}</div>\n",
        "<p>word <b>bold</b> <i>it</i></p>\n".repeat(60_000)
    );
    assert!(src.len() > 2_000_000);
    let started = Instant::now();
    let doc = parse(&src);
    let took = started.elapsed();
    let rendered = doc.rendered();
    assert!(
        rendered.as_str().contains("word bold it"),
        "the text survives"
    );
    assert!(!rendered.as_str().contains("<p>"), "no tags as text");
    for gone in ["alert", "color", "hidden"] {
        assert!(
            !rendered.as_str().contains(gone),
            "{gone}: no script, style or comment in the plain text"
        );
    }
    assert!(took < Duration::from_secs(5), "took {took:?}");
}

/// Inline tag pairs in a markdown paragraph (`<b>x</b>`) nest a conversion each: deep pairs stay bounded, and the
/// pairing itself is one pass (it was a search per opening tag).
#[test]
fn deep_inline_tag_pairs_are_bounded() {
    let paired = |n: usize| {
        let src = format!("a {}x{} b\n", "<b>".repeat(n), "</b>".repeat(n));
        let rendered = timed(move || {
            on_small_stack(move || Document::parse(&src, None).rendered().as_str().to_owned())
        });
        assert_eq!(rendered.0.trim_end(), "a x b", "{n} pairs");
        rendered.1
    };
    grows_linearly("tag pairs", paired(2_000), paired(50_000));
    let unclosed = |n: usize| {
        let src = format!("a {}x\n", "<b>".repeat(n));
        let rendered = timed(move || Document::parse(&src, None).rendered().as_str().to_owned());
        assert_eq!(rendered.0.trim_end(), "a x", "{n} unclosed");
        rendered.1
    };
    grows_linearly("unclosed tags", unclosed(2_400), unclosed(60_000));
}

fn timed(f: impl FnOnce() -> String) -> (String, Duration) {
    let started = Instant::now();
    let out = f();
    (out, started.elapsed())
}

/// A 25x larger input takes about 25x the time if the parse is linear and about 625x if it is quadratic; the bound
/// sits between them on a log scale, so a slow or loaded machine (which slows both runs) can't fail it.
fn grows_linearly(what: &str, small: Duration, big: Duration) {
    let ratio = big.as_secs_f64() / small.as_secs_f64().max(1e-4);
    assert!(
        ratio < 125.0,
        "{what}: 25x the input took {ratio:.0}x the time ({small:?} -> {big:?})"
    );
    assert!(big < Duration::from_secs(60), "{what}: {big:?}");
}

/// Each nesting count up to past the depth caps (32 element levels, 32 inline tag pairs), so the deepest walk that
/// still runs fits a small stack, for every element kind the walk recurses through differently.
#[test]
fn every_nesting_up_to_past_the_caps_fits_a_small_stack() {
    for open in [
        "<div>",
        "<b>",
        "<blockquote>",
        "<span>",
        "<ul><li>",
        "<table><tr><td>",
        "<a href=x>",
        "<p><b>",
    ] {
        for n in 1..=40 {
            let src = format!(
                "<div>{}deep text\n\na {}x{} b\n",
                open.repeat(n),
                "<b>".repeat(n),
                "</b>".repeat(n)
            );
            let rendered =
                on_small_stack(move || Document::parse(&src, None).rendered().as_str().to_owned());
            assert!(
                rendered.contains("deep text") && rendered.contains("a x b"),
                "{open} x {n}: {rendered:?}"
            );
        }
    }
}
