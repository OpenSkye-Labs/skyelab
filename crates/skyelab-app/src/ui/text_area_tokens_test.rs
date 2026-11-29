//! Own UI kit, stage 6c-1 (.agent/plans/2026-11-29-own-ui-kit-composer-6c1.md), criterion 2: a chip is one unit
//! for the keys. The caret steps over it, a delete takes it whole, undo brings it back with its text, typing before
//! it moves it, and copy, cut and paste work on its text (a cut or paste that cuts into it takes it whole).

use super::text_area_harness::redo;
use super::TextInputEvent::Change;
use super::text_area_harness::cmd;
use super::text_area_tokens_harness::{Engine, Spec, chips, events, open, ours, select, selection, value};
use gpui::{ClipboardItem, TestAppContext};

const TEXT: &str = "see @src/main.rs now";

#[gpui::test]
fn the_caret_steps_over_a_chip(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, TEXT, &[(4, 16)]));
    select(&view, vcx, 4..4);
    vcx.simulate_keystrokes("right");
    assert_eq!(selection(&view, vcx), (16, 16));
    vcx.simulate_keystrokes("left");
    assert_eq!(selection(&view, vcx), (4, 4));
    vcx.simulate_keystrokes("shift-right");
    assert_eq!(selection(&view, vcx), (4, 16));
}

#[gpui::test]
fn backspace_takes_the_chip_and_undo_brings_it_back(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, TEXT, &[(4, 16)]));
    let input = ours(&view, vcx);
    let before = input.read_with(vcx, |i, _| i.tokens().to_vec());
    select(&view, vcx, 16..16);
    vcx.simulate_keystrokes("backspace");
    assert_eq!(value(&view, vcx), "see  now");
    assert_eq!(selection(&view, vcx), (4, 4));
    assert!(chips(&view, vcx).is_empty());
    assert_eq!(events(&view, vcx), [Change]);

    vcx.simulate_keystrokes(&cmd("z"));
    assert_eq!(value(&view, vcx), TEXT);
    assert_eq!(input.read_with(vcx, |i, _| i.tokens().to_vec()), before);
    assert_eq!(selection(&view, vcx), (16, 16));
    vcx.simulate_keystrokes(redo());
    assert_eq!(value(&view, vcx), "see  now");
    assert!(chips(&view, vcx).is_empty());
}

#[gpui::test]
fn delete_forward_takes_the_chip(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, TEXT, &[(4, 16)]));
    select(&view, vcx, 4..4);
    vcx.simulate_keystrokes("delete");
    assert_eq!(value(&view, vcx), "see  now");
    assert!(chips(&view, vcx).is_empty());
}

#[gpui::test]
fn typing_before_a_chip_moves_it(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, TEXT, &[(4, 16)]));
    select(&view, vcx, 3..3);
    vcx.simulate_keystrokes("x");
    assert_eq!(value(&view, vcx), "seex @src/main.rs now");
    assert_eq!(chips(&view, vcx), [(5, 17)]);
}

#[gpui::test]
fn copy_cut_and_paste_work_on_the_chip_text(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, TEXT, &[(4, 16)]));
    vcx.simulate_keystrokes(&format!("{} {}", cmd("a"), cmd("c")));
    let copied = vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied.as_deref(), Some(TEXT));

    select(&view, vcx, 2..6);
    assert_eq!(selection(&view, vcx), (2, 16), "a selection into a chip takes all of it");
    vcx.simulate_keystrokes(&cmd("x"));
    let cut = vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(cut.as_deref(), Some("e @src/main.rs"));
    assert_eq!(value(&view, vcx), "se now");

    vcx.simulate_keystrokes(&cmd("z"));
    assert_eq!(chips(&view, vcx), [(4, 16)]);
    vcx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("y".into())));
    select(&view, vcx, 2..6);
    vcx.simulate_keystrokes(&cmd("v"));
    assert_eq!(value(&view, vcx), "sey now");
    assert!(chips(&view, vcx).is_empty());
}
