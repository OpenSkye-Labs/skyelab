//! #324.1: attached images sit in a tray of square thumbnails above the prompt, each with its own ×; other files stay
//! chips in a row of their own under the tray (T3's `ComposerAttachmentMediaRow`).

use crate::ui::test_support::snapshots;
use gpui::{Modifiers, TestAppContext};

fn files() -> Vec<skyelab_agent::Attachment> {
    let png = crate::ui::image_bombs::real(image::ImageFormat::Png, 8);
    vec![
        skyelab_agent::Attachment::new("notes.md", b"# hi".to_vec()).expect("text"),
        skyelab_agent::Attachment::new("shot.png", png).expect("a PNG"),
    ]
}

#[gpui::test]
fn images_are_tray_tiles_and_files_are_chips(cx: &mut TestAppContext) {
    let (_one, cx) = super::composer_image_chip_test::composer_with(files(), cx);
    let tile = cx
        .debug_bounds("composer-image-tile")
        .expect("NO_TILE: the image is not a tray tile");
    assert_eq!(
        (tile.size.width, tile.size.height),
        (gpui::px(64.), gpui::px(64.)),
        "TILE_SIZE: a tray tile is a 64 px square"
    );
    let chip = cx
        .debug_bounds("composer-file-chip")
        .expect("NO_CHIP: the text file is not a chip");
    assert!(
        tile.bottom() <= chip.top(),
        "TRAY_ORDER: the image tray sits above the file chips ({tile:?} vs {chip:?})"
    );
    let card = cx.debug_bounds("composer-card").expect("card");
    assert!(card.contains(&tile.center()), "the tray is inside the composer card");
    let names = super::composer_image_chip_test::names(cx);
    for want in ["Open image shot.png", "Attachment notes.md", "Remove shot.png", "Remove notes.md"] {
        assert!(names.iter().any(|n| n == want), "MISSING {want:?}: {names:?}");
    }
}

#[gpui::test]
fn the_tile_x_removes_only_its_image(cx: &mut TestAppContext) {
    let (one, cx) = super::composer_image_chip_test::composer_with(files(), cx);
    let tile = cx.debug_bounds("composer-image-tile").expect("tile");
    let snaps = cx.update(|window, _| snapshots(window));
    let x = snaps
        .iter()
        .find(|s| s.label() == Some("Remove shot.png"))
        .expect("the tile's remove button");
    assert!(
        tile.contains(&x.bounds().center()),
        "X_OUTSIDE: the × sits on the tile ({tile:?}, {:?})",
        x.bounds()
    );
    cx.simulate_click(x.bounds().center(), Modifiers::none());
    cx.run_until_parked();
    let left: Vec<String> = one
        .view
        .read_with(cx, |v, _| v.composer.attachments.iter().map(|a| a.name.clone()).collect());
    assert_eq!(left, ["notes.md"], "REMOVED_WRONG: the × removed {left:?}");
    assert!(cx.debug_bounds("composer-image-tile").is_none(), "the tile is gone");
}
