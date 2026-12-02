//! #201.3: a text holding links is a `Paragraph` node (its links hang under it); macOS reads a paragraph as a group,
//! so an unnamed one wrapped every table link in a nameless group. It is named by its text, capped like a link name.

use super::text::Text;
use gpui::{Element as _, accesskit};

#[test]
fn a_text_with_links_is_a_paragraph_named_by_its_text() {
    let text = Text::new("see the parser docs".into(), vec![])
        .links(vec![(8..14, "https://example.com/parser".into())], None)
        .link_id("cell-0");
    assert_eq!(text.a11y_role(), Some(accesskit::Role::Paragraph));
    let mut node = accesskit::Node::new(accesskit::Role::Paragraph);
    text.write_a11y_info(&mut node);
    assert_eq!(node.label(), Some("see the parser docs"));

    let long = "x".repeat(500);
    let text = Text::new(long.into(), vec![])
        .links(vec![(0..1, "u".into())], None)
        .link_id("c");
    let mut node = accesskit::Node::new(accesskit::Role::Paragraph);
    text.write_a11y_info(&mut node);
    assert_eq!(node.label().map(|l| l.chars().count()), Some(200), "capped");
}
