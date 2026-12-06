//! The update pill's label and icon for every update state, where it collapses, and the popover title's wrap.

use super::update_notice::{Fit, expanded, fit, look, nowrap_version};
use crate::ui::SkyeIcon;
use crate::updates::{Step, UpdateStatus};
use gpui::px;

fn updating(step: Step) -> UpdateStatus {
    UpdateStatus::Updating {
        tag: "v9.9.9".into(),
        url: String::new(),
        step,
    }
}

#[test]
fn each_state_has_a_short_label_and_icon() {
    let available = UpdateStatus::Available {
        tag: "v9.9.9".into(),
        url: String::new(),
    };
    let label = |s: &UpdateStatus, folder| look(s, folder).expect("shown").label;
    assert_eq!(label(&available, false), "Update available");
    // The tooltip names the version the label leaves out.
    assert_eq!(
        look(&available, false).expect("shown").tip,
        "SkyeLab 9.9.9 is available"
    );
    let half = updating(Step::Downloading {
        done: 42,
        total: Some(100),
    });
    assert_eq!(label(&half, false), "Downloading… 42%");
    let unknown = updating(Step::Downloading {
        done: 42,
        total: None,
    });
    assert_eq!(label(&unknown, false), "Downloading…");
    let all_in = updating(Step::Downloading {
        done: 100,
        total: Some(100),
    });
    assert_eq!(label(&all_in, false), "Checking…");
    // It turns while it checks, so the verify and copy never looks stuck.
    assert_eq!(look(&all_in, false).expect("shown").icon, SkyeIcon::Loader);
    assert_eq!(label(&updating(Step::Ready), false), "Ready to restart");
    assert_eq!(label(&updating(Step::Ready), true), "Ready to install");
    let deferred = look(&updating(Step::Deferred), false).expect("shown");
    assert_eq!(deferred.label, "Updating when idle");
    assert_eq!(deferred.short, "When idle");
    assert_eq!(deferred.tip, "Updating to 9.9.9 when idle");
    assert!(!deferred.failed);
    let failed = look(&updating(Step::Failed("no network".into())), false).expect("shown");
    assert_eq!(failed.label, "Update failed");
    assert!(failed.failed);
    assert_eq!(failed.icon, SkyeIcon::CircleAlert);
    for s in [&available, &half, &updating(Step::Ready)] {
        let l = look(s, false).expect("shown");
        assert!(!l.failed, "{l:?}");
    }
    for s in [
        UpdateStatus::Idle,
        UpdateStatus::UpToDate,
        UpdateStatus::Failed("x".into()),
    ] {
        assert_eq!(look(&s, false), None);
    }
}

#[test]
fn the_pill_collapses_to_a_circle_under_80_px_of_room() {
    assert!(!expanded(px(0.)));
    assert!(!expanded(px(79.)));
    assert!(expanded(px(80.)));
}

#[test]
fn the_open_pill_drops_the_icon_then_the_full_label() {
    let f = |full, icon| Fit { full, icon };
    // Labels 90 and 40 wide: 24 of padding, the icon adds 20.
    assert_eq!(fit(px(90.), px(40.), px(134.)), f(true, true));
    assert_eq!(fit(px(90.), px(40.), px(114.)), f(true, false));
    assert_eq!(fit(px(90.), px(40.), px(84.)), f(false, true));
    assert_eq!(fit(px(90.), px(40.), px(64.)), f(false, false));
}

#[test]
fn the_popover_title_never_wraps_inside_a_version() {
    let title = nowrap_version("Couldn't update to Nightly 0.1.9-nightly.20261204");
    assert!(!title.contains('-'), "{title}");
    assert!(title.ends_with("0.1.9\u{2011}nightly.20261204"));
}

#[test]
fn a_nightly_offer_says_nightly() {
    let nightly = UpdateStatus::Available {
        tag: "v0.1.8-nightly.20261128".into(),
        url: String::new(),
    };
    let shown = look(&nightly, false).expect("shown");
    assert_eq!(
        (shown.label.as_str(), shown.short.as_str()),
        ("Nightly available", "Nightly")
    );
    assert_eq!(
        shown.tip,
        "SkyeLab Nightly 0.1.8-nightly.20261128 is available"
    );
}

/// Hosts the sidebar's pill slot alone.
struct PillHost;

impl gpui::Render for PillHost {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        use gpui::{ParentElement as _, Styled as _};
        let view = cx.entity_id();
        gpui::div()
            .p_4()
            .w(px(260.))
            .children(super::update_notice::pill(view, window, cx))
    }
}

#[gpui::test]
fn the_pill_is_a_named_button_that_opens_its_details(cx: &mut gpui::TestAppContext) {
    use crate::ui::test_support::snapshots;
    let fetch: crate::updates::Fetch = std::sync::Arc::new(|_| {
        Ok(skyelab_client::release::Release {
            tag: "v99.0.0".into(),
            url: format!("{}tag/v99.0.0", skyelab_core::update::RELEASES_PAGE),
            assets: vec![],
        })
    });
    crate::ui::test_support::setup(cx);
    cx.update(|cx| crate::updates::init(None, fetch, cx));
    cx.update(|cx| crate::updates::check(true, cx));
    cx.run_until_parked();
    let (_, cx) = cx.add_window_view(|_, _| PillHost);
    cx.run_until_parked();
    let pill = |cx: &mut gpui::VisualTestContext| {
        cx.update(|window, _| snapshots(window))
            .into_iter()
            .find(|s| s.label() == Some("Update available"))
            .expect("the pill is in the accessibility tree")
    };
    let shown = pill(cx);
    assert_eq!(shown.role(), Some(gpui::accesskit::Role::Button));
    assert_eq!(shown.description(), Some("SkyeLab 99.0.0 is available"));
    assert_eq!(shown.expanded(), Some(false));

    cx.simulate_click(shown.bounds().center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(pill(cx).expanded(), Some(true));
    let labels: Vec<String> = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    // No installer here, so Download (the release page); no inline Retry anywhere.
    assert!(labels.iter().any(|l| l == "Download"), "{labels:?}");
    assert!(!labels.iter().any(|l| l.contains("Retry")), "{labels:?}");
}

#[test]
fn the_check_button_says_each_state_the_pill_leaves_out() {
    use super::update_check::check_look;
    let l = |s: UpdateStatus| check_look(&s).expect("the check button shows");
    for s in [UpdateStatus::Idle, UpdateStatus::NoRelease] {
        let idle = l(s);
        assert_eq!((idle.name.as_str(), idle.icon), ("Check for updates", SkyeIcon::RefreshCw));
        assert!(!idle.busy && !idle.failed);
    }
    let checking = l(UpdateStatus::Checking);
    assert_eq!(checking.name, "Checking for updates…");
    assert!(checking.busy);
    let fresh = l(UpdateStatus::UpToDate);
    assert_eq!((fresh.name.as_str(), fresh.icon), ("SkyeLab is up to date. Check again", SkyeIcon::CircleCheck));
    let failed = l(UpdateStatus::Failed("offline".into()));
    assert_eq!((failed.name.as_str(), failed.icon), ("Couldn't check for updates. Try again", SkyeIcon::CircleAlert));
    assert!(failed.failed && !failed.busy);
    assert_eq!(failed.tip, "Couldn't check for updates: offline. Click to try again.");
    // An offer or an install in progress is the pill's.
    let available = UpdateStatus::Available { tag: "v9.9.9".into(), url: String::new() };
    assert_eq!(check_look(&available), None);
    assert_eq!(check_look(&updating(Step::Ready)), None);
}

/// Hosts the sidebar footer's update control (the pill or the check button) alone.
struct ControlHost;

impl gpui::Render for ControlHost {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        use gpui::{ParentElement as _, Styled as _};
        let view = cx.entity_id();
        gpui::div().p_4().w(px(260.)).flex().child(super::update_check::control(view, window, cx))
    }
}

#[gpui::test]
fn the_check_button_checks_and_says_up_to_date(cx: &mut gpui::TestAppContext) {
    use crate::ui::test_support::snapshots;
    let fetch: crate::updates::Fetch = std::sync::Arc::new(|_| {
        Ok(skyelab_client::release::Release {
            tag: "v0.0.1".into(),
            url: format!("{}tag/v0.0.1", skyelab_core::update::RELEASES_PAGE),
            assets: vec![],
        })
    });
    crate::ui::test_support::setup(cx);
    cx.update(|cx| crate::updates::init(None, fetch, cx));
    let (_, cx) = cx.add_window_view(|_, _| ControlHost);
    cx.run_until_parked();
    let find = |cx: &mut gpui::VisualTestContext, name: &str| {
        cx.update(|window, _| snapshots(window)).into_iter().find(|s| s.label() == Some(name))
    };
    let idle = find(cx, "Check for updates").expect("the idle check button is named");
    assert_eq!(idle.role(), Some(gpui::accesskit::Role::Button));
    cx.simulate_click(idle.bounds().center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(find(cx, "SkyeLab is up to date. Check again").is_some(), "the click didn't check");
}
