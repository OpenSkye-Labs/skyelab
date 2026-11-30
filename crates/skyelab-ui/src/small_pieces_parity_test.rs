//! Own UI kit, stage 4a (.agent/plans/2026-11-28-own-ui-kit-small-pieces.md), criteria 3 to 5: our spinner, copy
//! button and status bar take the room the old kit's took (frozen in stage 8j-1, `tests/frozen/`), and behave as
//! theirs did.

use super::themes::{self, FAMILIES};
use super::{AppAssets, CopyButton, SkyeIcon, Spinner, StatusBar};
use gpui::{
    AnyElement, AssetSource as _, ClipboardItem, Context, InteractiveElement as _, IntoElement,
    Modifiers, ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window,
    div, px,
};
use skyelab_core::{AppearanceSettings, ColorMode};
use std::time::Duration;

fn sel(name: String) -> &'static str {
    Box::leak(name.into_boxed_str())
}

/// Each case drawn in a box named `ours-<n>`.
struct Cases(fn() -> Vec<(&'static str, AnyElement)>);

impl Render for Cases {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The app's rem, as the window root sets it.
        window.set_rem_size(super::theme::Theme::global(cx).font_size);
        let mut col = div().flex().flex_col().items_start().w(px(600.));
        for (n, (_, ours)) in (self.0)().into_iter().enumerate() {
            col = col.child(
                div()
                    .debug_selector(move || sel(format!("ours-{n}")).into())
                    .child(ours),
            );
        }
        col
    }
}

/// Each case's size must be the one the old kit's twin took (frozen in stage 8j-1, `tests/frozen/`).
fn same_bounds(cx: &mut TestAppContext, cases: fn() -> Vec<(&'static str, AnyElement)>) {
    super::button_test::setup(cx);
    let (_, cx) = cx.add_window_view(|_, _| Cases(cases));
    cx.run_until_parked();
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (n, (name, ..)) in cases().into_iter().enumerate() {
        let b = cx
            .debug_bounds(sel(format!("ours-{n}")))
            .expect("ours drawn");
        record.check(format!("{n} {name}"), format!("{:?}", b.size));
    }
    record.finish();
}

/// As the old kit's spinner was sized: `with_size` 12, 14, 16 and `xsmall`.
fn spinners() -> Vec<(&'static str, AnyElement)> {
    let mut cases: Vec<_> = [12., 14., 16.]
        .into_iter()
        .map(|s| ("spinner", Spinner::new().size(px(s)).into_any_element()))
        .collect();
    cases.push((
        "xsmall, the devices panel's",
        Spinner::new().size(gpui::rems(0.75)).into_any_element(),
    ));
    cases
}

#[gpui::test]
fn our_spinner_takes_the_same_room(cx: &mut TestAppContext) {
    same_bounds(cx, spinners);
}

#[test]
fn our_spinner_glyph_is_the_one_it_drew_before() {
    // FNV-1a of the old kit's assets' glyphs, which ours equal byte for byte: stable across Rust versions.
    let fnv = |bytes: &[u8]| {
        let h = bytes.iter().fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        });
        format!("{} bytes, fnv1a {h:016x}", bytes.len())
    };
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (icon, theirs) in [
        (SkyeIcon::Loader, "icons/loader.svg"),
        (SkyeIcon::CopyButton, "icons/copy.svg"),
        (SkyeIcon::CopyButtonDone, "icons/check.svg"),
    ] {
        let ours = AppAssets
            .load(&icon.path())
            .expect("load")
            .expect("embedded");
        record.check(theirs, fnv(&ours));
    }
    record.finish();
    assert_eq!(
        super::spinner::GLYPH,
        SkyeIcon::Loader,
        "the glyph Spinner's render draws"
    );
}

struct OneSpinner;
impl Render for OneSpinner {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(Spinner::new().size(px(14.)))
    }
}

/// The view frames the spinner asks for once it has turned for 5 s. It turns in the scene (`spinner::tests`), so
/// none: a spinner never re-renders the view that drew it.
fn spinner_frames(cx: &mut TestAppContext, reduce: bool) -> usize {
    super::button_test::setup(cx);
    cx.update(|cx| cx.set_reduce_motion(reduce));
    let (_, cx) = cx.add_window_view(|_, _| OneSpinner);
    cx.run_until_parked();
    for _ in 0..50 {
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }
    cx.update(|window, cx| window.simulate_next_frame(cx))
}

#[gpui::test]
fn our_spinner_turns_without_view_frames(cx: &mut TestAppContext) {
    assert_eq!(spinner_frames(cx, false), 0);
}

/// Under reduce motion GPUI's `Svg::paint` draws the glyph's start pose and adds no scene animation; this pins
/// that the spinner asks for no frames there either.
#[gpui::test]
fn our_spinner_holds_still_under_reduce_motion(cx: &mut TestAppContext) {
    assert_eq!(spinner_frames(cx, true), 0);
}

/// The row under a reply (`timeline_menu.rs`): the copy button, faded, then the time.
fn footer(copy: AnyElement) -> AnyElement {
    super::h_flex()
        .gap_1()
        .text_size(super::META)
        .child(div().opacity(0.6).child(copy))
        .child("00:11")
        .into_any_element()
}

fn copy_buttons() -> Vec<(&'static str, AnyElement)> {
    vec![
        (
            "icon only",
            CopyButton::new("o-0")
                .value("x")
                .tooltip("Copy")
                .into_any_element(),
        ),
        (
            "in a reply's footer row",
            footer(CopyButton::new("o-1").value("x").into_any_element()),
        ),
    ]
}

#[gpui::test]
fn our_copy_button_takes_the_same_room(cx: &mut TestAppContext) {
    same_bounds(cx, copy_buttons);
}

struct OneCopy;
impl Render for OneCopy {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // A row, so the marked box shrinks to the button and a click at its center lands on it.
        div().flex().items_start().child(
            div()
                .debug_selector(|| "copy".into())
                .child(CopyButton::new("copy-code").value("cargo run")),
        )
    }
}

fn press(cx: &mut VisualTestContext) {
    let at = cx.debug_bounds("copy").expect("drawn").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|c| c.text())
}

/// The copy button's description: "Copied" while it shows the check (the same flag picks the icon), else none.
fn description(cx: &mut VisualTestContext) -> Option<String> {
    let snaps = cx.update(|window, _| crate::test_support::snapshots(window));
    let node = snaps
        .iter()
        .find(|s| s.label() == Some("Copy"))
        .expect("a node named Copy");
    node.description().map(str::to_owned)
}

#[gpui::test]
fn a_click_copies_once_until_it_resets(cx: &mut TestAppContext) {
    super::button_test::setup(cx);
    let (_, cx) = cx.add_window_view(|_, _| OneCopy);
    cx.run_until_parked();
    assert_eq!(description(cx), None);
    press(cx);
    assert_eq!(clipboard(cx).as_deref(), Some("cargo run"));
    assert_eq!(
        description(cx).as_deref(),
        Some("Copied"),
        "the check shows"
    );

    cx.write_to_clipboard(ClipboardItem::new_string("other".into()));
    press(cx);
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("other"),
        "while it shows the check, a click writes nothing"
    );

    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert_eq!(description(cx), None, "the copy icon is back after 2 s");
    press(cx);
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("cargo run"),
        "and copies again"
    );
}

#[gpui::test]
fn it_is_a_button_named_copy_unless_named(cx: &mut TestAppContext) {
    struct Two;
    impl Render for Two {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(CopyButton::new("a").value("x")).child(
                CopyButton::new("b")
                    .value("y")
                    .accessibility_label("Copy reply: hi"),
            )
        }
    }
    super::button_test::setup(cx);
    let (_, cx) = cx.add_window_view(|_, _| Two);
    cx.run_until_parked();
    let snaps = cx.update(|window, _| crate::test_support::snapshots(window));
    for name in ["Copy", "Copy reply: hi"] {
        let s = snaps
            .iter()
            .find(|s| s.label() == Some(name))
            .unwrap_or_else(|| panic!("no node named {name}"));
        assert_eq!(s.role(), Some(gpui::accesskit::Role::Button), "{name}");
    }
}

fn block(w: f32) -> gpui::Div {
    div().w(px(w)).h(px(10.))
}

fn status_bars() -> Vec<(&'static str, AnyElement)> {
    vec![
        (
            "left, center, right",
            StatusBar::new()
                .left(block(40.))
                .right(block(30.))
                .right(block(20.))
                .child(block(50.))
                .into_any_element(),
        ),
        (
            "left and center",
            StatusBar::new()
                .left(block(40.))
                .child(block(50.))
                .into_any_element(),
        ),
        (
            "center only, styled",
            StatusBar::new()
                .w_full()
                .child(block(50.))
                .into_any_element(),
        ),
    ]
}

#[gpui::test]
fn our_status_bar_takes_the_same_room(cx: &mut TestAppContext) {
    same_bounds(cx, status_bars);
}

/// Where each child lands, in each layout: a marked block per region, at a fixed bar width.
#[gpui::test]
fn our_status_bar_places_each_region_alike(cx: &mut TestAppContext) {
    fn mark(side: &str, case: usize, what: &str, w: f32) -> gpui::Div {
        let name = sel(format!("{side}-{case}-{what}"));
        block(w).debug_selector(move || name.into())
    }
    /// Layout `case`: 0 left + center + right, 1 left + center, 2 center only.
    fn ours(case: usize) -> AnyElement {
        let bar = StatusBar::new().w(px(500.));
        let bar = if case < 2 {
            bar.left(mark("ours", case, "left", 40.))
        } else {
            bar
        };
        let bar = if case == 0 {
            bar.right(mark("ours", case, "right", 30.))
        } else {
            bar
        };
        bar.child(mark("ours", case, "center", 50.))
            .into_any_element()
    }
    fn bars() -> Vec<(&'static str, AnyElement)> {
        (0..3).map(|c| ("marked", ours(c))).collect()
    }
    super::button_test::setup(cx);
    let (_, cx) = cx.add_window_view(|_, _| Cases(bars));
    cx.run_until_parked();
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (case, regions) in [
        (0, &["left", "center", "right"][..]),
        (1, &["left", "center"][..]),
        (2, &["center"][..]),
    ] {
        let o0 = cx
            .debug_bounds(sel(format!("ours-{case}")))
            .expect("drawn")
            .origin;
        for what in regions {
            let o = cx
                .debug_bounds(sel(format!("ours-{case}-{what}")))
                .expect("drawn");
            record.check(
                format!("layout {case} {what}"),
                format!("{:?}", o.origin - o0),
            );
        }
    }
    record.finish();
}

#[gpui::test]
fn our_status_bar_colors_come_from_the_same_keys(cx: &mut TestAppContext) {
    cx.update(|cx| {
        super::install_theme(cx).expect("every theme file loads");
    });
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for f in &FAMILIES {
        for mode in [ColorMode::Light, ColorMode::Dark] {
            cx.update(|cx| {
                let s = AppearanceSettings {
                    mode,
                    theme: f.key.into(),
                    ..Default::default()
                };
                themes::set(s.clone(), cx).detach();
                let ours = super::theme::Theme::global(cx);
                record.check(
                    format!("{} {mode:?}", f.key),
                    format!("{:?} {:?}", ours.status_bar, ours.status_bar_border),
                );
            });
        }
    }
    record.finish();
}
