//! Synthetic T3 Code data for the import tests: the agent crate's fixture (neutral names, temp paths only), plus the
//! workspace rig pointed at it.

#[path = "../../../skyelab-agent/tests/common/t3_fixture.rs"]
pub(super) mod fx;

use super::import_t3::{ImportFromT3Code, T3Paths};
use super::import_t3::view::{State, T3Import};
use super::manage_harness::Rig;
use super::threads_test::wait_until;
use gpui::{Entity, VisualTestContext};
use std::path::{Path, PathBuf};

pub(super) const SESSION: &str = "5f1c2a3b-0000-4000-8000-00000000c1a0";

pub(super) struct T3 {
    pub _tmp: tempfile::TempDir,
    pub home: PathBuf,
    pub paths: T3Paths,
    pub db: rusqlite::Connection,
}

/// An empty T3 state dir with instances `claude-acme` (config dir `acme_dir`) and `claude-other` (a dir no SkyeLab
/// account uses).
pub(super) fn t3(acme_dir: &Path) -> T3 {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().canonicalize().expect("real tmp");
    let state = fx::state_dir(&home);
    fx::settings(
        &state,
        &serde_json::json!({ "providerInstances": {
            "claude-acme": { "driver": "claudeAgent", "config": { "homePath": acme_dir } },
            "claude-other": { "driver": "claudeAgent", "config": { "homePath": home.join("other") } },
        }})
        .to_string(),
    );
    let db = fx::open(&state);
    let paths = T3Paths {
        home: home.clone(),
        state,
        scratch: home.join("scratch"),
        temp: Vec::new(),
    };
    T3 {
        _tmp: tmp,
        home,
        paths,
        db,
    }
}

impl T3 {
    /// A folder under this T3's temp home.
    pub fn folder(&self, name: &str) -> PathBuf {
        let f = self.home.join(name);
        std::fs::create_dir_all(&f).expect("folder");
        f
    }
}

/// Points the rig's workspace at `t3` and opens the import dialog from the palette action.
pub(super) fn open_dialog(rig: &Rig, t3: &T3, cx: &mut VisualTestContext) -> Entity<T3Import> {
    let paths = t3.paths.clone();
    rig.ws.update(cx, |ws, _| {
        ws.t3.paths = Some(paths);
        ws.t3.dialog = None;
    });
    cx.dispatch_action(ImportFromT3Code);
    let ws = rig.ws.clone();
    wait_until(cx, "the T3 import dialog opened", |cx| {
        ws.read_with(cx, |ws, _| ws.t3.dialog.is_some())
    });
    rig.ws
        .read_with(cx, |ws, _| ws.t3.dialog.clone())
        .and_then(|v| v.upgrade())
        .expect("dialog")
}

/// Presses Import and waits for the result.
pub(super) fn import(view: &Entity<T3Import>, cx: &mut VisualTestContext) -> String {
    view.update(cx, |v, cx| v.start(cx));
    let v = view.clone();
    wait_until(cx, "the import finished", |cx| {
        v.read_with(cx, |v, _| matches!(v.state, State::Done(_)))
    });
    view.read_with(cx, |v, _| match &v.state {
        State::Done(t) => t.clone(),
        _ => unreachable!("waited for Done"),
    })
}
