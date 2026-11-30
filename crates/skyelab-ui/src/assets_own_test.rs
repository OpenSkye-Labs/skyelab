//! The app serves only its own artwork: every path it lists loads, and nothing else does.

use super::AppAssets;
use gpui::AssetSource as _;

#[test]
fn only_our_own_files_list_and_load() {
    let listed = AppAssets.list("").expect("list");
    assert!(listed.len() > 50, "our icons, logos and marks: {}", listed.len());
    for path in &listed {
        assert!(
            path.starts_with("icons/skyelab") || path.starts_with("brand/"),
            "{path} is not one of ours"
        );
        let bytes = AppAssets.load(path).expect("load").expect("listed paths load");
        assert!(bytes.starts_with(b"<svg") || bytes.starts_with(b"<?xml"), "{path} is an svg");
    }
    let mut deduped = listed.clone();
    deduped.dedup();
    assert_eq!(deduped, listed, "sorted, each once");
    assert_eq!(AppAssets.list("icons/skyelab/").expect("list").len() + 2 + 6, listed.len());
    for theirs in ["icons/maximize.svg", "icons/minimize.svg", "icons/search.svg", "icons/check.svg"] {
        assert!(AppAssets.load(theirs).expect("load").is_none(), "{theirs} is gone");
    }
}
