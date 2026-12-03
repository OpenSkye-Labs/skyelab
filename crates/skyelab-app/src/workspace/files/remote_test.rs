//! A page showing another machine's thread opens no file picker or search: those files aren't on this machine.

use super::super::env_harness::*;
use super::{OpenFilePicker, SearchFiles};
use std::sync::Arc;

#[gpui::test]
fn a_remote_thread_page_opens_no_file_tools(cx: &mut gpui::TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let (ws, _, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    connect(&ws, &remote, cx);
    wait_until(cx, "the remote row", |cx| {
        raw_sidebar(&ws, cx)
            .iter()
            .any(|(_, r)| r.iter().any(|r| r == "fix the login bug"))
    });
    click_row(&ws, "fix the login bug", cx);

    cx.dispatch_action(OpenFilePicker);
    cx.dispatch_action(SearchFiles);
    cx.run_until_parked();
    // No root here, so a picker dialog would have panicked on open.
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.files_root(cx), None);
        assert!(ws.files.search.is_none());
    });
}
