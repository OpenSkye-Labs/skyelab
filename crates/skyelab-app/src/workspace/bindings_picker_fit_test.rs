//! #211.1: at an 800×700 window, Settings → Folder bindings drew its "Bind a folder to" account picker as "…" with its
//! chevron. The stub rule (docs/gpui/fitting.md) wants six letters or a short form.

use super::*;
use crate::settings::Section;
use gpui::{px, size};
use super::shown_text;

#[gpui::test]
fn the_bind_picker_keeps_a_readable_label_at_800_pt(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (_ws, cx) = open_workspace(&f, cx);
    cx.simulate_resize(size(px(800.), px(700.)));
    cx.dispatch_action(OpenSettingsSection {
        section: Section::Projects,
    });
    cx.run_until_parked();
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let drawn = shown_text::shown("button:binding-account");
    let (text, _) = drawn.first().expect("precondition: the picker's label is drawn");
    assert!(
        !crate::ui::shown_text::is_stub(text),
        "the picker reads {text:?}, a stub"
    );
}
