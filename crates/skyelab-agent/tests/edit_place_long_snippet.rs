//! #63: Claude pads an Edit's old_string with more unchanged lines than the patch's 3 lines of context; the finished
//! card must still number by the file.

use serde_json::json;
use skyelab_agent::timeline::cards::patch_start;

#[test]
fn a_snippet_longer_than_its_hunk_is_still_placed() {
    let old = "l10\nl11\nl12\nl13\nl14\nl15";
    let new = "l10\nl11\nl12\nl13\nl14\nL15";
    let result = json!({
        "filePath": "/w/a.txt", "oldString": old, "newString": new, "originalFile": null,
        "structuredPatch": [{"oldStart": 12, "oldLines": 7, "newStart": 12, "newLines": 7,
            "lines": [" l12", " l13", " l14", "-l15", "+L15", " l16", " l17", " l18"]}],
        "userModified": false, "replaceAll": false
    });
    assert_eq!(
        patch_start(&result),
        Some(10),
        "BUG: an Edit with more than 3 unchanged lines above its change gets no numbers"
    );
}

#[test]
fn a_hunk_that_does_not_match_the_snippet_places_nothing() {
    let result = |lines: serde_json::Value| {
        json!({"oldString": "l10\nl11\nl12\nl13\nl14\nl15", "newString": "l10\nl11\nl12\nl13\nl14\nL15",
            "structuredPatch": [{"oldStart": 12, "lines": lines}], "replaceAll": false})
    };
    // The context above the change isn't the snippet's own lines.
    let other = result(json!([" x12", " x13", " x14", "-l15", "+L15"]));
    assert_eq!(patch_start(&other), None);
    // The removed line isn't the snippet's.
    let removed = result(json!([" l12", " l13", " l14", "-l99", "+L15"]));
    assert_eq!(patch_start(&removed), None);
}

#[test]
fn a_snippet_twice_in_one_hunk_and_once_in_another_places_nothing() {
    let result = json!({"oldString": "a", "newString": "b", "replaceAll": false,
        "structuredPatch": [{"oldStart": 1, "lines": [" a", " a", "-c"]}, {"oldStart": 20, "lines": ["-a", "+b"]}]});
    assert_eq!(patch_start(&result), None);
}
