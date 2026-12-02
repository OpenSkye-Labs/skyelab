//! Acceptance (#238.4): a tooltip whose text has no spaces (a path, a host name) and fits the window draws on one line;
//! it never breaks inside a word, as the 360 px box did ("…/orbit-pla" / "nner").

use super::tooltip::Tooltip;
use gpui::{AppContext as _, IntoElement as _, TestAppContext, point, px, size};

fn height(text: &str, cx: &mut gpui::VisualTestContext) -> gpui::Pixels {
    let view = cx.update(|_, cx| cx.new(|_| Tooltip::new(text.to_owned())));
    cx.draw(point(px(0.), px(0.)), size(px(1400.), px(400.)), |_, _| view.into_any_element());
    cx.debug_bounds(Box::leak(format!("tooltip: {text}").into_boxed_str()))
        .unwrap_or_else(|| panic!("the tooltip {text:?} drew"))
        .size
        .height
}

#[gpui::test]
fn a_long_path_or_host_stays_on_one_line(cx: &mut TestAppContext) {
    super::test_support::setup(cx);
    let cx = cx.add_empty_window();
    let one = height("Open", cx);
    for text in [
        "~/projects/orbit/a-rather-long-project-name-from-the-monorepo/packages/x",
        "a-very-long-machine-name-for-the-build-farm.tail1234.ts.net:7287",
    ] {
        let h = height(text, cx);
        assert!(h <= one + px(0.5), "WRAPPED: {text:?} drew {h:?} tall, one line is {one:?}");
    }
}
