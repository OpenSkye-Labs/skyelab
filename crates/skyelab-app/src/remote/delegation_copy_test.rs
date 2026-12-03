//! #262 item 7: the empty Allowed delegation hint points at this section, not "above" (the unrelated devices list).

#[test]
fn the_empty_hint_does_not_point_above() {
    assert!(
        !super::NO_LINKS_HINT.contains("above"),
        "{}",
        super::NO_LINKS_HINT
    );
}
