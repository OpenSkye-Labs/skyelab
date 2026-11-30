//! Own UI kit, stage 6d-2b-1, criterion 13: while Alt is held the pointer over a code editor is a crosshair (Alt-click
//! adds a cursor there), redrawn as the modifiers change, as the old kit's multi-line inputs do
//! (the old kit's `input/base/state.rs:5609-5618`); GPUI keeps the window's cursor style crate-private, so the test reads
//! the style our element last chose.

use super::code_editor_harness::{Engine, Spec, ours};
use gpui::{CursorStyle, Modifiers, ModifiersChangedEvent, TestAppContext};

#[gpui::test]
fn alt_shows_a_crosshair_over_the_code_editor(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let mut spec = Spec::new(Engine::Ours, "let a = 1;\n");
        spec.read_only = read_only;
        let (view, vcx) = super::code_editor_harness::open(cx, spec);
        let input = ours(&view, vcx);
        let style =
            |vcx: &mut gpui::VisualTestContext| input.read_with(vcx, |i, _| i.pointer_style());
        assert_eq!(style(vcx), CursorStyle::IBeam, "read-only {read_only}");
        let alt = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        vcx.simulate_event(ModifiersChangedEvent {
            modifiers: alt,
            capslock: Default::default(),
        });
        vcx.run_until_parked();
        assert_eq!(style(vcx), CursorStyle::Crosshair, "read-only {read_only}");
        vcx.simulate_event(ModifiersChangedEvent {
            modifiers: Modifiers::default(),
            capslock: Default::default(),
        });
        vcx.run_until_parked();
        assert_eq!(style(vcx), CursorStyle::IBeam, "read-only {read_only}");
    }
}
