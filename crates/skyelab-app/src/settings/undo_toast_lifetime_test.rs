//! Acceptance (#67): an Undo toast has a lifetime, and closes once its undo can no longer apply.

use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::Binding;
use std::time::Duration;

fn account(id: &str, dir: &Path) -> Account {
    Account {
        id: id.into(),
        label: id.to_uppercase(),
        config_dir: dir.join(format!(".claude-{id}")),
        provider: skyelab_core::Provider::Claude,
        gh_config_dir: None,
        ssh_agent: false,
    }
}

/// Settings plus the window's toast stack, as the workspace draws them.
struct Host(Entity<Settings>);

impl gpui::Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(self.0.clone())
            .children(crate::ui::toast::layer(window, cx))
    }
}

struct Rig {
    view: Entity<Settings>,
    path: PathBuf,
    api: PathBuf,
    _dir: tempfile::TempDir,
}

fn rig(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        init(cx);
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canon");
    let path = root.join("accounts.toml");
    let api = root.join("api");
    std::fs::create_dir_all(&api).expect("mkdir");
    let mut config = AccountsConfig {
        accounts: vec![account("acme", &root), account("spare", &root)],
        ..Default::default()
    };
    config
        .add_binding(Binding::new(api.clone(), "acme".into()))
        .expect("bind api");
    config.save(&path).expect("save");
    let mut view = None;
    let p = path.clone();
    let window = cx.add_window(|window, cx| {
        let v = cx.new(|cx| Settings::new(Some(p), config, None, window, cx));
        view = Some(v.clone());
        Host(v)
    });
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    // In front, as a window the user is looking at: a toast's time counts only then.
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let view = view.expect("settings built");
    view.update_in(cx, |v, window, cx| {
        v.remove_binding(&RemoveBinding { path: api.clone() }, window, cx)
    });
    cx.run_until_parked();
    let r = Rig {
        view,
        path,
        api,
        _dir: dir,
    };
    assert_eq!(
        shown(cx),
        vec!["Removed binding for api".to_owned()],
        "precondition"
    );
    (r, cx)
}

fn shown(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, cx| crate::ui::toast::shown(window, cx))
        .iter()
        .map(|m| m.to_string())
        .collect()
}

fn wait(cx: &mut VisualTestContext, d: Duration) {
    cx.executor().advance_clock(d);
    cx.run_until_parked();
}

#[gpui::test]
fn an_undo_toast_closes_after_its_lifetime(cx: &mut TestAppContext) {
    let (_r, cx) = rig(cx);
    wait(cx, Duration::from_secs(9));
    assert_eq!(shown(cx).len(), 1, "EARLY: an Undo toast keeps its 10 s");
    wait(cx, Duration::from_secs(2));
    assert!(shown(cx).is_empty(), "NEVER_EXPIRES: {:?}", shown(cx));
}

#[gpui::test]
fn an_undo_toast_closes_when_its_folder_is_bound_again(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let api = r.api.clone();
    r.view.update_in(cx, |v, window, cx| {
        v.apply(
            |c| c.add_binding(Binding::new(api.clone(), "spare".into())),
            window,
            cx,
        );
    });
    cx.run_until_parked();
    assert_eq!(
        AccountsConfig::load(&r.path)
            .expect("load")
            .resolve(&r.api)
            .map(|a| a.id.clone()),
        Some("spare".to_owned()),
        "precondition: bound again to another account"
    );
    wait(cx, Duration::from_secs(1));
    assert!(shown(cx).is_empty(), "STALE_UNDO: {:?}", shown(cx));
}

#[gpui::test]
fn an_undo_toast_closes_when_its_settings_view_is_gone(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    // The page drops its Settings view (the modal closed): nothing is left for Undo to restore through.
    let host = cx.update(|window, _| window.root::<Host>().flatten().expect("host"));
    let Rig { view, .. } = r;
    drop(view);
    cx.update(|window, cx| {
        host.update(cx, |h, cx| {
            h.0 = cx.new(|cx| Settings::new(None, AccountsConfig::default(), None, window, cx));
            cx.notify();
        })
    });
    wait(cx, Duration::from_secs(1));
    assert!(shown(cx).is_empty(), "ORPHAN_UNDO: {:?}", shown(cx));
}
