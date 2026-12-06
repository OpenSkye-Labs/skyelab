//! Test rig for Settings → Providers: Settings in a `ui::window_root` window (so kit dialogs open), on the Providers
//! section, with the given accounts saved to a temp accounts.toml.

use super::*;
use crate::ui::test_support::ElementSnapshot;
use crate::workspace::login_status::{LoginStatus, Status};
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, px, size};

pub(crate) struct Rig {
    pub(crate) view: Entity<Settings>,
    pub(crate) path: PathBuf,
    pub(crate) _home: tempfile::TempDir,
}

pub(crate) fn account(id: &str, provider: Provider, home: &Path) -> Account {
    Account {
        id: id.into(),
        label: format!("Acct {id}"),
        provider,
        config_dir: home.join(format!(".{}-{id}", provider.label().to_lowercase())),
        gh_config_dir: None,
        ssh_agent: false,
    }
}

/// Opens Settings → Providers at `w`×`h` with one Claude account per id.
pub(crate) fn open<'a>(
    ids: &[&str],
    w: f32,
    h: f32,
    cx: &'a mut TestAppContext,
) -> (Rig, &'a mut VisualTestContext) {
    crate::ui::test_support::setup(cx);
    cx.update(init);
    let home = tempfile::tempdir().expect("tempdir");
    let path = home.path().join("cfg").join("accounts.toml");
    let mut config = AccountsConfig::default();
    for id in ids {
        config
            .add_account(account(id, Provider::Claude, home.path()))
            .expect("add");
    }
    std::fs::create_dir_all(path.parent().expect("parent")).expect("cfg dir");
    config.save(&path).expect("save");
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (saved, cfg) = (slot.clone(), path.clone());
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let settings = cx.new(|cx| {
            let mut s = Settings::new(Some(cfg.clone()), config.clone(), None, window, cx);
            s.section = Section::Accounts;
            s
        });
        *saved.borrow_mut() = Some(settings.clone());
        crate::ui::window_root(settings.into(), window, cx)
    });
    vcx.simulate_resize(size(px(w), px(h)));
    vcx.run_until_parked();
    let view = slot.borrow_mut().take().expect("settings built");
    (
        Rig {
            view,
            path,
            _home: home,
        },
        vcx,
    )
}

pub(crate) fn tree(cx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
}

pub(crate) fn named<'a>(tree: &'a [ElementSnapshot], name: &str) -> Option<&'a ElementSnapshot> {
    tree.iter().find(|s| s.label() == Some(name))
}

pub(crate) fn focused_name(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, _| crate::ui::test_support::focused_node(window))
        .and_then(|s| s.label().map(str::to_owned))
}

pub(crate) fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is drawn"))
}

pub(crate) fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let b = bounds(cx, selector);
    cx.simulate_click(b.center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

/// Clicks the drawn control named `name`.
pub(crate) fn click_named(cx: &mut VisualTestContext, name: &str) {
    let node = tree(cx)
        .into_iter()
        .find(|s| s.label() == Some(name))
        .unwrap_or_else(|| panic!("{name:?} isn't drawn"));
    cx.simulate_click(node.bounds().center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

pub(crate) fn set_login(rig: &Rig, id: &str, status: Status, cx: &mut VisualTestContext) {
    let a = rig
        .view
        .read_with(cx, |v, _| {
            v.config.accounts.iter().find(|a| a.id == id).cloned()
        })
        .expect("account");
    cx.update(|_, cx| LoginStatus::shared(cx).update(cx, |l, _| l.set_for_test(&a, status)));
    cx.run_until_parked();
}

pub(crate) fn saved(rig: &Rig) -> AccountsConfig {
    AccountsConfig::load(&rig.path).expect("accounts.toml loads")
}

/// Leaks a selector string so `debug_bounds` (which takes `&'static str`) can look up a per-account id.
pub(crate) fn sel(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}
