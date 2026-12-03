//! #248.2: each chip's Remove is named after what it removes, so two chips don't read "Remove, Remove".

use gpui::TestAppContext;

#[gpui::test]
fn remove_buttons_name_their_file(cx: &mut TestAppContext) {
    let png = crate::ui::image_bombs::real(image::ImageFormat::Png, 8);
    let files = vec![
        skyelab_agent::Attachment::new("pasted-1.png", png).expect("a PNG"),
        skyelab_agent::Attachment::new("notes.txt", b"hi".to_vec()).expect("text"),
    ];
    let (one, cx) = super::composer_image_chip_test::composer_with(files, cx);
    one.view.update(cx, |v, cx| {
        v.composer.contexts.push(super::thread::composer::composer_context::ContextChip {
            id: 7,
            kind: super::thread::composer::composer_context::ChipKind::Terminal,
            label: "Terminal 2".into(),
            text: "ls".into(),
            open: false,
            bound: None,
            thread: None,
        });
        cx.notify();
    });
    cx.run_until_parked();
    let names = super::composer_image_chip_test::names(cx);
    for want in ["Remove pasted-1.png", "Remove notes.txt", "Remove Terminal 2"] {
        assert!(names.iter().any(|n| n == want), "MISSING {want:?}: {names:?}");
    }
    assert!(!names.iter().any(|n| n == "Remove"), "BARE_REMOVE: {names:?}");
}

#[gpui::test]
fn a_question_file_remove_names_its_file(cx: &mut TestAppContext) {
    use super::claude_folded_turns_test::{one_view, wait_until};
    use super::thread_model::Item;
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin, None);
    one.view
        .update_in(cx, |v, window, cx| v.submit_remote("question please", window, cx))
        .expect("started");
    let ask = |cx: &mut gpui::VisualTestContext| {
        one.view.read_with(cx, |v, _| {
            v.items.iter().find_map(|i| match i {
                Item::Approval(a) => Some(a.id.clone()),
                _ => None,
            })
        })
    };
    wait_until(cx, "the question", |cx| ask(cx).is_some());
    let id = ask(cx).expect("asked");
    one.view.update(cx, |v, cx| {
        v.attach_answer_paths(&id, 0, vec![std::path::Path::new("/tmp/notes.md").into()], cx);
    });
    cx.run_until_parked();
    let names = super::composer_image_chip_test::names(cx);
    assert!(names.iter().any(|n| n == "Remove notes.md"), "MISSING: {names:?}");
    assert!(!names.iter().any(|n| n == "Remove"), "BARE_REMOVE: {names:?}");
}
