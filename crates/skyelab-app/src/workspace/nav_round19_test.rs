//! Acceptance for #262 (navigation round 19): the rail's icons match Settings', thread-only header buttons leave
//! pages with no thread, Usage shows what it is reading, ⌘K opens Scheduled tasks, and rows drop a project every
//! listed thread shares.

use super::gh_pages::{OpenIssues, OpenPullRequests};
use super::layout::{ToggleRightPanel, ToggleThreadDetails};
use super::left_rail::{RailItem, rail_icon};
use super::manage_harness::rig;
use super::usage_page::UsagePage;
use super::*;
use crate::settings::Section;
use gpui::{TestAppContext, VisualTestContext};

fn labels(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

fn drawn(cx: &mut VisualTestContext, sel: &str) -> bool {
    cx.debug_bounds(Box::leak(sel.to_owned().into_boxed_str()))
        .is_some()
}

/// Item 1: one Usage icon (and one Scheduled tasks icon) in the rail, Settings and ⌘K.
#[test]
fn rail_icons_are_the_settings_sections_own() {
    assert_eq!(rail_icon(RailItem::Usage), Section::Usage.skye_icon());
    assert_eq!(rail_icon(RailItem::Scheduled), Section::Scheduled.skye_icon());
}

/// Item 2: Bots, Pull requests and Issues have no thread, so no Toggle thread details or Toggle tools panel; their
/// keys do nothing there; a thread page keeps both.
#[gpui::test]
fn thread_only_toggles_leave_pages_without_a_thread(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let t = r.thread("Alpha", cx);
    let _view = r.open(t, cx);
    assert!(drawn(cx, "toggle-details") && drawn(cx, "toggle-right"), "a thread page has both");

    for (name, open) in [
        ("Bots", Box::new(OpenBots) as Box<dyn gpui::Action>),
        ("Pull requests", Box::new(OpenPullRequests)),
        ("Issues", Box::new(OpenIssues)),
    ] {
        cx.update(|window, cx| window.dispatch_action(open.boxed_clone(), cx));
        cx.run_until_parked();
        assert!(!drawn(cx, "toggle-details"), "{name}: Toggle thread details still drawn");
        assert!(!drawn(cx, "toggle-right"), "{name}: Toggle tools panel still drawn");
        assert!(drawn(cx, "toggle-sidebar"), "{name}: the sidebar toggle stays");
        cx.dispatch_action(ToggleThreadDetails);
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
        let (details, right) = r.ws.read_with(cx, |ws, cx| {
            (
                ws.details_open,
                ws.dock.read(cx).is_dock_open(crate::ui::dock::DockPlacement::Right),
            )
        });
        assert!(!details && !right, "{name}: the keys opened a thread-only panel");
    }

    cx.dispatch_action(OpenThread { id: t });
    cx.run_until_parked();
    assert!(drawn(cx, "toggle-details") && drawn(cx, "toggle-right"), "back on the thread");
}

/// Item 3: while Usage reads, a spinner and the accounts being read, not plain text.
#[gpui::test]
fn usage_names_what_it_reads_beside_a_spinner(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    cx.dispatch_action(OpenUsage);
    cx.run_until_parked();
    let page = r
        .ws
        .read_with(cx, |ws, cx| ws.settings.as_ref().and_then(|s| s.read(cx).usage.clone()))
        .expect("usage page");
    page.update(cx, |p: &mut UsagePage, cx| {
        p.data = None;
        p.reading = vec!["Acme Team".into()];
        p.loading = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(drawn(cx, "usage-reading-spinner"), "no spinner while reading");
    let names = labels(cx);
    assert!(
        names.iter().any(|l| l == "Reading usage for Acme Team…"),
        "the status names the account: {names:?}"
    );
}

/// Item 3, the 4+ seconds: Usage picked in Settings' own nav reads the store at once, not only after the first
/// limits poll answers.
#[gpui::test]
fn usage_picked_in_the_nav_reads_at_once(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    cx.dispatch_action(OpenSettings);
    cx.run_until_parked();
    let settings = r.ws.read_with(cx, |ws, _| ws.settings.clone()).expect("settings");
    settings.update_in(cx, |s, window, cx| s.show(Section::Usage, window, cx));
    let page = settings
        .read_with(cx, |s, _| s.usage.clone())
        .expect("usage page");
    assert!(
        page.read_with(cx, |p: &UsagePage, _| p.data.is_some() || !p.reading.is_empty()),
        "UNREAD: Usage waits for the limits poll before reading the store"
    );
}

/// Item 4: ⌘K offers Open scheduled tasks with no query, and it opens Settings → Scheduled tasks.
#[gpui::test]
fn palette_opens_scheduled_tasks(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    cx.simulate_keystrokes(crate::palette::OPEN_PALETTE_KEY);
    cx.run_until_parked();
    let shown = cx
        .update(|_, cx| crate::palette::shown(cx))
        .expect("the palette is open");
    assert!(
        shown.rows.iter().any(|(_, title, _)| title == "Open scheduled tasks"),
        "not suggested: {shown:?}"
    );
    cx.simulate_keystrokes("escape");
    cx.dispatch_action(OpenScheduledTasks);
    cx.run_until_parked();
    let section = r.ws.read_with(cx, |ws, cx| {
        ws.settings_open
            .then(|| ws.settings.as_ref().map(|s| s.read(cx).section))
            .flatten()
    });
    assert_eq!(section, Some(Section::Scheduled));
    assert_eq!(r.ws.read_with(cx, |ws, cx| ws.rail_active(cx)), RailItem::Scheduled);
}

/// Item 5: every listed thread in one project: rows don't print it, their names still say it. Two projects: printed.
#[gpui::test]
fn rows_drop_a_project_every_listed_thread_shares(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let name = r.ws.read_with(cx, |ws, _| ws.projects[0].name.clone());
    let one = r.thread("Fix the upload retry", cx);
    let _two = r.thread("Tidy the sync worker", cx);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        !drawn(cx, &format!("row-project:thread-{one}")),
        "REPEATED: every row prints the one project"
    );
    let row = labels(cx)
        .into_iter()
        .find(|l| l.starts_with("Fix the upload retry"))
        .expect("the row's name");
    assert!(row.contains(&name), "the name lost the project: {row:?}");

    // A thread in a second project: now the label tells rows apart.
    let third = r.other_project_thread(cx);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(drawn(cx, &format!("row-project:thread-{one}")), "two projects: label gone");
    assert!(drawn(cx, &format!("row-project:thread-{third}")));
}
