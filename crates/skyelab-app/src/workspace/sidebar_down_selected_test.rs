use super::focus_rig::{named, press_until, rig_with_threads};
use gpui::TestAppContext;

fn row_no(name: &str) -> Option<usize> {
    name.split("Thread number ")
        .nth(1)
        .and_then(|t| t.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|d| d.parse().ok())
}

#[gpui::test]
fn down_from_search_enters_on_the_selected_row(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(30, cx);
    let shown = r.ws.read_with(cx, |ws, cx| {
        ws.sidebar.read(cx).sections.iter().flat_map(|s| &s.items).nth(12).map(|i| i.id.clone())
    });
    let id: i64 = shown
        .expect("a 13th row")
        .trim_start_matches("thread-")
        .parse()
        .expect("thread id");
    r.open(id, cx);
    press_until(cx, "tab", |n| n == "Search threads");
    cx.simulate_keystrokes("down");
    assert_eq!(row_no(&named(cx)), Some(17), "Down from the search field didn't enter on the selected row");
}
