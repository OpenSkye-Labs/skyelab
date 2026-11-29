//! Own UI kit, stage 6d-1, impact: every frame of a text field trusts `Buffer::version` to know it drew the text as
//! it is (it no longer keeps a copy to compare). So every way the text changes moves the version, and a replace that
//! changes nothing doesn't.

use super::text_edit::{Buffer, Intent};

#[test]
fn every_change_to_the_text_moves_the_version() {
    let mut b = Buffer::default();
    let mut last = b.version();
    let mut moved = |b: &Buffer, what: &str| {
        assert_ne!(b.version(), last, "{what} changed the text but not the version");
        last = b.version();
    };
    b.set_text("abc");
    moved(&b, "set_text");
    assert!(b.replace(1..2, "x", Intent::Typing));
    moved(&b, "replace");
    assert!(b.compose(3..3, "n", None));
    moved(&b, "compose");
    assert!(b.commit(3..4, "ñ"));
    moved(&b, "commit");
    assert!(b.undo());
    moved(&b, "undo");
    assert!(b.redo());
    moved(&b, "redo");
    let v = b.version();
    assert!(!b.replace(0..1, "a", Intent::Typing), "the same text is no change");
    assert_eq!(b.version(), v);
    assert_eq!(b.changes_since(v - 2).map(|c| c.len()), Some(2));
}
