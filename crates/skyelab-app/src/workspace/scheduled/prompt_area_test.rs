//! Own UI kit, stage 6b (.agent/plans/2026-11-29-own-ui-kit-text-areas-6b.md), criterion 13: the scheduled task's
//! prompt is our multi-line field at its old numbers (3 to 8 rows, default size): it shows the draft's prompt with
//! its line breaks, Enter adds a line, and a typed key clears the form's error.

use super::super::Workspace;
use super::page::ScheduledPage;
use super::test_util::{open, rig};
use crate::settings::Section;
use crate::ui::Size;
use gpui::{Entity, Focusable as _, TestAppContext, VisualTestContext};

fn page(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<ScheduledPage> {
    ws.update_in(cx, |ws, window, cx| {
        ws.open_settings_at(Section::Scheduled, window, cx)
    });
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        ws.settings
            .as_ref()
            .and_then(|s| s.read(cx).scheduled.clone())
    })
    .expect("the page")
}

#[gpui::test]
fn the_prompt_keeps_lines_and_typing_clears_the_error(cx: &mut TestAppContext) {
    let rig = rig(true);
    let (ws, cx) = open(&rig, cx);
    let page = page(&ws, cx);
    page.update_in(cx, |p, window, cx| {
        p.new_task(Some("first\nsecond".into()), Some(rig.project), window, cx)
    });
    cx.run_until_parked();
    let prompt = page.read_with(cx, |p, _| p.editor.as_ref().expect("editor").prompt.clone());
    let (rows, size, value) =
        prompt.read_with(cx, |i, _| (i.rows(), i.drawn_size(), i.value().to_string()));
    assert_eq!((rows, size), ((3, 8), Size::Md));
    assert_eq!(value, "first\nsecond");
    // Past eight lines it is 8/3 times as tall as empty (to a device pixel), the caret in view.
    let tall = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        prompt.read_with(cx, |i, _| i.text_bounds().expect("drawn").size.height)
    };
    prompt.update_in(cx, |i, window, cx| i.set_value("", window, cx));
    let row = tall(cx) / 3.;
    cx.update(|window, cx| {
        let f = prompt.focus_handle(cx);
        window.focus(&f, cx);
    });
    for _ in 0..10 {
        cx.simulate_keystrokes("enter z");
    }
    let full = tall(cx);
    assert!(
        (full - row * 8.).abs() <= gpui::px(1.),
        "{full:?} for 8 rows of {row:?}"
    );
    let (text, caret) = prompt.read_with(cx, |i, _| (i.text_bounds(), i.caret_bounds()));
    let (text, caret) = (text.expect("drawn"), caret.expect("a caret"));
    assert!(text.contains(&caret.origin) && text.contains(&caret.bottom_left()));

    prompt.update_in(cx, |i, window, cx| i.set_value("", window, cx));
    page.update(cx, |p, cx| p.save(cx));
    let why = |cx: &mut VisualTestContext| {
        page.read_with(cx, |p, _| p.editor.as_ref().and_then(|e| e.error.clone()))
    };
    assert!(why(cx).is_some(), "an empty prompt is refused");
    cx.update(|window, cx| {
        let f = prompt.focus_handle(cx);
        window.focus(&f, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("a enter b");
    assert_eq!(prompt.read_with(cx, |i, _| i.value().to_string()), "a\nb");
    assert!(why(cx).is_none(), "typing cleared it");
}
