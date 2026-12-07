//! #324.3: a dropped folder adds its path to the prompt and is never read or attached (T3: "Nothing is uploaded").

use gpui::TestAppContext;

#[gpui::test]
fn a_dropped_folder_adds_its_path_and_attaches_nothing(cx: &mut TestAppContext) {
    let (one, cx) = super::composer_image_chip_test::composer_with(vec![], cx);
    let (dir, view) = (one.dir.clone(), one.view.clone());
    let folder = dir.join("assets");
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(folder.join("big.txt"), "x").expect("file in it");
    let file = dir.join("notes.md");
    std::fs::write(&file, "# hi").expect("file");
    view.update_in(cx, |t, window, cx| {
        t.attach_paths(vec![folder.clone(), file.clone()], window, cx)
    });
    cx.run_until_parked();
    let (names, prompt) = view.read_with(cx, |t, cx| {
        let names: Vec<String> = t.composer.attachments.iter().map(|a| a.name.clone()).collect();
        (names, t.prompt.read(cx).value().to_string())
    });
    assert_eq!(names, ["notes.md"], "FOLDER_ATTACHED: only the file is attached");
    assert_eq!(prompt, "@assets ", "NO_PATH: the folder's path goes into the prompt");
    let err = view.read_with(cx, |t, _| t.composer.attach_error.is_some());
    assert!(!err, "a folder is not an attach error");
}

#[gpui::test]
fn a_folder_outside_the_project_goes_in_by_its_full_path(cx: &mut TestAppContext) {
    let (one, cx) = super::composer_image_chip_test::composer_with(vec![], cx);
    let view = one.view.clone();
    let outside = one.dir.parent().expect("the project's parent").join("elsewhere");
    std::fs::create_dir_all(&outside).expect("folder");
    view.update_in(cx, |t, window, cx| t.attach_paths(vec![outside.clone()], window, cx));
    cx.run_until_parked();
    let prompt = view.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string());
    let full = outside.to_string_lossy().replace('\\', "/");
    assert_eq!(prompt, format!("@{full} "));
}
