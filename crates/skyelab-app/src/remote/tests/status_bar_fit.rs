//! Acceptance (#163): a long Remote status is cut with "…" inside the status bar, keeps its whole text as its
//! accessible name, and the bar's other items stay on screen.

use super::calls::sharing_workspace;
use super::*;
use crate::ui::test_support::snapshots;
use gpui::{px, size};

#[gpui::test]
fn a_long_remote_status_is_cut_inside_the_status_bar(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, PathBuf::from("/bin/false"), cx);
    cx.simulate_resize(size(px(700.), px(600.)));
    let error = "the certificate for desktop.example.ts.net could not be fetched because the tailnet has \
                 HTTPS certificates turned off, so turn them on in the admin console and try again";
    f.remote.update(cx, |r, cx| {
        r.status = Status::Failed(error.into());
        cx.notify();
    });
    Workspace::clear_shown_text();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let full = format!("Remote: Not sharing: {error}");
    let nodes = cx.update(|window, _| snapshots(window));
    let by_label = |l: &str| {
        nodes
            .iter()
            .find(|s| s.label() == Some(l))
            .unwrap_or_else(|| panic!("{l:?} is drawn"))
            .bounds()
    };
    let bar = by_label("Status bar");
    let status = by_label(&full);
    assert!(
        status.right() <= bar.right() + px(0.5),
        "the Remote status {status:?} runs past the status bar {bar:?}"
    );
    let (drawn, width) =
        Workspace::shown_status_text("status-remote").expect("the Remote status text is drawn");
    assert!(drawn.ends_with('…'), "the long status isn't cut: {drawn:?}");
    assert!(
        width <= status.size.width,
        "the drawn status ({width:?}) is wider than its item {status:?}"
    );
    for other in ["Devices", "Account: Acme Team"] {
        let b = by_label(other);
        assert!(
            b.left() >= bar.left() && b.right() <= bar.right() + px(0.5) && b.size.width > px(0.),
            "{other} {b:?} isn't inside the status bar {bar:?}"
        );
    }
}
