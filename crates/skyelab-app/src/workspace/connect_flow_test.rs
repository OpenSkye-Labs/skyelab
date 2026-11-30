//! Acceptance (#124): the Connect dialog's account choices stay inside it however long their names; a new client reads
//! "Not connected yet" until its first call; the approval prompt then takes the Connect dialog's place (one dialog,
//! not three stacked), and both name the account by its label.

use super::outside_harness::open;
use super::outside_ui::open_connect;
use super::*;
use crate::ui::test_support::{ElementSnapshot, dialogs, snapshots};
use gpui::{Role, VisualTestContext};
use skyelab_core::outside_clients::Kind;
use skyelab_core::{Account, Provider};

fn tree(cx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
}

fn press(name: &str, cx: &mut VisualTestContext) {
    let node = tree(cx)
        .into_iter()
        .find(|s| s.label().is_some_and(|l| l.starts_with(name)) && s.visible() && !s.hidden())
        .unwrap_or_else(|| panic!("no `{name}` on screen"));
    cx.simulate_click(node.bounds().center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn the_connect_flow_fits_waits_and_replaces_itself(cx: &mut gpui::TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    let path =
        o.ws.read_with(cx, |ws, _| ws.accounts_path.clone())
            .expect("the rig's accounts.toml");
    cx.update(|_, cx| cx.set_global(AccountsFile(path.clone())));
    let mut config = AccountsConfig::load(&path).expect("load");
    for (id, label) in [
        ("alpha", "Alpha workspace with a long name"),
        ("beta", "Beta workspace with a long name"),
        ("gamma", "Gamma workspace with a long name"),
    ] {
        config
            .add_account(Account {
                id: id.into(),
                label: label.into(),
                config_dir: path.with_file_name(format!(".claude-{id}")),
                provider: Provider::Claude,
                gh_config_dir: None,
                ssh_agent: false,
            })
            .expect("account");
    }
    config.save(&path).expect("save");

    o.ws.update_in(cx, |ws, window, cx| {
        ws.open_settings_at(crate::settings::Section::ConnectedApps, window, cx)
    });
    cx.update(open_connect);
    press("Terminal (skyelab CLI)", cx);
    let snaps = tree(cx);
    let dialog = snaps
        .iter()
        .find(|s| s.role() == Some(Role::Dialog) && s.label() == Some("Use SkyeLab in another app"))
        .expect("the Connect dialog")
        .bounds();
    let choices: Vec<_> = snaps
        .iter()
        .filter(|s| s.role() == Some(Role::RadioButton) && s.label().is_some_and(|l| l.contains("workspace")))
        .collect();
    assert_eq!(choices.len(), 3, "the three accounts are offered");
    for c in &choices {
        assert!(
            c.bounds().right() <= dialog.right() && c.bounds().left() >= dialog.left(),
            "OVERFLOW: {:?} at {:?} runs past the dialog {dialog:?}",
            c.label(),
            c.bounds()
        );
    }

    press("Beta workspace with a long name", cx);
    press("Connect", cx);
    let id = cx.update(|_, cx| {
        cx.try_global::<super::outside_ui::JustConnected>()
            .and_then(|j| j.0.clone())
            .map(|(id, _)| id)
            .expect("the client was made")
    });

    // Made, never called: the row doesn't claim a connection, and names the account by its label.
    let row = |cx: &mut VisualTestContext| {
        tree(cx)
            .into_iter()
            .find(|s| s.path().last() == Some(&format!("outside-app-{id}").into()))
            .expect("the client's row")
    };
    let made = row(cx);
    assert_eq!(made.label(), Some(format!("{} for Beta workspace with a long name", Kind::Cli.label()).as_str()), "LABEL");
    assert!(
        made.description().is_some_and(|d| d.starts_with("Not connected yet")),
        "NOT_CONNECTED: {:?}",
        made.description()
    );

    // Its first call: the approval prompt replaces the Connect dialog over Settings.
    o.ws.update_in(cx, |ws, window, cx| ws.outside_hello(&id, "skyelab-cli", window, cx));
    cx.run_until_parked();
    cx.executor().advance_clock(crate::ui::motion::FADE_OUT * 2);
    cx.run_until_parked();
    assert_eq!(
        dialogs(cx),
        [format!("Allow {} to use SkyeLab?", Kind::Cli.label())],
        "STACKED: the prompt must replace the Connect dialog"
    );
    let ask = tree(cx)
        .into_iter()
        .find(|s| s.path().last() == Some(&"outside-ask-text".into()))
        .expect("the prompt's text");
    assert!(
        ask.label().is_some_and(|l| l.contains("bound to Beta workspace with a long name,")),
        "PROMPT_LABEL: {:?}",
        ask.label()
    );
    assert!(
        row(cx).description().is_some_and(|d| d.starts_with("Waiting")),
        "WAITING after the call: {:?}",
        row(cx).description()
    );
}
