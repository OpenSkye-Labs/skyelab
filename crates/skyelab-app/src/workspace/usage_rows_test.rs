//! Acceptance (#68): the details card's usage rows tell same-provider accounts apart. Each name is drawn in full,
//! the provider word goes when the name already says it, and the thread's own account comes first, marked.

use super::details_panel::{AccountUsage, UsageWindow};
use super::*;
use crate::workspace::layout::ToggleThreadDetails;
use gpui::{px, size};
use skyelab_core::Provider;

fn usage(id: &str, label: &str, provider: Provider, now_ms: i64) -> AccountUsage {
    AccountUsage {
        id: id.into(),
        label: label.into(),
        provider,
        windows: vec![
            UsageWindow {
                label: "5h",
                used: 0.4,
                resets_at: Some(now_ms / 1000 + 3600),
                at_ms: now_ms,
            },
            UsageWindow {
                label: "Weekly",
                used: 0.2,
                resets_at: Some(now_ms / 1000 + 86_400),
                at_ms: now_ms,
            },
        ],
        limited: None,
        limited_ms: None,
        refresh_error: None,
    }
}

fn natural(text: &str, cx: &mut VisualTestContext) -> gpui::Pixels {
    let text = text.to_owned();
    cx.update(|window, _| {
        let mut style = window.text_style();
        style.font_weight = gpui::FontWeight::MEDIUM; // the row name's weight
        let run = style.to_run(text.len());
        window
            .text_system()
            .shape_line(
                text.into(),
                crate::ui::CODE.to_pixels(window.rem_size()),
                &[run],
                None,
            )
            .width
    })
}

#[gpui::test]
fn usage_rows_name_each_account_in_full_with_the_threads_own_first(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    // The fixture's "acme" (the project's account) becomes "Claude Work"; "side" is a second Claude account and
    // "personal" a Codex one whose name doesn't say its provider.
    let mut config = AccountsConfig::load(&f.accounts_path).expect("load");
    config.accounts[0].label = "Claude Work".into();
    for (id, label, provider) in [
        ("side", "Claude long-account-name-here", Provider::Claude),
        ("personal", "Personal", Provider::Codex),
    ] {
        config
            .add_account(Account {
                id: id.into(),
                label: label.into(),
                config_dir: f.account_dir.with_file_name(format!(".acct-{id}")),
                provider,
                gh_config_dir: None,
                ssh_agent: false,
            })
            .expect("add account");
    }
    config.save(&f.accounts_path).expect("save");
    let (ws, cx) = open_workspace(&f, cx);
    let _thread = project_thread(&f, &ws, cx);
    cx.simulate_resize(size(px(1600.), px(900.)));
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();

    let now = crate::ui::now_ms();
    // Config order: the thread's account is not first.
    let rows = vec![
        usage("side", "Claude long-account-name-here", Provider::Claude, now),
        usage("personal", "Personal", Provider::Codex, now),
        usage("acme", "Claude Work", Provider::Claude, now),
    ];
    ws.update(cx, |ws, cx| {
        ws.details.update(cx, |d, cx| d.set_usage(rows, cx))
    });
    cx.run_until_parked();

    // Every name is drawn whole: on one line at its natural width, or wrapped onto more lines (never cut).
    let one_line =
        super::script_form_fit::by_id(cx, "usage-name-acme").expect("NO_NAME: no usage-name-acme");
    for (id, label) in [
        ("side", "Claude long-account-name-here"),
        ("acme", "Claude Work"),
        ("personal", "Personal"),
    ] {
        let name = super::script_form_fit::by_id(cx, format!("usage-name-{id}"))
            .unwrap_or_else(|| panic!("NO_NAME: no usage-name-{id}"));
        let want = natural(label, cx);
        let whole =
            name.size.width + px(1.) >= want || name.size.height > one_line.size.height * 1.5;
        assert!(
            whole,
            "NAME_CUT: {label} drawn {name:?}, needs {want:?} on one line or a wrap"
        );
    }
    assert!(
        cx.debug_bounds("usage-provider-side").is_none()
            && cx.debug_bounds("usage-provider-acme").is_none(),
        "PROVIDER_TWICE: \"Claude Home Claude\""
    );
    assert!(
        cx.debug_bounds("usage-provider-personal").is_some(),
        "PROVIDER_LOST: a name that doesn't say its provider keeps the word"
    );
    let own = cx.debug_bounds("usage-name-acme").expect("own");
    let other = cx.debug_bounds("usage-name-side").expect("side");
    assert!(
        own.top() < other.top(),
        "OWN_NOT_FIRST: {own:?} below {other:?}"
    );
    let mark = cx
        .debug_bounds("usage-this-thread")
        .expect("OWN_UNMARKED: no \"This thread\"");
    assert!(
        mark.top() >= own.top() && mark.top() < other.top(),
        "MARK_MISPLACED: {mark:?}"
    );
}
