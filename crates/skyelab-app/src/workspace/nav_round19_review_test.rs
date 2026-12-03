//! Review of #262: a details card hidden by a page with no thread stops the limits poll, and a failed Usage read
//! stops its spinner and lets the next open read again.

use super::layout::ToggleThreadDetails;
use super::manage_harness::rig;
use super::usage_page::UsagePage;
use super::*;
use gpui::TestAppContext;
use std::sync::{Arc, Mutex};

#[gpui::test]
fn a_hidden_card_stops_the_usage_poll(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let t = r.thread("Alpha", cx);
    let _view = r.open(t, cx);
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();
    assert!(r.ws.read_with(cx, |ws, cx| ws.usage_shown(cx)), "precondition: the card polls");
    cx.dispatch_action(OpenBots);
    cx.run_until_parked();
    assert!(
        !r.ws.read_with(cx, |ws, cx| ws.usage_shown(cx)),
        "POLLS: the card isn't drawn on Bots, yet its accounts' CLIs keep running"
    );
}

#[gpui::test]
fn a_failed_read_stops_spinning(cx: &mut TestAppContext) {
    let store = Arc::new(Mutex::new(
        skyelab_store::Store::open_in_memory().expect("store"),
    ));
    // A poisoned lock: the read fails.
    let held = store.clone();
    let _ = std::thread::spawn(move || {
        let _guard = held.lock().expect("lock");
        panic!("poison the store");
    })
    .join();
    let page = cx.new(UsagePage::new);
    let mut config = AccountsConfig::default();
    config.accounts.push(skyelab_core::Account {
        id: "work".into(),
        label: "Work".into(),
        provider: Default::default(),
        config_dir: "/nonexistent".into(),
        gh_config_dir: None,
        ssh_agent: false,
    });
    page.update(cx, |p, cx| p.reload(store, &config, Default::default(), cx));
    assert!(page.read_with(cx, |p, _| p.loading), "precondition: reading");
    cx.run_until_parked();
    page.read_with(cx, |p: &UsagePage, _| {
        assert!(p.data.is_none());
        assert!(!p.loading, "SPINS: a failed read keeps its spinner forever");
        assert!(p.reading.is_empty());
    });
}
