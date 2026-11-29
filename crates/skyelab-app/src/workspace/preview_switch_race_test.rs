//! A disk check started for one file never reloads into the next file the preview shows.

use crate::workspace::worktree_thread_test::{fixture, open_thread_with};

#[gpui::test]
fn a_check_in_flight_never_loads_into_the_next_file(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    std::fs::write(f.project.join("a.txt"), "a old\n").expect("write");
    std::fs::write(f.project.join("b.bin"), b"\0\x01\x02binary").expect("write");
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    let root = f.project.clone();
    ws.update_in(cx, |ws, window, cx| {
        ws.open_preview(root.clone(), "a.txt".into(), None, window, cx)
    });
    cx.run_until_parked();
    let p = ws
        .read_with(cx, |ws, _| {
            ws.files.preview.as_ref().and_then(|p| p.upgrade())
        })
        .expect("preview");
    std::fs::write(f.project.join("a.txt"), "a new\n").expect("write");
    p.update_in(cx, |p, window, cx| {
        p.disk_changed(cx);
        p.show(root.clone(), "b.bin".into(), None, window, cx);
    });
    cx.run_until_parked();
    p.read_with(cx, |p, cx| {
        assert!(
            p.edit.base.is_none() && !p.editor.read(cx).value().contains("a new"),
            "CROSS_FILE: a.txt's reload landed in b.bin's preview"
        );
    });
}
