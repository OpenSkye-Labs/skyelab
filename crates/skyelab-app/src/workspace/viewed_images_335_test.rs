//! Acceptance (#335, viewed images): images the agent read with a tool show as thumbnails under that run of work,
//! once each, and open in the image viewer. Only files in the thread's own folder are read; a failed or running read,
//! a text file and a file outside the folder show nothing.

use super::claude_folded_turns_test::{One, one_view, wait_until};
use super::thread_model::{Item, ToolItem};
use super::viewed_images::paths;
use gpui::{Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext};
use skyelab_core::Provider;
use std::path::Path;

fn read(id: &str, path: &str, result: Option<&str>, is_error: bool) -> Item {
    Item::Tool(ToolItem {
        id: id.into(),
        name: "Read".into(),
        input: String::new(),
        raw: serde_json::json!({ "file_path": path }),
        result: result.map(str::to_owned),
        is_error,
        edit_start: None,
    })
}

fn png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(2, 2, image::Rgb([255, 0, 0]))
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("encode");
    out.into_inner()
}

#[test]
fn the_last_call_of_a_run_lists_its_images_once() {
    let items: super::thread_model::Items = vec![
        Item::Prompt("look".into()),
        read("1", "/p/a.png", Some("ok"), false),
        Item::Thinking {
            id: "t".into(),
            text: "hm".into(),
        },
        read("2", "/p/a.png", Some("ok"), false),
        read("3", "/p/b.JPG", Some("ok"), false),
        read("4", "/p/notes.md", Some("ok"), false),
        read("5", "/p/bad.png", Some("no"), true),
        read("6", "/p/running.png", None, false),
        Item::Text("done".into()),
        read("7", "/p/c.png", Some("ok"), false),
    ]
    .into();
    let shown = |ix| -> Vec<(String, String)> { paths(&items, ix) };
    let pair = |id: &str, p: &str| (id.to_owned(), p.to_owned());
    assert_eq!(
        shown(7),
        vec![pair("2", "/p/a.png"), pair("3", "/p/b.JPG")],
        "the run's last call: a.png once, at its place, as its newest read"
    );
    assert!(shown(1).is_empty(), "not the run's last call");
    assert!(shown(2).is_empty(), "not a call");
    assert_eq!(
        shown(9),
        vec![pair("7", "/p/c.png")],
        "a new run after the reply"
    );
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn node(cx: &mut VisualTestContext, label: &str) -> Option<gpui::Bounds<Pixels>> {
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(label) && s.visible())
        .map(|s| s.bounds())
}

fn show(
    cx: &mut TestAppContext,
    items: impl FnOnce(&Path) -> Vec<Item>,
) -> (One, &mut VisualTestContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    let list = items(&one.dir);
    one.view.update(cx, |v, cx| {
        v.items = list.into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    (one, cx)
}

#[gpui::test]
fn a_read_image_shows_under_the_work_and_opens_in_the_viewer(cx: &mut TestAppContext) {
    let (_one, cx) = show(cx, |dir| {
        std::fs::write(dir.join("shot.png"), png()).expect("write");
        let p = dir.join("shot.png").to_string_lossy().into_owned();
        vec![
            Item::Prompt("look".into()),
            read("r1", &p, Some("ok"), false),
            Item::Text("A red square.".into()),
        ]
    });
    wait_until(cx, "the thumbnail draws", |cx| {
        node(cx, "Open image shot.png").is_some()
    });
    let thumb = node(cx, "Open image shot.png").expect("THUMB");
    click(cx, thumb.center());
    assert!(
        node(cx, "Image: shot.png").is_some(),
        "VIEWER: the thumbnail opens the image viewer"
    );
}

#[gpui::test]
fn an_image_outside_the_thread_folder_is_not_read(cx: &mut TestAppContext) {
    let outside = tempfile::tempdir().expect("tmp");
    let file = outside.path().join("secret.png");
    std::fs::write(&file, png()).expect("write");
    let p = file.to_string_lossy().into_owned();
    let (_one, cx) = show(cx, |_| {
        vec![
            Item::Prompt("look".into()),
            read("r1", &p, Some("ok"), false),
            Item::Text("ok".into()),
        ]
    });
    for _ in 0..20 {
        cx.run_until_parked();
    }
    assert!(
        node(cx, "Open image secret.png").is_none(),
        "ESCAPE: a file outside the folder shows"
    );
    assert!(cx.debug_bounds("viewed-images").is_none());
}
