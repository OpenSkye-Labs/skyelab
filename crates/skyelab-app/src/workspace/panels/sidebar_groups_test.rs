//! T3's sidebar groups: one list with no day headers (pinned first, then the rest), and Working (open) then Settled
//! (closed) pinned under it.

use super::super::{Sidebar, SidebarItem};
use super::Entry;
use crate::workspace::thread_list::{flat_sections, shelves};
use gpui::{SharedString, TestAppContext};

fn item(label: &'static str) -> SidebarItem {
    SidebarItem {
        id: SharedString::from(format!("thread-{label}")),
        label: label.into(),
        selected: false,
        action: Box::new(crate::workspace::NewThread),
        status: None,
        updated_ms: Some(1_800_000_000_000),
        account: None,
        project: Some("demo".into()),
    }
}

/// Each entry as a word: "head:<title>", "row:<label>", "shelf:<title>", "shelf-row:<label>", or "-".
fn words(s: &Sidebar, entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .map(|e| match *e {
            Entry::Header(i) => format!("head:{}", s.sections[i].title),
            Entry::Row(i, r) => format!("row:{}", s.sections[i].items[r].label),
            Entry::ShelfHead(k) => format!("shelf:{}", s.shelves[k].title),
            Entry::ShelfRow(k, r) => format!("shelf-row:{}", s.shelves[k].items[r].label),
            _ => "-".into(),
        })
        .filter(|w| w != "-")
        .collect()
}

#[gpui::test]
fn working_and_settled_pin_under_a_list_with_no_day_headers(cx: &mut TestAppContext) {
    cx.update(crate::settings::init);
    let sections = flat_sections(
        vec![item("pinned")],
        vec![item("busy")],
        vec![item("today"), item("last week")],
    );
    assert_eq!(
        sections
            .iter()
            .map(|s| s.title.to_string())
            .collect::<Vec<_>>(),
        ["Threads", "Working"]
    );
    assert!(sections[0].headless && !sections[1].headless && sections[1].foldable);
    let (side, cx) = cx.add_window_view(|window, cx| {
        let mut s = Sidebar::new(sections, window, cx);
        s.shelves = shelves(Vec::new(), vec![item("done")]);
        s.rows_changed(cx);
        s
    });
    let split = |cx: &mut gpui::VisualTestContext| {
        side.read_with(cx, |s, _| {
            let at = s.pinned_at();
            (words(s, &s.entries[..at]), words(s, &s.entries[at..]))
        })
    };
    let (list, pinned) = split(cx);
    assert_eq!(
        list,
        ["row:pinned", "row:today", "row:last week"],
        "one list, pinned first, no headers"
    );
    assert_eq!(
        pinned,
        ["head:Working", "row:busy", "shelf:Settled"],
        "Working open, then Settled closed, under the list"
    );

    side.update(cx, |s, cx| s.toggle(&"Settled".into(), cx));
    assert_eq!(
        split(cx).1,
        [
            "head:Working",
            "row:busy",
            "shelf:Settled",
            "shelf-row:done"
        ]
    );
    side.update(cx, |s, cx| s.toggle(&"Working".into(), cx));
    assert_eq!(
        split(cx).1,
        ["head:Working", "shelf:Settled", "shelf-row:done"]
    );
}

#[gpui::test]
fn an_empty_list_keeps_its_header_and_empty_state(cx: &mut TestAppContext) {
    cx.update(crate::settings::init);
    let sections = flat_sections(Vec::new(), vec![item("busy")], Vec::new());
    assert_eq!(sections.len(), 1, "no empty Threads section");
    let empty = super::super::SidebarSection {
        headless: true,
        ..crate::workspace::thread_list::plain_section("Threads", Vec::new())
    };
    let (side, cx) = cx.add_window_view(|window, cx| Sidebar::new(vec![empty], window, cx));
    side.read_with(cx, |s, _| {
        assert!(
            matches!(s.entries[..], [Entry::Header(0), Entry::Empty(0), ..]),
            "a headless section still titles its empty state"
        );
    });
}
