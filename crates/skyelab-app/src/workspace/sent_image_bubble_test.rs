//! #248.3: a sent image sits once, inside its message's bubble: no "Attached:" line repeats its name there, while a
//! file with no thumbnail keeps its line. A message sent before #326, as its row and images were stored then.

use super::thread_model::{Items, Record, apply};
use gpui::TestAppContext;

#[gpui::test]
fn the_thumbnail_is_inside_the_bubble_and_not_named_again(cx: &mut TestAppContext) {
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = super::claude_folded_turns_test::one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let png = crate::ui::image_bombs::real(image::ImageFormat::Png, 8);
    let files = [
        skyelab_agent::Attachment::new("pasted-1.png", png).expect("a PNG"),
        skyelab_agent::Attachment::new("notes.txt", b"hi".to_vec()).expect("text"),
    ];
    let shown = "look at this\n\nAttached: pasted-1.png, notes.txt".to_owned();
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt(shown.clone()));
    one.view.update(cx, |v, cx| {
        let rows = super::sent_message::SentMessages::old_rows(&shown, &files);
        v.sent.load(rows, Vec::new());
        v.items = items;
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    let tree = crate::ui::test_support::tree(cx);
    let names: Vec<&str> = tree.iter().filter_map(|s| s.label()).collect();
    let node = |what: &str, want: &dyn Fn(&str) -> bool| {
        tree.iter()
            .find(|s| s.label().is_some_and(want))
            .unwrap_or_else(|| panic!("NO_NODE: no {what} in {names:?}"))
            .bounds()
    };
    let thumb = node("thumbnail", &|l| l == "Open image pasted-1.png");
    let bubble = node("bubble", &|l| l.starts_with("Prompt: "));
    assert!(
        thumb.top() >= bubble.top()
            && thumb.bottom() <= bubble.bottom()
            && thumb.left() >= bubble.left()
            && thumb.right() <= bubble.right(),
        "OUTSIDE: the thumbnail {thumb:?} isn't inside the bubble {bubble:?}"
    );
    let text: Vec<String> = super::shown_text::shown("prompt-text").into_iter().map(|(t, _)| t).collect();
    assert!(
        !text.iter().any(|t| t.contains("pasted-1.png")),
        "TWICE: the bubble names the image it already shows: {text:?}"
    );
    assert!(
        text.iter().any(|t| t.contains("look at this") && t.contains("Attached: notes.txt")),
        "the text and the other file's line stay: {text:?}"
    );
}
