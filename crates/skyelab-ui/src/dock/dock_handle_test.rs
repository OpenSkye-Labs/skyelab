//! Stage 5c acceptance: a dock's resize handle, as the pointer meets it. The pill (`handle.rs`) shows how far the pointer
//! has gone: none at rest, 20 px hovered, 28 pressed, 44 dragging. Every value was measured on the old kit's handle at
//! planning (main `f833832d0`), so swapping in our own handle changes none of them.

use super::dock_engine_test::{RIGHT, Rig, rig};
use gpui::{
    AppContext as _, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    Modifiers, MouseButton, MouseExitEvent, ParentElement as _, Pixels, Point, Render, Styled as _,
    TestAppContext, Window, anchored, deferred, div, point, px,
};
use std::{cell::Cell, rc::Rc};

const LEFT: super::DockPlacement = super::DockPlacement::Left;
const BOTTOM: super::DockPlacement = super::DockPlacement::Bottom;

fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

/// The area is 1000x700 at (48, 0): left dock 200 (48..248), right 400 (648..1048), bottom 200 (500..700).
fn three_docks(cx: &mut TestAppContext) -> Rig<'_> {
    let mut rig = rig(cx);
    rig.vcx.update(|_, cx| cx.set_reduce_motion(true));
    let [l, r, b] = ["L", "R", "B"].map(|n| rig.fix(n, false, false));
    rig.dock(LEFT, &[&l], 200.);
    rig.dock(RIGHT, &[&r], 400.);
    rig.dock(BOTTOM, &[&b], 200.);
    rig
}

/// The pill's length along the divider, or `None` when only the hairline shows.
fn pill(rig: &mut Rig<'_>, vertical: bool) -> Option<f32> {
    rig.vcx.run_until_parked();
    let b = rig.vcx.debug_bounds("dock-handle-pill")?;
    Some(f32::from(if vertical {
        b.size.height
    } else {
        b.size.width
    }))
}

fn hover(rig: &mut Rig<'_>, p: Point<Pixels>) {
    rig.vcx.simulate_mouse_move(p, None, Modifiers::none());
}
fn press(rig: &mut Rig<'_>, p: Point<Pixels>) {
    rig.vcx
        .simulate_mouse_down(p, MouseButton::Left, Modifiers::none());
}
fn drag_to(rig: &mut Rig<'_>, p: Point<Pixels>) {
    rig.vcx
        .simulate_mouse_move(p, MouseButton::Left, Modifiers::none());
}
fn release(rig: &mut Rig<'_>, p: Point<Pixels>) {
    rig.vcx
        .simulate_mouse_up(p, MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn the_pill_grows_with_hover_press_and_drag(cx: &mut TestAppContext) {
    let mut rig = three_docks(cx);
    assert_eq!(pill(&mut rig, true), None, "at rest only the hairline");
    hover(&mut rig, at(650., 100.));
    assert_eq!(pill(&mut rig, true), Some(20.), "hovered");
    press(&mut rig, at(650., 100.));
    assert_eq!(pill(&mut rig, true), Some(28.), "pressed");
    drag_to(&mut rig, at(653., 103.));
    drag_to(&mut rig, at(600., 103.));
    assert_eq!(
        pill(&mut rig, true),
        Some(44.),
        "dragging, the pointer off the band"
    );
    // The dock followed, so the band is under the pointer again on release.
    release(&mut rig, at(600., 103.));
    assert_eq!(
        pill(&mut rig, true),
        Some(20.),
        "released on the band: hovered"
    );
    hover(&mut rig, at(400., 103.));
    assert_eq!(pill(&mut rig, true), None, "the pointer left");
}

#[gpui::test]
fn a_release_off_the_band_rests_it(cx: &mut TestAppContext) {
    let mut rig = three_docks(cx);
    press(&mut rig, at(650., 100.));
    drag_to(&mut rig, at(653., 103.));
    // The right dock stops at 100 px (948), so the pointer at 1040 is off its band.
    drag_to(&mut rig, at(1040., 103.));
    assert_eq!(pill(&mut rig, true), Some(44.));
    release(&mut rig, at(1040., 103.));
    assert_eq!(pill(&mut rig, true), None, "released off the band: at rest");
}

#[gpui::test]
fn a_press_released_in_place_stays_hovered(cx: &mut TestAppContext) {
    let mut rig = three_docks(cx);
    hover(&mut rig, at(650., 100.));
    press(&mut rig, at(650., 100.));
    release(&mut rig, at(650., 100.));
    assert_eq!(pill(&mut rig, true), Some(20.));
    let size = rig.area.read_with(rig.vcx, |a, _| a.dock_size(RIGHT));
    assert_eq!(size, Some(px(400.)), "a click resizes nothing");
}

#[gpui::test]
fn a_lost_release_ends_the_drag(cx: &mut TestAppContext) {
    let mut rig = three_docks(cx);
    press(&mut rig, at(650., 100.));
    drag_to(&mut rig, at(653., 103.));
    drag_to(&mut rig, at(600., 103.));
    // The button came up outside the window: the next move arrives with no button held.
    hover(&mut rig, at(400., 103.));
    assert_eq!(pill(&mut rig, true), None, "the handle rests");
    let dragging = rig.vcx.update(|_, cx| cx.has_active_drag());
    assert!(!dragging, "GPUI's drag was stopped");
}

#[gpui::test]
fn the_bottom_and_left_handles_take_the_pointer_too(cx: &mut TestAppContext) {
    let mut rig = three_docks(cx);
    // The bottom dock's handle hugs its top edge (500..505), the left dock's its right edge (243..248).
    hover(&mut rig, at(400., 502.));
    assert_eq!(pill(&mut rig, false), Some(20.), "bottom, hovered");
    hover(&mut rig, at(246., 100.));
    assert_eq!(pill(&mut rig, true), Some(20.), "left, hovered");
    hover(&mut rig, at(240., 100.));
    assert_eq!(
        pill(&mut rig, true),
        None,
        "4 px inside the left dock's edge is its content"
    );
}

#[gpui::test]
fn each_band_is_five_px_inside_its_dock(cx: &mut TestAppContext) {
    let mut rig = three_docks(cx);
    for (p, vertical, want, what) in [
        (at(243.5, 100.), true, Some(20.), "left, its inner edge"),
        (at(242.5, 100.), true, None, "left, past it"),
        (at(652.5, 100.), true, Some(20.), "right, its inner edge"),
        (at(653.5, 100.), true, None, "right, past it"),
        (at(400., 504.5), false, Some(20.), "bottom, its inner edge"),
        (at(400., 505.5), false, None, "bottom, past it"),
    ] {
        hover(&mut rig, at(400., 300.));
        hover(&mut rig, p);
        assert_eq!(pill(&mut rig, vertical), want, "{what}");
    }
}

/// A left-dock panel that floats an occluding sheet over x 640..660 of the window, as a dialog over the right dock's band.
struct Cover(FocusHandle);

impl Focusable for Cover {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.0.clone()
    }
}

impl Render for Cover {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let sheet = div().w(px(20.)).h(px(700.)).occlude();
        div()
            .size_full()
            .child(deferred(anchored().position(at(640., 0.)).child(sheet)))
    }
}

impl super::BasePanel for Cover {
    fn panel_name(&self) -> &'static str {
        "Cover"
    }
}

impl super::Panel for Cover {}

#[gpui::test]
fn a_band_under_an_overlay_takes_no_hover_or_press(cx: &mut TestAppContext) {
    let mut rig = three_docks(cx);
    let cover = rig
        .vcx
        .update(|_, cx| cx.new(|cx| Cover(cx.focus_handle())));
    rig.area.update_in(rig.vcx, |a, window, cx| {
        a.add_panel_view(super::panel_handle(cover), LEFT, None, window, cx)
    });
    hover(&mut rig, at(650., 100.));
    assert_eq!(pill(&mut rig, true), None, "covered: no hover");
    press(&mut rig, at(650., 100.));
    drag_to(&mut rig, at(653., 103.));
    drag_to(&mut rig, at(600., 103.));
    assert_eq!(pill(&mut rig, true), None, "covered: no press, no drag");
    release(&mut rig, at(600., 103.));
    let size = rig.area.read_with(rig.vcx, |a, _| a.dock_size(RIGHT));
    assert_eq!(size, Some(px(400.)), "nothing resized");
}

#[gpui::test]
fn leaving_the_window_mid_drag_rests_the_handle(cx: &mut TestAppContext) {
    let mut rig = three_docks(cx);
    press(&mut rig, at(650., 100.));
    drag_to(&mut rig, at(653., 103.));
    drag_to(&mut rig, at(600., 103.));
    rig.vcx.simulate_event(MouseExitEvent {
        position: at(600., 103.),
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::none(),
    });
    assert_eq!(pill(&mut rig, true), None, "the handle rests");
    let dragging = rig.vcx.update(|_, cx| cx.has_active_drag());
    assert!(!dragging, "GPUI's drag was stopped");
}

/// A right-dock panel that counts the presses its content gets.
struct Clicks(FocusHandle, Rc<Cell<usize>>);

impl Focusable for Clicks {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.0.clone()
    }
}

impl Render for Clicks {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let count = self.1.clone();
        div()
            .size_full()
            .on_mouse_down(MouseButton::Left, move |_, _, _| count.set(count.get() + 1))
    }
}

impl super::BasePanel for Clicks {
    fn panel_name(&self) -> &'static str {
        "Clicks"
    }
}

impl super::Panel for Clicks {}

#[gpui::test]
fn a_press_on_the_band_never_reaches_the_dock_content(cx: &mut TestAppContext) {
    let mut rig = three_docks(cx);
    let count = Rc::new(Cell::new(0));
    let clicks = rig
        .vcx
        .update(|_, cx| cx.new(|cx| Clicks(cx.focus_handle(), count.clone())));
    rig.area.update_in(rig.vcx, |a, window, cx| {
        a.add_panel_view(super::panel_handle(clicks), RIGHT, None, window, cx)
    });
    rig.vcx.run_until_parked();
    // The content starts under the band: its tab bar is above y 40, so y 300 is content at both x.
    press(&mut rig, at(650., 300.));
    release(&mut rig, at(650., 300.));
    assert_eq!(count.get(), 0, "the band took the press");
    press(&mut rig, at(700., 300.));
    release(&mut rig, at(700., 300.));
    assert_eq!(count.get(), 1, "beside the band the content gets it");
}

#[gpui::test]
fn each_handle_animates_its_own_pill(cx: &mut TestAppContext) {
    let mut rig = three_docks(cx);
    rig.vcx.update(|_, cx| cx.set_reduce_motion(false));
    for (p, vertical, which) in [
        (at(246., 100.), true, "left"),
        (at(650., 100.), true, "right"),
        (at(400., 502.), false, "bottom"),
    ] {
        hover(&mut rig, p);
        // Frames as the app draws them: the pill eases in over `FADE_FAST`. Shared with the idle handles, it would be
        // pulled back to 0 every frame.
        for _ in 0..30 {
            rig.vcx
                .executor()
                .advance_clock(std::time::Duration::from_millis(16));
            rig.vcx.update(|window, _| window.refresh());
            rig.vcx.run_until_parked();
        }
        assert_eq!(
            pill(&mut rig, vertical),
            Some(20.),
            "{which} pill, eased in"
        );
    }
}

#[gpui::test]
fn a_reopened_dock_starts_its_handle_at_rest(cx: &mut TestAppContext) {
    let mut rig = three_docks(cx);
    hover(&mut rig, at(650., 100.));
    assert_eq!(pill(&mut rig, true), Some(20.));
    // Closed by the keyboard with the pointer still on the band, the dock's handle isn't drawn while the pointer moves.
    rig.toggle(RIGHT);
    hover(&mut rig, at(400., 300.));
    rig.toggle(RIGHT);
    assert_eq!(pill(&mut rig, true), None, "reopened at rest");
    press(&mut rig, at(650., 100.));
    rig.toggle(RIGHT);
    rig.toggle(RIGHT);
    assert_eq!(
        pill(&mut rig, true),
        None,
        "closed mid-press, reopened at rest"
    );
}
