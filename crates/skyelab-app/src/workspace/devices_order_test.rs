//! #251 item 6: booted and shut-down simulators were mixed in one list, in the order the platform tool gives. Running
//! ones (booted, booting) come first in each platform's section, the rest after, each group in its listed order.

use super::devices_names_test::opened_all;
use crate::ui::test_support::snapshots;
use gpui::TestAppContext;
use gpui::accesskit::Role;

#[gpui::test]
fn running_devices_list_first(cx: &mut TestAppContext) {
    let cx = opened_all(cx);
    let mut rows: Vec<(gpui::Pixels, String)> = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(Role::Group) && s.label().is_some_and(|l| l.starts_with("iP")))
        .map(|s| (s.bounds().top(), s.label().unwrap_or_default().to_owned()))
        .collect();
    rows.sort_by(|a, b| f32::from(a.0).total_cmp(&f32::from(b.0)));
    let names: Vec<&str> = rows.iter().map(|(_, n)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "iPhone 17 Pro Max",
            "iPad Pro 13-inch (M5)",
            "iPad mini (A17 Pro)",
            "iPhone 17 Pro",
            "iPhone 17e",
            "iPad Air 11-inch (M3)",
        ],
        "RUNNING_NOT_FIRST"
    );
}
