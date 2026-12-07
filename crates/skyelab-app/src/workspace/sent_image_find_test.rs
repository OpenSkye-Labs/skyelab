//! #248 review: find counts a prompt by the text its bubble draws, so an image's name it no longer draws (the image
//! shows instead) isn't a match with no mark. A message sent before #326, as its row and images were stored then.

use super::thread_model::{Items, Record, apply};
use gpui::TestAppContext;

#[gpui::test]
fn find_skips_the_image_names_the_bubble_dropped(cx: &mut TestAppContext) {
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = super::claude_folded_turns_test::one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let png = crate::ui::image_bombs::real(image::ImageFormat::Png, 8);
    let files = [
        skyelab_agent::Attachment::new("shot.png", png).expect("a PNG"),
        skyelab_agent::Attachment::new("notes.png.txt", b"hi".to_vec()).expect("text"),
    ];
    let shown = "look\n\nAttached: shot.png, notes.png.txt".to_owned();
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt(shown.clone()));
    one.view.update_in(cx, |v, window, cx| {
        let rows = super::sent_message::SentMessages::old_rows(&shown, &files);
        v.sent.load(rows, Vec::new());
        v.items = items;
        v.lists.reset(v.items.len(), cx);
        v.focus_prompt(window, cx);
        cx.notify();
    });
    cx.run_until_parked();
    let m = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    cx.simulate_keystrokes(&format!("{m}-f"));
    cx.run_until_parked();
    cx.simulate_keystrokes("p n g");
    cx.run_until_parked();
    let found = one.view.read_with(cx, |v, _| v.timeline.find.matches.clone());
    assert_eq!(found, vec![0], "COUNTED_UNDRAWN: only notes.png.txt is drawn as text");
}
