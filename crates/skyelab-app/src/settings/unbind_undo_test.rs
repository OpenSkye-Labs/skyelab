//! Acceptance (#40): Remove binding saves at once and offers Undo in a toast; Undo puts the same binding back.

use super::*;
use crate::ui::test_support::snapshots;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::Binding;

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

fn open(
    path: PathBuf,
    config: AccountsConfig,
    cx: &mut TestAppContext,
) -> (Entity<Settings>, &mut VisualTestContext) {
    let mut view = None;
    let window = cx.add_window(|window, cx| {
        let v = cx.new(|cx| Settings::new(Some(path), config, None, window, cx));
        view = Some(v.clone());
        Host(v)
    });
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    (view.expect("settings built"), cx)
}

/// Clicks the center of the visible control named `name`.
fn press(name: &str, cx: &mut VisualTestContext) {
    let snaps = cx.update(|window, _| snapshots(window));
    let node = snaps
        .iter()
        .find(|s| s.label() == Some(name) && s.visible())
        .unwrap_or_else(|| {
            let names: Vec<_> = snaps.iter().filter_map(|s| s.label()).collect();
            panic!("no `{name}` on screen; named: {names:?}")
        });
    cx.simulate_click(node.bounds().center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn remove_binding_offers_undo_that_restores_the_same_binding(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        init(cx);
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canon");
    let path = root.join("accounts.toml");
    let (api, web) = (root.join("api"), root.join("web"));
    std::fs::create_dir_all(&api).expect("mkdir");
    std::fs::create_dir_all(&web).expect("mkdir");
    let mut config = AccountsConfig {
        accounts: vec![account("acme", &root)],
        ..Default::default()
    };
    config
        .add_binding(Binding::new(api.clone(), "acme".into()))
        .expect("bind api");
    config
        .add_binding(Binding::new(web.clone(), "acme".into()))
        .expect("bind web");
    config.save(&path).expect("save");
    let before = config.bindings.clone();

    let (view, cx) = open(path.clone(), config, cx);

    view.update_in(cx, |v, window, cx| {
        v.remove_binding(&RemoveBinding { path: api.clone() }, window, cx)
    });
    cx.run_until_parked();
    let saved = AccountsConfig::load(&path).expect("load");
    assert_eq!(saved.bindings, before[1..], "removed at once, on disk");
    let shown = cx.update(|window, cx| crate::ui::toast::shown(window, cx));
    assert!(
        shown
            .iter()
            .any(|m| m.as_ref() == "Removed binding for api"),
        "{shown:?}"
    );

    press("Undo", cx);
    let saved = AccountsConfig::load(&path).expect("load");
    assert_eq!(
        saved.bindings, before,
        "the same binding, back in its place"
    );
    view.read_with(cx, |v, _| assert_eq!(v.config.bindings, before));
}

/// Undo of a stale binding in the middle of the list: back at its index with its old snapshot, still stale (never
/// re-confirmed). Undo after its account is gone is refused and leaves the file alone.
#[cfg(unix)]
#[gpui::test]
fn undo_keeps_a_stale_binding_stale_and_refuses_a_removed_account(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        init(cx);
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canon");
    let path = root.join("accounts.toml");
    let mut config = AccountsConfig {
        accounts: vec![account("acme", &root), account("spare", &root)],
        ..Default::default()
    };
    for (name, acc) in [("a", "acme"), ("b", "acme"), ("c", "spare")] {
        std::fs::create_dir_all(root.join(name)).expect("mkdir");
        config
            .add_binding(Binding::new(root.join(name), acc.into()))
            .expect("bind");
    }
    // `b` is swapped for a link after it was confirmed: stale.
    let (b, elsewhere) = (root.join("b"), root.join("elsewhere"));
    std::fs::create_dir_all(&elsewhere).expect("mkdir");
    std::fs::remove_dir(&b).expect("rm");
    std::os::unix::fs::symlink(&elsewhere, &b).expect("link");
    config.save(&path).expect("save");
    let before = config.bindings.clone();
    assert!(before[1].is_stale(), "precondition");

    let (view, cx) = open(path.clone(), config, cx);

    view.update_in(cx, |v, window, cx| {
        v.remove_binding(&RemoveBinding { path: b.clone() }, window, cx)
    });
    cx.run_until_parked();
    press("Undo", cx);
    let saved = AccountsConfig::load(&path).expect("load");
    assert_eq!(saved.bindings, before, "same index, same snapshot");
    assert!(saved.bindings[1].is_stale(), "undo never re-confirms");

    // Remove `c`, then its account (outside the page), then Undo: refused, the file stays as it was.
    view.update_in(cx, |v, window, cx| {
        v.remove_binding(
            &RemoveBinding {
                path: root.join("c"),
            },
            window,
            cx,
        )
    });
    cx.run_until_parked();
    let mut edited = AccountsConfig::load(&path).expect("load");
    edited.remove_account("spare").expect("remove account");
    edited.save(&path).expect("save");
    press("Undo", cx);
    assert_eq!(
        AccountsConfig::load(&path).expect("load"),
        edited,
        "nothing saved"
    );
    assert!(
        view.read_with(cx, |v, _| v.error.is_some()),
        "the refusal shows"
    );
}

#[test]
fn a_home_binding_note_still_names_the_projects_it_decides() {
    let note = skyelab_core::BindingNote::Broad {
        home: true,
        projects: ["api", "web", "docs", "cli"]
            .iter()
            .map(|p| PathBuf::from("/h/work").join(p))
            .collect(),
    };
    let text = super::binding_undo::note_text(&note);
    assert!(text.starts_with("Binds your whole home folder"), "{text}");
    assert!(
        text.ends_with("Also decides the account for 4 other projects: api, web, docs, 1 more."),
        "{text}"
    );
}
