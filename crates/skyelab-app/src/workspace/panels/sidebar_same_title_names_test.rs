//! #201.4: two threads with one title (a child and an older thread, as `start_thread` makes easily) gave two
//! "Snooze: <title>" and two "Settle: <title>". Every hover action (Snooze, Settle, Wake now, Un-settle) is named by
//! `shelf_name`, which adds the branch, or the project when there is none.

use super::super::sidebar::{RowMarks, SidebarItem};
use super::shelf_name;

fn item(title: &str) -> SidebarItem {
    SidebarItem {
        id: "t".into(),
        label: title.to_owned().into(),
        selected: false,
        action: Box::new(gpui::NoAction),
        status: None,
        updated_ms: None,
        account: None,
        project: None,
    }
}

fn marks(branch: Option<&str>) -> RowMarks {
    RowMarks {
        branch: branch.map(|b| b.to_owned().into()),
        ..Default::default()
    }
}

#[test]
fn same_titled_rows_get_different_action_names() {
    let (a, b) = (item("Fix the login"), item("Fix the login"));
    assert_ne!(
        shelf_name(&a, &marks(Some("main")), "app"),
        shelf_name(&b, &marks(Some("skyelab/child")), "app"),
        "told apart by branch"
    );
    assert_ne!(
        shelf_name(&a, &marks(None), "app"),
        shelf_name(&b, &marks(None), "site"),
        "no branch: told apart by project"
    );
    assert_eq!(
        shelf_name(&a, &marks(Some("main")), "app"),
        "Fix the login, main"
    );
    assert_eq!(
        shelf_name(&a, &marks(None), ""),
        "Fix the login",
        "nothing to add"
    );
}

/// A saved machine's thread row says where it runs, as its meta line shows.
#[test]
fn a_remote_rows_name_has_its_machine() {
    let m = RowMarks {
        machine: Some("desk".into()),
        ..Default::default()
    };
    let name = super::thread_label(&item("Fix the login"), "app", &m, false);
    assert_eq!(name, "Fix the login, app, on desk");
}
