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
    assert_eq!(
        prompt, "@assets [notes.md](skyelab-file:notes.md) ",
        "NO_PATH: the folder's path goes into the prompt, the file as its chip"
    );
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

#[gpui::test]
fn a_drop_past_80_mib_stops_reading_and_says_why(cx: &mut TestAppContext) {
    let (one, cx) = super::composer_image_chip_test::composer_with(vec![], cx);
    let view = one.view.clone();
    let each = skyelab_agent::CLAUDE_MAX_IMAGE_BYTES; // the most a Claude account takes as a GIF
    let n = skyelab_agent::MAX_TOTAL_BYTES / each;
    let mut files: Vec<_> = (0..=n)
        .map(|i| {
            let mut gif = b"GIF89a".to_vec();
            gif.resize(each, 0);
            let p = one.dir.join(format!("{i}.gif"));
            std::fs::write(&p, gif).expect("gif");
            p
        })
        .collect();
    // Past the budget nothing more is read: a read of this one would replace the error with its own.
    files.push(one.dir.join("missing.txt"));
    view.update_in(cx, |t, window, cx| t.attach_paths(files, window, cx));
    for _ in 0..500 {
        cx.run_until_parked();
        if view.read_with(cx, |t, _| t.composer.attach_error.is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10)); // the reads run on a real thread
    }
    let (count, why) = view.read_with(cx, |t, _| {
        let why = t.composer.attach_error.as_ref().map(|(w, _)| w.to_string());
        (t.composer.attachments.len(), why)
    });
    assert_eq!(count, n, "exactly 80 MiB fits");
    assert_eq!(why.as_deref(), Some("a message can carry up to 80 MB of files"));
}

#[gpui::test]
fn files_the_account_refuses_take_none_of_the_byte_budget(cx: &mut TestAppContext) {
    let (one, cx) = super::composer_image_chip_test::composer_with(vec![], cx);
    let view = one.view.clone();
    // Nine 9 MiB GIFs: under the 80 MiB total by size, but over Claude's 5 MB, so the account refuses each.
    let mut files: Vec<_> = (0..9)
        .map(|i| {
            let mut gif = b"GIF89a".to_vec();
            gif.resize(9 << 20, 0);
            let p = one.dir.join(format!("{i}.gif"));
            std::fs::write(&p, gif).expect("gif");
            p
        })
        .collect();
    let note = one.dir.join("note.txt");
    std::fs::write(&note, "after the gifs").expect("note");
    files.push(note);
    view.update_in(cx, |t, window, cx| t.attach_paths(files, window, cx));
    for _ in 0..500 {
        cx.run_until_parked();
        if view.read_with(cx, |t, _| !t.composer.attachments.is_empty()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10)); // the reads run on a real thread
    }
    let names: Vec<String> =
        view.read_with(cx, |t, _| t.composer.attachments.iter().map(|a| a.name.clone()).collect());
    assert_eq!(names, ["note.txt"], "BUDGET_CHARGED: refused GIFs used up the 80 MB and the note was skipped");
}

#[gpui::test]
fn a_send_past_the_caps_is_refused_and_keeps_the_composer(cx: &mut TestAppContext) {
    // As a late read or restore could leave it: 85 MiB held, past the 80 MiB a message carries.
    let files = (0..17)
        .map(|i| skyelab_agent::Attachment::new(format!("{i}.txt"), vec![b'a'; 5 << 20]).expect("file"))
        .collect();
    let (one, cx) = super::composer_image_chip_test::composer_with(files, cx);
    let view = one.view.clone();
    view.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("send these", window, cx));
        t.submit(super::thread::composer::Submit::Send, window, cx);
    });
    cx.run_until_parked();
    let (files, prompt, notice) = view.read_with(cx, |t, cx| {
        (t.composer.attachments.len(), t.prompt.read(cx).value().to_string(), t.composer.notice.clone())
    });
    assert_eq!((files, prompt.as_str()), (17, "send these"), "SENT_PAST_CAPS: the composer was emptied");
    assert!(notice.is_some_and(|n| n.contains("80 MB")));
}
