//! #187: a link the inline flow splits across pieces (a wrapped code link) is one accessibility link, named by its
//! whole text and placed on the piece where it starts; the other pieces name none.

use super::flow::piece_links;
use gpui::SharedString;

fn names(
    links: &[(std::ops::Range<usize>, SharedString)],
    text: &str,
    piece: std::ops::Range<usize>,
) -> Vec<(std::ops::Range<usize>, String, String)> {
    piece_links(links, text, piece)
        .into_iter()
        .map(|(r, name, url)| (r, name.to_string(), url.to_string()))
        .collect()
}

#[test]
fn a_link_over_three_pieces_is_named_once_by_its_whole_text() {
    let text = "see scripts/check-intents.ts:13 now";
    let links = vec![(4..31, SharedString::from("file:///a.ts"))];
    // The flow broke it in three: "see scripts", "/check-intents", ".ts:13 now".
    assert_eq!(
        names(&links, text, 0..11),
        [(
            4..11,
            "scripts/check-intents.ts:13".to_owned(),
            "file:///a.ts".to_owned()
        )]
    );
    assert!(
        names(&links, text, 11..25).is_empty(),
        "a middle piece names no link"
    );
    assert!(
        names(&links, text, 25..35).is_empty(),
        "the last piece names no link"
    );
}

#[test]
fn a_piece_names_each_link_that_starts_in_it() {
    let text = "a b";
    let links = vec![
        (0..1, SharedString::from("u1")),
        (2..3, SharedString::from("u2")),
    ];
    assert_eq!(
        names(&links, text, 0..3),
        [
            (0..1, "a".to_owned(), "u1".to_owned()),
            (2..3, "b".to_owned(), "u2".to_owned())
        ]
    );
    // A piece starting past offset 0 reports its links in its own offsets.
    assert_eq!(
        names(&links, text, 2..3),
        [(0..1, "b".to_owned(), "u2".to_owned())]
    );
}

#[test]
fn a_blank_link_is_not_named() {
    let links = vec![(0..2, SharedString::from("u"))];
    assert!(names(&links, "  x", 0..3).is_empty());
}
