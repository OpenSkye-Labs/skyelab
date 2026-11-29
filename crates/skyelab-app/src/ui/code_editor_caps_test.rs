//! Own UI kit, stage 6d-1, criterion 13: the limits code mode changes. A paste into the code editor keeps up to
//! 2 MiB (the file preview's own cap), where other fields keep 64 KiB; and the undo history holds at most 64 MiB of
//! text, dropping its oldest steps, so a run of big pastes can't grow it without bound.

use super::code_editor_harness::{Engine, Spec, cmd, open, value};
use super::text_edit::{Buffer, Intent};
use gpui::{ClipboardItem, TestAppContext};

#[gpui::test]
fn a_paste_into_code_keeps_a_100_kb_text(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, ""));
    let big = "let a = 1;\n".repeat(10_000);
    vcx.write_to_clipboard(ClipboardItem::new_string(big.clone()));
    vcx.simulate_keystrokes(&cmd("v"));
    vcx.run_until_parked();
    assert_eq!(value(&view, vcx).len(), big.len());
}

#[gpui::test]
fn a_text_area_still_keeps_64_kib(cx: &mut TestAppContext) {
    use super::text_area_harness as area;
    let (view, vcx) = area::open(cx, area::Spec::new(area::Engine::Ours, ""));
    vcx.write_to_clipboard(ClipboardItem::new_string("let a = 1;\n".repeat(10_000)));
    vcx.simulate_keystrokes(&cmd("v"));
    vcx.run_until_parked();
    assert_eq!(area::value(&view, vcx).len(), 64 * 1024);
}

#[test]
fn undo_keeps_at_most_64_mib_and_its_newest_steps() {
    let mut b = Buffer::default();
    let chunk = |c: char| c.to_string().repeat(2 << 20);
    for i in 0..40 {
        let len = b.text().len();
        let c = if i % 2 == 0 { 'a' } else { 'b' };
        assert!(b.replace(0..len, &chunk(c), Intent::Atomic));
    }
    assert!(b.undo_bytes() <= 64 << 20, "{} bytes kept", b.undo_bytes());
    assert!(b.undo(), "the newest step still undoes");
    assert_eq!(b.text(), chunk('a'));
}
