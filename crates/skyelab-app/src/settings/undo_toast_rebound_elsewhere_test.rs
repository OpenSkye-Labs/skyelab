//! #67 criterion 2: an Undo toast closes once its folder is bound again by any path, not only through Settings.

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

struct Host(Entity<Settings>);

impl gpui::Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(self.0.clone())
            .children(crate::ui::toast::layer(window, cx))
    }
}

fn shown(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, cx| crate::ui::toast::shown(window, cx))
        .iter()
        .map(|m| m.to_string())
        .collect()
}

#[gpui::test]
fn an_undo_toast_closes_when_the_workspace_binds_its_folder_again(cx: &mut TestAppContext) {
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
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let view = view.expect("settings built");
    view.update_in(cx, |v, window, cx| {
        v.remove_binding(&RemoveBinding { path: api.clone() }, window, cx)
    });
    cx.run_until_parked();
    assert_eq!(
        shown(cx),
        vec!["Removed binding for api".to_owned()],
        "precondition"
    );

    // What the workspace does (Add project, the setup flow, a handoff): load, bind, save; the Settings view (closed,
    // still alive) isn't told.
    let mut next = AccountsConfig::load(&path).expect("load");
    next.add_binding(Binding::new(api.clone(), "spare".into()))
        .expect("rebind");
    next.save(&path).expect("save");

    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(
        shown(cx).is_empty(),
        "STALE_UNDO_ELSEWHERE: {:?}",
        shown(cx)
    );
}
