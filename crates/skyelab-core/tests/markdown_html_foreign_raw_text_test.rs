//! The bounds scan must count every tag html5ever's tree builder will see. Inside `<svg>` a `<style>` is not raw
//! text, so the markup after it is real nesting; the scan never reads raw text, so it can only count more.

use skyelab_core::markdown::Document;
use std::time::{Duration, Instant};

#[test]
fn tags_after_an_svg_style_still_count_toward_the_tag_cap() {
    for open in [
        "<div><svg><style>",
        "<div><svg><xmp></svg>",
        "<svg><foreignObject><b></b></foreignObject><style>",
        "<math><mi><textarea></mi>",
    ] {
        let src = format!("{open}{}deep text", "<div>".repeat(40_000));
        let started = Instant::now();
        let rendered = Document::parse(&src, None).rendered().as_str().len();
        let took = started.elapsed();
        assert!(
            took < Duration::from_secs(3),
            "{open} hid 40000 nested div from the scan: took {took:?} (rendered {rendered} bytes)"
        );
    }
}
