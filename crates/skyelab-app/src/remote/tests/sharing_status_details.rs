//! #156 (reopened) and #254: the sharing status pill was one line cut with "…", its whole text only in a tooltip, so
//! it read as a bug. The pill now says the short state, and the long part (host and certificate date, or why it
//! failed) is a line of its own that wraps, on Machines → This machine and on Sharing & access, wide and narrow.

use super::calls::sharing_workspace;
use super::*;
use crate::ui::test_support::snapshots;

#[gpui::test]
fn the_long_status_is_its_own_line_on_both_pages(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    let (full, short, details) = f.remote.read_with(cx, |r, _| {
        (
            r.status.label().to_string(),
            r.status.short_label(),
            r.status.details().map(|d| d.to_string()),
        )
    });
    let details = details.expect("a sharing status has details");
    assert!(details.contains("UTC"), "the certificate date: {details}");
    assert!(!short.contains("UTC"), "the pill stays short: {short}");
    f.ws.update_in(cx, |ws, window, cx| {
        ws.set_environments(
            Arc::new(FakeTailnet::default()),
            None,
            skyelab_client::Options::default(),
            window,
            cx,
        )
    });
    for width in [1940., 900.] {
        cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(720.)));
        for (section, row) in [
            (crate::settings::Section::Machines, "machines-sharing-row"),
            (crate::settings::Section::Sharing, "sharing-row"),
        ] {
            cx.dispatch_action(crate::workspace::OpenSettingsSection { section });
            cx.run_until_parked();
            let row = cx
                .debug_bounds(row)
                .unwrap_or_else(|| panic!("{section:?} at {width}: the sharing row is drawn"));
            let pill = cx
                .update(|window, _| snapshots(window))
                .into_iter()
                .find(|s| s.label() == Some(full.as_str()))
                .unwrap_or_else(|| {
                    panic!("{section:?} at {width}: the pill is named by the whole status")
                })
                .bounds();
            let line = cx
                .debug_bounds("sharing-status-details")
                .unwrap_or_else(|| {
                    panic!("{section:?} at {width}: the status details have no line of their own")
                });
            for (what, b) in [("pill", pill), ("details", line)] {
                assert!(
                    b.left() >= row.left() && b.right() <= row.right() + gpui::px(0.5),
                    "{section:?} at {width}: the {what} {b:?} runs out of its row {row:?}"
                );
            }
            assert!(
                line.top() >= pill.bottom() - gpui::px(0.5),
                "{section:?} at {width}: the details {line:?} aren't under the pill {pill:?}"
            );
        }
    }
}
