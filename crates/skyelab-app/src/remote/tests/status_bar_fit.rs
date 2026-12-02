//! Acceptance (#163): a long Remote status shows its short word in the bar and keeps its whole text as its accessible
//! name; a long store error is cut with "…" inside the bar on one line; the bar's other items stay on screen.

use super::calls::sharing_workspace;
use super::*;
use crate::ui::test_support::snapshots;
use gpui::{Bounds, Pixels, px, size};

/// Draws a fresh frame and returns the bounds of the node named `label`, for each label.
fn redraw(cx: &mut VisualTestContext) -> Vec<(Option<String>, Bounds<Pixels>)> {
    Workspace::clear_shown_text();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .map(|s| (s.label().map(str::to_owned), s.bounds()))
        .collect()
}

fn bounds_of(nodes: &[(Option<String>, Bounds<Pixels>)], label: &str) -> Bounds<Pixels> {
    nodes
        .iter()
        .find(|(l, _)| l.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("{label:?} is drawn"))
        .1
}

/// The Remote item draws `word` whole, on one line, and ends inside the bar.
fn assert_short(item: Bounds<Pixels>, bar: Bounds<Pixels>, word: &str) {
    assert!(
        item.right() <= bar.right() + px(0.5),
        "status-remote {item:?} runs past the status bar {bar:?}"
    );
    let (drawn, width) = Workspace::shown_status_text("status-remote").expect("its text is drawn");
    assert_eq!(drawn, word, "the bar shows the status's short word");
    assert!(
        width <= item.size.width,
        "status-remote's text is wider than its item {item:?}"
    );
}

/// The item's drawn text is one line, cut with "…", no wider than the item, and the item ends inside the bar.
fn assert_cut(id: &str, item: Bounds<Pixels>, bar: Bounds<Pixels>) {
    assert!(
        item.right() <= bar.right() + px(0.5),
        "{id} {item:?} runs past the status bar {bar:?}"
    );
    let (drawn, width) = Workspace::shown_status_text(id).expect("the item's text is drawn");
    assert!(
        !drawn.contains('\n'),
        "{id} is drawn as several clipped lines: {drawn:?}"
    );
    assert!(drawn.ends_with('…'), "{id} isn't cut: {drawn:?}");
    assert!(
        width <= item.size.width,
        "{id}'s drawn text ({width:?}) is wider than its item {item:?}"
    );
}

#[gpui::test]
fn a_long_remote_status_shows_its_short_word_inside_the_status_bar(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, PathBuf::from("/bin/false"), cx);
    cx.simulate_resize(size(px(700.), px(600.)));
    let error = "the certificate for desktop.example.ts.net could not be fetched because the tailnet has \
                 HTTPS certificates turned off, so turn them on in the admin console and try again";
    f.remote.update(cx, |r, cx| {
        r.status = Status::Failed(error.into());
        cx.notify();
    });
    let nodes = redraw(cx);
    let bar = bounds_of(&nodes, "Status bar");
    assert_short(
        bounds_of(&nodes, &format!("Remote: Not sharing: {error}")),
        bar,
        "Sharing failed",
    );
    for other in ["Devices", "Account: Acme Team"] {
        let b = bounds_of(&nodes, other);
        assert!(
            b.left() >= bar.left() && b.right() <= bar.right() + px(0.5) && b.size.width > px(0.),
            "{other} {b:?} isn't inside the status bar {bar:?}"
        );
    }
}

#[gpui::test]
fn a_multi_line_remote_status_is_one_short_line(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, PathBuf::from("/bin/false"), cx);
    cx.simulate_resize(size(px(900.), px(600.)));
    // What a broken settings.toml leaves in the status: toml's error spans several lines, the first one short.
    let error = "bad settings.toml\n  |\n1 | x\n  |   ^\nexpected `.`, `=`, or a table header before the end of \
                 the line, then the rest of the file, which goes on for much longer than the bar is wide\n";
    f.remote.update(cx, |r, cx| {
        r.status = Status::Failed(error.into());
        cx.notify();
    });
    let nodes = redraw(cx);
    let bar = bounds_of(&nodes, "Status bar");
    assert_short(
        bounds_of(&nodes, &format!("Remote: Not sharing: {error}")),
        bar,
        "Sharing failed",
    );
}

#[gpui::test]
fn a_long_store_error_is_cut_inside_the_status_bar(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, PathBuf::from("/bin/false"), cx);
    cx.simulate_resize(size(px(700.), px(600.)));
    let error = "disk full\nwhile saving the thread list, so the last changes were \
                 not written and will be tried again when the next change comes in";
    f.ws.update(cx, |ws, cx| {
        ws.store_error = Some(error.into());
        cx.notify();
    });
    let nodes = redraw(cx);
    let bar = bounds_of(&nodes, "Status bar");
    assert_cut(
        "store-error",
        bounds_of(&nodes, &format!("Store error: {error}")),
        bar,
    );
}
