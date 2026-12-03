//! A connected machine's resources (1.9) land in the app's [`Machines`] book, follow its changes, and leave when it
//! disconnects or its connection is dropped.

use super::{Machines, RemoteEnv};
use gpui::{AppContext as _, TestAppContext, VisualTestContext};
use skyelab_daemon::testing::{Env, NODE_NAME, ca};
use skyelab_protocol::{AccountInfo, MachineResources};

fn with(label: &str) -> MachineResources {
    MachineResources {
        providers: vec![],
        accounts: vec![AccountInfo {
            id: "work".into(),
            label: label.into(),
            provider: "claude".into(),
            ..AccountInfo::default()
        }],
    }
}

fn label(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| {
        let m = Machines::shared(cx);
        m.read(cx)
            .all()
            .find(|(h, _)| *h == NODE_NAME)
            .map(|(_, r)| r.accounts[0].label.clone())
    })
}

#[gpui::test]
fn a_connected_machine_reports_then_leaves(cx: &mut TestAppContext) {
    cx.executor().allow_parking(); // the client and daemon threads wake the UI
    let cx = cx.add_empty_window();
    let mut remote = Env::start();
    remote.resources.set(with("Work"));
    let options = skyelab_client::testing::options(remote.port, ca().root());
    let client = skyelab_client::Client::connect(NODE_NAME, options).expect("client thread");
    let env = cx.new(|cx| RemoteEnv::new(NODE_NAME.into(), client, None, cx));
    crate::test_wait::wait_until(cx, "the machine's resources", |cx| {
        label(cx).as_deref() == Some("Work")
    });

    remote.resources.set(with("Renamed there"));
    crate::test_wait::wait_until(cx, "the pushed change", |cx| {
        label(cx).as_deref() == Some("Renamed there")
    });

    remote.stop();
    crate::test_wait::wait_until(cx, "gone once disconnected", |cx| label(cx).is_none());

    remote.serve();
    crate::test_wait::wait_until(cx, "back after the reconnect", |cx| label(cx).is_some());
    drop(env);
    crate::test_wait::wait_until(cx, "gone with its connection", |cx| label(cx).is_none());
}
