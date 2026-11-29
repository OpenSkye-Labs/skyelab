//! Own UI kit, stage 6d-2c: the file preview draws SkyeLab's code editor (`ui::TextInput` in code mode drawn by
//! `ui::CodeEditor`), like for like with gpui-component's: opening at a line puts the caret at that line's start and
//! focuses the editor (theirs' `set_cursor_position` focused it), the file's language colors it, read-only refuses
//! typing until Edit is on, and the editor's accessibility node carries the file's text and its name.

use super::*;
use crate::ui::test_support::snapshots;
use crate::workspace::worktree_thread_test::{fixture, open_thread_with};
use gpui::VisualTestContext;

const RUST: &str =
    "// a file\nfn main() {\n    let a = 1;\n    let b = 2;\n    println!(\"{a}{b}\");\n}\n";

fn open_at<'a>(
    name: &str,
    text: &str,
    line: Option<u32>,
    cx: &'a mut gpui::TestAppContext,
) -> (
    crate::workspace::worktree_thread_test::Fixture,
    Entity<PreviewPanel>,
    &'a mut VisualTestContext,
) {
    let f = fixture();
    std::fs::write(f.project.join(name), text).expect("write");
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    let root = f.project.clone();
    let path = name.to_owned();
    ws.update_in(cx, |ws, window, cx| {
        ws.open_preview(root, path.into(), line, window, cx)
    });
    cx.run_until_parked();
    let p = ws
        .read_with(cx, |ws, _| {
            ws.files.preview.as_ref().and_then(|p| p.upgrade())
        })
        .expect("the Preview tab");
    (f, p, cx)
}

#[gpui::test]
fn opening_at_a_line_puts_the_caret_there_and_focuses_the_editor(cx: &mut gpui::TestAppContext) {
    let (_f, p, cx) = open_at("main.rs", RUST, Some(4), cx);
    let (line, at, focused) = p.update_in(cx, |p, window, cx| {
        let e: &Entity<crate::ui::TextInput> = &p.editor;
        let e = e.read(cx);
        (
            e.cursor_line(),
            e.cursor(),
            e.focus_handle(cx).is_focused(window),
        )
    });
    assert_eq!(line, 3, "line 4, 1-based");
    assert_eq!(
        at,
        RUST.match_indices('\n').nth(2).map_or(0, |(i, _)| i + 1),
        "at its start"
    );
    assert!(focused, "the editor takes the focus, as theirs did");
}

#[gpui::test]
fn the_file_s_language_colors_it(cx: &mut gpui::TestAppContext) {
    let (_f, p, cx) = open_at("main.rs", RUST, None, cx);
    let names = p.read_with(cx, |p, cx| {
        let e = p.editor.read(cx);
        [0, 1].map(|l| {
            e.painted_spans(l)
                .into_iter()
                .map(|(_, n)| n)
                .collect::<Vec<_>>()
        })
    });
    assert!(
        names[0].contains(&"comment"),
        "line 0 is a comment: {names:?}"
    );
    assert!(
        names[1].contains(&"keyword"),
        "`fn` is a keyword: {names:?}"
    );
}

#[gpui::test]
fn read_only_until_edit_then_typing_marks_it_dirty(cx: &mut gpui::TestAppContext) {
    let (_f, p, cx) = open_at("main.rs", RUST, Some(2), cx);
    cx.simulate_keystrokes("x");
    cx.run_until_parked();
    let text = |p: &Entity<PreviewPanel>, cx: &mut VisualTestContext| {
        p.read_with(cx, |p, cx| p.editor.read(cx).value().to_string())
    };
    assert_eq!(text(&p, cx), RUST, "read-only refuses the key");
    p.update_in(cx, |p, window, cx| p.toggle_edit(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("x");
    cx.run_until_parked();
    assert!(
        text(&p, cx).contains("\nxfn main()"),
        "the key lands at line 2's start"
    );
    assert!(
        p.read_with(cx, |p, _| p.title_text().ends_with(" •")),
        "the dot marks it"
    );
}

#[gpui::test]
fn the_editor_node_is_named_for_the_file_and_holds_its_text(cx: &mut gpui::TestAppContext) {
    let crlf = "fn main() {\r\n}\r\n";
    let (_f, _p, cx) = open_at("main.rs", crlf, None, cx);
    let snaps = cx.update(|window, _| snapshots(window));
    let n = snaps
        .iter()
        // The tab title carries the same name: the editor is the multi-line text node.
        .find(|s| s.label() == Some("main.rs") && s.role() == Some(gpui::Role::MultilineTextInput))
        .expect("a multi-line text node named for the file");
    assert_eq!(n.value(), Some(crlf), "the text as on disk, CRLF kept");
}
