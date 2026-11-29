//! Own UI kit, stage 6a (.agent/plans/2026-11-29-own-ui-kit-text-editing-6a.md), criterion 11: our `TextField` lays out
//! its box, its text, a caret position and a selection where the reference field did (gpui-component's `Input` in
//! the same chrome; its numbers are frozen in `tests/frozen/`, stage 8j), at the app's 14 px rem.

use super::{Icon, Size, SkyeIcon, TextField, TextInput};
use gpui::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Pixels, Render,
    Styled as _, TestAppContext, Window, div, prelude::*, px,
};

const SIZES: [Size; 3] = [Size::Xs, Size::Sm, Size::Md];

fn sel(name: String) -> &'static str {
    Box::leak(name.into_boxed_str())
}

struct Fields {
    ours: Vec<Entity<TextInput>>,
}

fn cases() -> impl Iterator<Item = (usize, Size, bool)> {
    SIZES
        .into_iter()
        .flat_map(|s| [(s, false), (s, true)])
        .enumerate()
        .map(|(n, (s, p))| (n, s, p))
}

impl Render for Fields {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        let mut col = div().flex().flex_col().w(px(240.));
        for (n, size, prefix) in cases().take(self.ours.len()) {
            let ours = TextField::new(&self.ours[n])
                .with_size(size)
                .accessibility_label("Ours")
                .when(prefix, |f| f.prefix(Icon::new(SkyeIcon::Search).size_3p5()));
            col = col.child(
                div()
                    .debug_selector(move || sel(format!("ours-{n}")).into())
                    .child(ours),
            );
        }
        col
    }
}

/// `b` relative to `origin`.
fn rel(b: Bounds<Pixels>, origin: gpui::Point<Pixels>) -> Bounds<Pixels> {
    Bounds::new(b.origin - origin, b.size)
}

#[gpui::test]
fn our_field_lays_out_like_theirs(cx: &mut TestAppContext) {
    super::button_test::setup(cx);
    let (view, vcx) = cx.add_window_view(|window, cx| {
        let ours = cases()
            .map(|_| {
                let o = cx.new(|cx| TextInput::new(window, cx));
                o.update(cx, |i, cx| i.set_value("abc", window, cx));
                o
            })
            .collect();
        Fields { ours }
    });
    vcx.run_until_parked();
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (n, size, prefix) in cases() {
        let what = format!("{size:?} prefix {prefix}");
        let b = vcx
            .debug_bounds(sel(format!("ours-{n}")))
            .expect("ours drawn");
        record.check(format!("{what} box"), format!("{:?}", b.size));
        let o = view.read_with(vcx, |p, _| p.ours[n].clone());
        let ours = o.read_with(vcx, |s, _| {
            (s.text_bounds(), s.range_bounds(3..3), s.range_bounds(1..3))
        });
        for (part, y) in [
            ("text", ours.0),
            ("caret at 3", ours.1),
            ("selection 1..3", ours.2),
        ] {
            let y = y.map(|y| rel(y, b.origin));
            record.check(format!("{what} {part}"), format!("{y:?}"));
        }
    }
    record.finish();
}

#[gpui::test]
fn our_caret_is_one_pixel_wide_at_the_caret_position(cx: &mut TestAppContext) {
    super::button_test::setup(cx);
    let (view, vcx) = cx.add_window_view(|window, cx| {
        let o = cx.new(|cx| TextInput::new(window, cx));
        o.update(cx, |i, cx| i.set_value("abc", window, cx));
        Fields { ours: vec![o] }
    });
    let o = view.read_with(vcx, |p, _| p.ours[0].clone());
    vcx.update(|window, cx| {
        let f = gpui::Focusable::focus_handle(o.read(cx), cx);
        window.focus(&f, cx);
    });
    vcx.run_until_parked();
    let (caret, at) = o.read_with(vcx, |s, _| (s.caret_bounds(), s.range_bounds(3..3)));
    let (caret, at) = (caret.expect("a caret"), at.expect("laid out"));
    assert_eq!(
        caret.size.width,
        px(1.),
        "the reference's CURSOR_WIDTH, 1 px"
    );
    assert_eq!(caret.origin.x, at.origin.x);
}

/// The shapes the app uses besides the plain field, as the call sites build them.
struct Shapes {
    ours: Vec<Entity<TextInput>>,
}

const SHAPES: [&str; 4] = ["suffix", "cleanable", "bare", "bare large"];

impl Render for Shapes {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        let unit = || div().child("port");
        let o = &self.ours;
        let shapes = [
            TextField::new(&o[0]).suffix(unit()),
            TextField::new(&o[1]).cleanable(true),
            TextField::new(&o[2]).bare(),
            TextField::new(&o[3]).bare_large(),
        ];
        let mut col = div().flex().flex_col().w(px(240.));
        for (n, ours) in shapes.into_iter().enumerate() {
            let name = sel(format!("ours-{n}"));
            col = col.child(
                div()
                    .debug_selector(move || name.into())
                    .child(ours.into_any_element()),
            );
        }
        col
    }
}

#[gpui::test]
fn the_other_shapes_lay_out_like_theirs(cx: &mut TestAppContext) {
    super::button_test::setup(cx);
    let (view, vcx) = cx.add_window_view(|window, cx| Shapes {
        ours: SHAPES
            .map(|_| cx.new(|cx| TextInput::new(window, cx).default_value("abc")))
            .into(),
    });
    vcx.run_until_parked();
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (n, what) in SHAPES.into_iter().enumerate() {
        let b = vcx.debug_bounds(sel(format!("ours-{n}"))).expect("ours");
        let o = view.read_with(vcx, |s, _| s.ours[n].clone());
        let ours = o.read_with(vcx, |s, _| s.text_bounds().map(|x| rel(x, b.origin)));
        record.check(what, format!("{:?} {ours:?}", b.size));
    }
    record.finish();
}
