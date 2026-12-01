//! Acceptance (#141): the T3 preview starts with nothing ticked; a pick ticks only its own row; a folder with no
//! suggestion says so and can't be imported until an account is picked; a suggestion says why.

use super::import_t3::view::T3Import;
use super::import_t3_rig::{T3, fx, open_dialog, t3};
use super::manage_harness::{Rig, rig};
use super::threads_test::wait_until;
use crate::ui::test_support::snapshots;
use gpui::{Entity, TestAppContext, VisualTestContext};
use std::path::Path;

/// `alpha` ran on acme (suggested), `beta` on an instance no account has, `code` holds `code/gamma` (both on acme).
fn projects(rig: &Rig) -> T3 {
    let t = t3(&rig.f.account_dir);
    let (alpha, beta, code, gamma) = (
        t.folder("alpha"),
        t.folder("beta"),
        t.folder("code"),
        t.folder("code/gamma"),
    );
    for (id, title, root, inst) in [
        ("p-a", "alpha", &alpha, "claude-acme"),
        ("p-b", "beta", &beta, "claude-other"),
        ("p-c", "code", &code, "claude-acme"),
        ("p-g", "gamma", &gamma, "claude-acme"),
    ] {
        fx::project(&t.db, id, title, root, "[]");
        fx::thread(&t.db, &format!("{id}-1"), id, "t", (inst, "claudeAgent"), None, false);
    }
    t
}

fn ix(view: &Entity<T3Import>, root: &Path, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |v, _| v.plans.iter().position(|p| p.root == root).expect("row"))
}

fn description(label: &str, cx: &mut VisualTestContext) -> String {
    let rows = cx.update(|window, _| snapshots(window));
    rows.iter()
        .find(|s| s.role() == Some(gpui::Role::CheckBox) && s.label() == Some(label))
        .unwrap_or_else(|| panic!("{label}'s row"))
        .description()
        .unwrap_or_default()
        .to_owned()
}

#[gpui::test]
fn the_preview_starts_with_nothing_ticked(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx);
    let t = projects(&rig);
    let view = open_dialog(&rig, &t, cx);
    cx.run_until_parked();
    let alpha = ix(&view, &t.home.join("alpha"), cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.plans[alpha].account.as_deref(), Some("acme"), "a row that could be ticked");
        assert!(v.checked.iter().all(|c| !c), "{:?}", v.checked);
        assert_eq!(v.choices().map(|c| c.len()), Some(0));
    });
    let rows = cx.update(|window, _| snapshots(window));
    assert!(
        rows.iter().any(|s| s.label() == Some("Import 0 projects")),
        "the Import button offers nothing"
    );
}

#[gpui::test]
fn a_pick_ticks_only_its_row_and_an_unsuggested_row_waits_for_one(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx);
    let t = projects(&rig);
    let view = open_dialog(&rig, &t, cx);
    cx.run_until_parked();
    let (alpha, beta, code, gamma) = (
        ix(&view, &t.home.join("alpha"), cx),
        ix(&view, &t.home.join("beta"), cx),
        ix(&view, &t.home.join("code"), cx),
        ix(&view, &t.home.join("code/gamma"), cx),
    );
    view.read_with(cx, |v, _| {
        assert_eq!(v.plans[code].suggested, None, "a parent of another listed folder");
        assert_eq!(v.plans[code].account, None);
        assert_eq!(v.plans[gamma].account.as_deref(), Some("acme"));
    });
    assert!(description("alpha", cx).contains("Suggested: 1 of 1 threads ran under it"));
    assert!(description("beta", cx).contains("No suggestion; pick an account"));
    assert!(description("code", cx).contains("No suggestion; pick an account"));

    // Ticked by hand with no account: Import waits for a pick.
    view.update(cx, |v, cx| v.toggle(code, cx));
    view.read_with(cx, |v, _| {
        assert!(v.checked[code]);
        assert!(v.choices().is_none(), "Import stays off until code has an account");
    });
    view.update(cx, |v, cx| v.toggle(code, cx));

    view.update(cx, |v, cx| v.pick(beta, "acme", cx));
    let v2 = view.clone();
    wait_until(cx, "the replan", |cx| {
        v2.read_with(cx, |v, _| v.off_main.iter().any(|(s, _)| *s == "plan"))
    });
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(v.checked[beta], "a pick ticks its row");
        for other in [alpha, code, gamma] {
            assert!(!v.checked[other], "row {other} stays unticked after the replan");
        }
        assert_eq!(v.choices().map(|c| c.len()), Some(1));
    });
}
