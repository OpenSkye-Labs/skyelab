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

/// Run threads off then on (1.11): the serving machine closes the connection each time, and the client's own
/// reconnect brings both streams back. Nothing in the test reconnects or subscribes.
#[gpui::test]
fn shell_and_resources_come_back_with_run_threads(cx: &mut TestAppContext) {
    use skyelab_core::DeviceScope;
    cx.executor().allow_parking();
    let cx = cx.add_empty_window();
    let remote = Env::start();
    remote.resources.set(with("Work"));
    let options = skyelab_client::testing::options(remote.port, ca().root());
    let client = skyelab_client::Client::connect(NODE_NAME, options).expect("client thread");
    let env = cx.new(|cx| RemoteEnv::new(NODE_NAME.into(), client, None, cx));
    crate::test_wait::wait_until(cx, "the resources", |cx| {
        label(cx).as_deref() == Some("Work")
    });
    let project = |name: &str, cx: &mut VisualTestContext| {
        let name = name.to_owned();
        env.read_with(cx, move |e, _| e.projects.iter().any(|p| p.name == name))
    };
    crate::test_wait::wait_until(cx, "the shell", |cx| {
        !env.read_with(cx, |e, _| e.projects.is_empty())
    });

    let scopes = |s: Vec<DeviceScope>| vec![(skyelab_daemon::testing::approvals()[0].clone(), s)];
    let daemon = remote.daemon.as_ref().expect("serving");
    daemon.set_scopes(scopes(vec![DeviceScope::BrowseFolders]));
    crate::test_wait::wait_until(cx, "resources gone with Run threads", |cx| {
        label(cx).is_none()
    });

    daemon.set_scopes(scopes(vec![DeviceScope::OperateThreads]));
    crate::test_wait::wait_until(cx, "resources back", |cx| label(cx).is_some());
    remote.resources.set(with("Changed after"));
    crate::test_wait::wait_until(cx, "the resources stream is live", |cx| {
        label(cx).as_deref() == Some("Changed after")
    });
    let dir = remote._dir.path().join("after");
    std::fs::create_dir_all(&dir).expect("mkdir");
    remote
        .store
        .lock()
        .expect("store")
        .create_project("after", &dir)
        .expect("project");
    crate::test_wait::wait_until(cx, "the shell stream is live", |cx| project("after", cx));
}
