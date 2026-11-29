//! Stage 8b: `ui::TestSupportExt` / `ui::test_support::snapshots` read the same facts gpui-base's did. Each case
//! draws one tree twice in one window, first under gpui-base's `.test_support()`, then under ours, and the two
//! snapshot lists must match field for field (paths and bounds included). Until 8j deletes gpui-base.

use crate::a11y_disabled::a11y_disabled;
use gpui::{
    AnyElement, AppContext as _, Context, Div, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Stateful, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, VisualTestContext, Window, accesskit, div, px,
};

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Theirs,
    Ours,
    Neither,
}

struct Rig {
    side: Side,
    focus: FocusHandle,
}

/// The corpus: one element per fact a test reads, and the states that change `visible` and `focused`.
fn cases() -> Vec<(&'static str, Stateful<Div>)> {
    let el = |id: &'static str| div().id(id).w(px(40.)).h(px(20.));
    vec![
        ("plain", el("plain")),
        (
            "button",
            el("button")
                .role(accesskit::Role::Button)
                .aria_label("Go")
                .on_click(|_, _, _| {}),
        ),
        (
            "described",
            el("described")
                .role(accesskit::Role::Button)
                .aria_label("Go")
                .aria_description("Runs it"),
        ),
        (
            "on",
            el("on")
                .role(accesskit::Role::CheckBox)
                .aria_label("On")
                .aria_toggled(accesskit::Toggled::True),
        ),
        (
            "off",
            el("off")
                .role(accesskit::Role::CheckBox)
                .aria_label("Off")
                .aria_toggled(accesskit::Toggled::False),
        ),
        (
            "mixed",
            el("mixed")
                .role(accesskit::Role::CheckBox)
                .aria_label("Mixed")
                .aria_toggled(accesskit::Toggled::Mixed),
        ),
        (
            "tab",
            el("tab")
                .role(accesskit::Role::Tab)
                .aria_label("Tab")
                .aria_selected(true),
        ),
        (
            "tab-off",
            el("tab-off")
                .role(accesskit::Role::Tab)
                .aria_label("Tab 2")
                .aria_selected(false),
        ),
        (
            "open",
            el("open")
                .role(accesskit::Role::Button)
                .aria_label("Menu")
                .aria_expanded(true),
        ),
        (
            "shut",
            el("shut")
                .role(accesskit::Role::Button)
                .aria_label("Menu 2")
                .aria_expanded(false),
        ),
        (
            "field",
            el("field")
                .role(accesskit::Role::TextInput)
                .aria_label("Name")
                .aria_value("Ada")
                .aria_placeholder("Your name"),
        ),
        (
            "hidden",
            el("hidden")
                .role(accesskit::Role::Button)
                .aria_label("Hidden")
                .invisible(),
        ),
        (
            "clear",
            el("clear")
                .role(accesskit::Role::Button)
                .aria_label("Clear")
                .opacity(0.),
        ),
        (
            "offscreen",
            el("offscreen")
                .role(accesskit::Role::Button)
                .aria_label("Far")
                .absolute()
                .left(px(5_000.)),
        ),
        (
            "half",
            el("half")
                .role(accesskit::Role::Button)
                .aria_label("Half")
                .absolute()
                .left(px(490.)),
        ),
    ]
}

fn observe(side: Side, el: Stateful<Div>) -> AnyElement {
    match side {
        Side::Theirs => gpui_base::TestSupportExt::test_support(el).into_any_element(),
        Side::Ours => crate::TestSupportExt::test_support(el).into_any_element(),
        Side::Neither => el.into_any_element(),
    }
}

impl Render for Rig {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let side = self.side;
        let focus = self.focus.clone();
        let focused = |el: Stateful<Div>| -> AnyElement {
            let el = el.role(accesskit::Role::Button).aria_label("Focus me");
            match side {
                Side::Theirs => gpui_base::TestSupportExt::test_support(el)
                    .track_focus(&focus)
                    .into_any_element(),
                Side::Ours => crate::TestSupportExt::test_support(el)
                    .track_focus(&focus)
                    .into_any_element(),
                Side::Neither => el.track_focus(&focus).into_any_element(),
            }
        };
        div()
            .id("rig")
            .relative()
            .size_full()
            .children(cases().into_iter().map(|(_, el)| observe(side, el)))
            // A clip of zero height: the element inside it draws nowhere.
            .child(
                div().h(px(0.)).overflow_hidden().child(observe(
                    side,
                    div()
                        .id("clipped")
                        .w(px(40.))
                        .h(px(20.))
                        .role(accesskit::Role::Button)
                        .aria_label("Clipped"),
                )),
            )
            // The disabled mark wraps the element, as `ui::Pressable` does.
            .child(match side {
                Side::Theirs => gpui_base::TestSupportExt::test_support(a11y_disabled(
                    div()
                        .id("disabled")
                        .w(px(40.))
                        .h(px(20.))
                        .role(accesskit::Role::Button)
                        .aria_label("Off"),
                    true,
                ))
                .into_any_element(),
                Side::Ours => crate::TestSupportExt::test_support(a11y_disabled(
                    div()
                        .id("disabled")
                        .w(px(40.))
                        .h(px(20.))
                        .role(accesskit::Role::Button)
                        .aria_label("Off"),
                    true,
                ))
                .into_any_element(),
                Side::Neither => div().into_any_element(),
            })
            .child(focused(div().id("focused").w(px(40.)).h(px(20.))))
            // Nested observed elements (a list and its options, as `TabList` and `CommandList` draw them).
            .child(observe(
                side,
                div()
                    .id("list")
                    .w(px(60.))
                    .h(px(40.))
                    .role(accesskit::Role::ListBox)
                    .aria_label("List")
                    .child(observe(
                        side,
                        div()
                            .id("option")
                            .w(px(40.))
                            .h(px(20.))
                            .role(accesskit::Role::ListBoxOption)
                            .aria_label("One"),
                    )),
            ))
            // Drawn later and prepainted as a root at its own offset.
            .child(
                div()
                    .absolute()
                    .top(px(200.))
                    .left(px(30.))
                    .child(gpui::deferred(observe(
                        side,
                        div()
                            .id("deferred")
                            .w(px(40.))
                            .h(px(20.))
                            .role(accesskit::Role::Button)
                            .aria_label("Later"),
                    ))),
            )
    }
}

/// Every snapshot fact ours keeps, one line per element, sorted (snapshots come in no fixed order). A macro, so
/// both snapshot types go through the one field list.
macro_rules! rows {
    ($snaps:expr) => {{
        let mut rows: Vec<String> = $snaps
            .iter()
            .map(|s| {
                format!(
                    "{:?} role={:?} checked={:?} selected={:?} expanded={:?} value={:?} bounds={:?} visible={} focused={:?} disabled={:?} label={:?} description={:?} placeholder={:?}",
                    s.path(), s.role(), s.checked(), s.selected(), s.expanded(), s.value(), s.bounds(), s.visible(),
                    s.focused(), s.disabled(), s.label(), s.description(), s.placeholder()
                )
            })
            .collect();
        rows.sort();
        rows
    }};
}

fn ours(vcx: &mut VisualTestContext) -> Vec<String> {
    rows!(vcx.update(|window, _| crate::test_support::snapshots(window)))
}

fn theirs(vcx: &mut VisualTestContext) -> Vec<String> {
    rows!(vcx.update(|window, _| gpui_base::test_support::snapshots(window)))
}

fn draw(vcx: &mut VisualTestContext, rig: &gpui::Entity<Rig>, side: Side) {
    rig.update(vcx, |rig, cx| {
        rig.side = side;
        cx.notify();
    });
    vcx.run_until_parked();
}

fn rig(cx: &mut TestAppContext) -> (gpui::Entity<Rig>, &mut VisualTestContext) {
    crate::test_support::setup(cx);
    let (rig, vcx) = cx.add_window_view(|_, cx| Rig {
        side: Side::Theirs,
        focus: cx.focus_handle(),
    });
    vcx.simulate_resize(gpui::size(px(500.), px(400.)));
    vcx.run_until_parked();
    (rig, vcx)
}

#[gpui::test]
fn ours_reads_every_fact_theirs_does(cx: &mut TestAppContext) {
    let (rig, vcx) = rig(cx);
    let focus = rig.read_with(vcx, |rig, _| rig.focus.clone());
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for focused in [false, true] {
        if focused {
            vcx.update(|window, cx| window.focus(&focus, cx));
        }
        draw(vcx, &rig, Side::Theirs);
        let reference = theirs(vcx);
        assert_eq!(
            reference.len(),
            21,
            "every case is in gpui-base's snapshots: {reference:#?}"
        );
        for (i, row) in reference.iter().enumerate() {
            record.check(format!("focused {focused} {i}"), row);
        }
        draw(vcx, &rig, Side::Ours);
        assert_eq!(ours(vcx), reference, "focused = {focused}");
    }
    record.finish();
}

#[gpui::test]
fn an_element_no_longer_drawn_leaves_the_snapshots(cx: &mut TestAppContext) {
    let (rig, vcx) = rig(cx);
    draw(vcx, &rig, Side::Ours);
    assert!(!ours(vcx).is_empty());
    assert!(theirs(vcx).is_empty(), "only ours registered this frame");
    draw(vcx, &rig, Side::Neither);
    assert_eq!(
        ours(vcx),
        Vec::<String>::new(),
        "a frame without them drops them, as theirs does"
    );
}

#[gpui::test]
fn each_window_has_its_own_snapshots(cx: &mut TestAppContext) {
    crate::test_support::setup(cx);
    let one = cx.add_window(|_, cx| Rig {
        side: Side::Ours,
        focus: cx.focus_handle(),
    });
    let two = cx.add_window(|_, cx| Rig {
        side: Side::Neither,
        focus: cx.focus_handle(),
    });
    cx.run_until_parked();
    let count = |cx: &mut TestAppContext, w: gpui::WindowHandle<Rig>| {
        cx.update_window(w.into(), |_, window, _| {
            crate::test_support::snapshots(window).len()
        })
        .expect("window open")
    };
    assert_eq!(count(cx, one), 21);
    assert_eq!(
        count(cx, two),
        0,
        "the other window's elements are not in this one's"
    );
}

/// Counts its renders, so the test can tell GPUI reused it.
struct Cached(std::rc::Rc<std::cell::Cell<usize>>);
impl Render for Cached {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.set(self.0.get() + 1);
        crate::TestSupportExt::test_support(
            div()
                .id("kept")
                .w(px(40.))
                .h(px(20.))
                .role(accesskit::Role::Button)
                .aria_label("Kept"),
        )
    }
}
struct Sibling(usize);
impl Render for Sibling {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(format!("{}", self.0))
    }
}
struct Host(gpui::Entity<Cached>, gpui::Entity<Sibling>);
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(
                gpui::AnyView::from(self.0.clone())
                    .cached(gpui::StyleRefinement::default().size_full()),
            )
            .child(self.1.clone())
    }
}

#[gpui::test]
fn a_cached_view_keeps_its_snapshots_while_a_sibling_redraws(cx: &mut TestAppContext) {
    crate::test_support::setup(cx);
    let renders = std::rc::Rc::new(std::cell::Cell::new(0));
    let (cached, sibling) =
        cx.update(|cx| (cx.new(|_| Cached(renders.clone())), cx.new(|_| Sibling(0))));
    let (_, vcx) = cx.add_window_view(|_, _| Host(cached, sibling.clone()));
    vcx.run_until_parked();
    let label = |vcx: &mut VisualTestContext| {
        vcx.update(|window, _| crate::test_support::snapshots(window))
            .iter()
            .filter_map(|s| s.label().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    assert_eq!(label(vcx), ["Kept"]);
    for n in 1..4 {
        sibling.update(vcx, |s, cx| {
            s.0 = n;
            cx.notify();
        });
        vcx.run_until_parked();
        assert_eq!(label(vcx), ["Kept"], "after sibling redraw {n}");
    }
    assert_eq!(
        renders.get(),
        1,
        "the cached view was reused, not drawn again"
    );
}

#[gpui::test]
#[should_panic(expected = "focus binding was not observed")]
fn a_focusable_element_whose_binding_was_missed_panics_on_focused(cx: &mut TestAppContext) {
    crate::test_support::setup(cx);
    struct Missed(FocusHandle);
    impl Render for Missed {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            // track_focus before test_support: the wrapper never sees the handle.
            crate::TestSupportExt::test_support(div().id("missed").size_8().track_focus(&self.0))
        }
    }
    let (_, vcx) = cx.add_window_view(|_, cx| Missed(cx.focus_handle()));
    vcx.run_until_parked();
    let snaps = vcx.update(|window, _| crate::test_support::snapshots(window));
    let _ = snaps[0].focused();
}

/// Production pays nothing: the registry and `Observed` live only in the cfg-gated `test_support` module, and the
/// always-built trait returns the element itself outside it.
#[test]
fn the_snapshot_code_is_test_only() {
    let src = |f: &str| {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("src")
                .join(f),
        )
        .expect("read source")
    };
    let lib = src("lib.rs");
    assert!(
        lib.contains("#[cfg(any(test, feature = \"test-support\"))]\npub mod test_support;"),
        "test_support is built only for tests"
    );
    let observe = src("observe.rs");
    assert!(
        !observe.contains("struct Observed") && !observe.contains("thread_local!"),
        "the registry stays in test_support"
    );
    assert!(
        observe.contains(
            "#[cfg(not(any(test, feature = \"test-support\")))]\npub type ObservedElement<E> = E;"
        ),
        "normal builds get the element itself"
    );
}
