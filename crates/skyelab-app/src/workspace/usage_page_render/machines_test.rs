//! Acceptance (R3): a connected machine's accounts show in the Usage dialog and in Settings → Providers, read-only under
//! its name, and leave once it disconnects.

use crate::environment::Machines;
use crate::settings::Section;
use crate::ui::test_support::snapshots;
use crate::workspace::threads_test::{fixture, open_workspace, setup};
use crate::workspace::{OpenSettingsSection, OpenUsage};
use gpui::{EntityId, TestAppContext, VisualTestContext};
use skyelab_protocol::{AccountInfo, MachineResources, ProviderInfo, UsageLimit};

const HOST: &str = "lab.example-tailnet.ts.net";

fn lab() -> MachineResources {
    MachineResources {
        providers: vec![ProviderInfo {
            kind: "claude".into(),
            label: "Claude".into(),
            version: Some("2.1.0 (Claude Code)".into()),
            ..ProviderInfo::default()
        }],
        accounts: vec![
            AccountInfo {
                id: "remote-work".into(),
                label: "Lab Work".into(),
                provider: "claude".into(),
                signed_in: Some(false),
                usage: vec![UsageLimit {
                    label: "5h".into(),
                    used_percent: 42,
                    resets_at: None,
                    at_ms: 1,
                }],
                // A turn today and one ten days ago there: the range picks what counts.
                spend: vec![
                    skyelab_protocol::DaySpend {
                        days_ago: 0,
                        cost_micros: 124_600,
                        tokens: 9,
                        turns: 1,
                    },
                    skyelab_protocol::DaySpend {
                        days_ago: 10,
                        cost_micros: 1_000_000,
                        tokens: 9,
                        turns: 1,
                    },
                ],
                ..AccountInfo::default()
            },
            AccountInfo {
                id: "remote-reset".into(),
                label: "Lab Reset".into(),
                provider: "claude".into(),
                // Read at 80% before its reset: it says reset now, as its bar does.
                usage: vec![UsageLimit {
                    label: "5h".into(),
                    used_percent: 80,
                    resets_at: Some(1),
                    at_ms: 1,
                }],
                ..AccountInfo::default()
            },
            AccountInfo {
                id: "remote-limited".into(),
                label: "Lab Limited".into(),
                provider: "claude".into(),
                limited: true,
                // A window this machine doesn't know how to draw: left out, and no "no reading" next to Limited.
                usage: vec![UsageLimit {
                    label: "Monthly".into(),
                    used_percent: 99,
                    resets_at: None,
                    at_ms: 1,
                }],
                ..AccountInfo::default()
            },
        ],
    }
}

fn names(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

fn put(resources: Option<MachineResources>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        let machines = Machines::shared(cx);
        machines.update(cx, |m, cx| m.put(HOST, EntityId::from(7u64), resources, cx));
    });
}

#[gpui::test]
fn another_machines_accounts_show_in_usage_and_settings(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    // Tall enough that the machines' groups under the local accounts are drawn without scrolling.
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(2400.)));
    put(Some(lab()), cx);

    cx.dispatch_action(OpenUsage);
    let page = ws
        .read_with(cx, |ws, _| ws.usage.clone())
        .expect("usage page");
    crate::test_wait::wait_until(cx, "usage read", |cx| {
        page.read_with(cx, |p, _| p.data.is_some())
    });
    let usage_row = "Lab Work on lab: 5h 42% used, not signed in, $0.12 in 7 days";
    let shown = names(cx);
    assert!(
        shown.iter().any(|n| n == usage_row),
        "the lab's account shows in Usage: {shown:?}"
    );
    assert!(
        shown.iter().any(|n| n == "Lab Limited on lab: Limited"),
        "a limited account says so, and only that: {shown:?}"
    );
    assert!(
        shown.iter().any(|n| n == "Lab Reset on lab: 5h reset"),
        "a window past its reset says so: {shown:?}"
    );

    // The total and the chart count it too, and say so: this machine has no turns, the lab one today ($0.1246).
    page.read_with(cx, |p, _| {
        assert_eq!(p.view.machines, 1);
        assert!(
            (p.view.total.cost_usd - 0.1246).abs() < 1e-9,
            "{:?}",
            p.view.total
        );
        assert!(
            (p.view.days.last().expect("today").last().expect("machines") - 0.1246).abs() < 1e-9
        );
    });
    // Its spend there follows the page's range.
    page.update(cx, |p, cx| {
        p.set_range(skyelab_store::usage::Range::Month, cx)
    });
    let month = "Lab Work on lab: 5h 42% used, not signed in, $1.12 in 30 days";
    assert!(names(cx).iter().any(|n| n == month), "{:?}", names(cx));
    page.update(cx, |p, cx| {
        p.set_range(skyelab_store::usage::Range::Week, cx)
    });

    put(None, cx);
    let shown = names(cx);
    assert!(
        !shown.iter().any(|n| n == usage_row),
        "a machine that disconnected leaves: {shown:?}"
    );

    put(Some(lab()), cx);
    cx.dispatch_action(OpenSettingsSection {
        section: Section::Accounts,
    });
    let shown = names(cx);
    assert!(
        shown
            .iter()
            .any(|n| n == "Lab Work on lab: Claude, Not signed in"),
        "and in Settings → Providers: {shown:?}"
    );
    assert!(
        shown.iter().any(|n| n == "Claude 2.1.0"),
        "with what that machine has installed: {shown:?}"
    );
}
