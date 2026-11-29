//! Own UI kit, stage 6c-1 (.agent/plans/2026-11-29-own-ui-kit-composer-6c1.md), criterion 8: the paste hook (the
//! composer's long pastes, images and files) sees each paste first, from the keys and from the right-click menu, and
//! a hook that takes it leaves the text alone. It is not asked while the field can't be edited.

use super::TextInputEvent::Change;
use super::text_area_harness::cmd;
use super::text_area_tokens_harness::{Engine, Hook, Spec, events, open, pasted, value};
use gpui::{
    ClipboardEntry, ClipboardItem, Image, ImageFormat, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, TestAppContext, VisualTestContext, point, px,
};
use std::rc::Rc;

fn hook(takes: bool) -> Hook {
    Rc::new(move |_: &ClipboardItem| takes)
}

fn image() -> ClipboardItem {
    ClipboardItem {
        entries: vec![ClipboardEntry::Image(Image::from_bytes(
            ImageFormat::Png,
            vec![0x89, b'P', b'N', b'G'],
        ))],
    }
}

fn menu_paste(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    let b = vcx.debug_bounds("area-field").expect("drawn");
    let at = point(b.left() + px(12.), b.top() + px(10.));
    vcx.simulate_event(MouseDownEvent {
        button: MouseButton::Right,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    });
    vcx.simulate_event(MouseUpEvent {
        button: MouseButton::Right,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 1,
    });
    vcx.run_until_parked();
    // Nothing is selected: Cut and Copy are disabled, so the first row Down reaches is Paste.
    vcx.simulate_keystrokes("down enter");
    vcx.run_until_parked();
}

#[gpui::test]
fn a_hook_that_passes_lets_the_text_in(cx: &mut TestAppContext) {
    let mut spec = Spec::new(Engine::Ours, "", &[]);
    spec.hook = Some(hook(false));
    let (view, vcx) = open(cx, spec);
    let item = ClipboardItem::new_string("abc".into());
    vcx.write_to_clipboard(item.clone());
    vcx.simulate_keystrokes(&cmd("v"));
    assert_eq!(value(&view, vcx), "abc");
    assert_eq!(events(&view, vcx), [Change]);
    assert_eq!(pasted(&view, vcx), std::slice::from_ref(&item));
    menu_paste(vcx);
    assert_eq!(value(&view, vcx), "abcabc", "the menu's Paste asks the hook too");
    assert_eq!(pasted(&view, vcx), [item]);
}

#[gpui::test]
fn a_hook_that_takes_the_paste_leaves_the_text_alone(cx: &mut TestAppContext) {
    let mut spec = Spec::new(Engine::Ours, "x", &[]);
    spec.hook = Some(hook(true));
    let (view, vcx) = open(cx, spec);
    for item in [ClipboardItem::new_string("abc".into()), image()] {
        vcx.write_to_clipboard(item.clone());
        vcx.simulate_keystrokes(&cmd("v"));
        assert_eq!(value(&view, vcx), "x");
        assert!(events(&view, vcx).is_empty());
        assert_eq!(pasted(&view, vcx), std::slice::from_ref(&item));
        menu_paste(vcx);
        assert_eq!(value(&view, vcx), "x");
        assert_eq!(pasted(&view, vcx), [item], "an image reaches the hook from the menu");
    }
}

#[gpui::test]
fn without_a_hook_an_image_inserts_nothing(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "x", &[]));
    vcx.write_to_clipboard(image());
    vcx.simulate_keystrokes(&cmd("v"));
    assert_eq!(value(&view, vcx), "x");
    assert!(events(&view, vcx).is_empty());
}

#[gpui::test]
fn a_read_only_field_asks_no_hook(cx: &mut TestAppContext) {
    let mut spec = Spec::new(Engine::Ours, "x", &[]);
    spec.hook = Some(hook(true));
    spec.read_only = true;
    let (view, vcx) = open(cx, spec);
    vcx.write_to_clipboard(image());
    vcx.simulate_keystrokes(&cmd("v"));
    assert!(pasted(&view, vcx).is_empty());
}
